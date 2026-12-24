//! AYLUL provider configuration: the models a provider offers, its key and its tests.
mod error;
mod listing;
mod model;
mod presets;
mod probe;
mod slug;
mod store;
mod validation;

pub use error::ProvidersError;
pub use model::{Provider, ProviderInput, ProviderModel, ProviderModelInput};
pub use presets::{PresetRegion, ProviderPreset};
pub use probe::{ListedModel, ProviderTest, ProviderTestOutcome, SavedProviderTest, TestRefusal};
pub use slug::SlugBase;

use core_db::Tx;
use core_db::{CommandContext, Storage};
use core_secrets::{EnvEntry, ProviderKey, Secrets};
use std::sync::Arc;
use store::ProvidersStore;

pub struct Providers {
    store: ProvidersStore,
    secrets: Arc<Secrets>,
}

impl Providers {
    pub fn new(storage: Arc<Storage>, secrets: Arc<Secrets>) -> Arc<Self> {
        Arc::new(Self {
            store: ProvidersStore::new(storage),
            secrets,
        })
    }

    pub async fn providers(&self) -> Result<Vec<Provider>, ProvidersError> {
        let mut providers = self.store.list().await?;
        for provider in &mut providers {
            provider.key_set = self.secrets.provider_key_set(&provider.slug).await?;
        }
        Ok(providers)
    }

    pub async fn provider(&self, slug: &str) -> Result<Provider, ProvidersError> {
        let mut provider = self.store.get(slug).await?;
        provider.key_set = self.secrets.provider_key_set(slug).await?;
        Ok(provider)
    }

    /// The provider with its key in clear, both from one saved version: read apart, a save
    /// landing between the reads would pair one version's address with another's key. For
    /// probes and harness openings only.
    pub async fn provider_with_key(
        &self,
        slug: &str,
    ) -> Result<(Provider, Option<String>), ProvidersError> {
        let mut snapshot = self.store.snapshot().await?;
        let mut provider = ProvidersStore::get_in(&mut snapshot, slug).await?;
        let key = self
            .secrets
            .resolve_provider_key_in(&mut snapshot, slug)
            .await?;
        provider.key_set = key.is_some();
        Ok((provider, key))
    }

    /// Creates a provider, with its key when one is given, in one write.
    pub async fn create_provider(
        &self,
        command_id: String,
        input: ProviderInput,
        api_key: Option<String>,
    ) -> Result<Provider, ProvidersError> {
        let input = self.validated(input)?;
        let key = self.checked_key(api_key)?;
        let command = Self::save_command(
            command_id,
            "provider.create",
            serde_json::json!(input),
            key.as_ref(),
        );
        let secrets = self.secrets.clone();
        let slug = self
            .store
            .write(move |conn| {
                Box::pin(async move {
                    if let Some(slug) = ProvidersStore::replayed_in(conn, &command).await? {
                        return Ok(slug);
                    }
                    let slug = ProvidersStore::insert_in(conn, &input).await?;
                    if let Some(key) = &key {
                        secrets.put_provider_key_in(conn, &slug, key).await?;
                    }
                    ProvidersStore::record_in(conn, &command, &slug).await?;
                    Ok(slug)
                })
            })
            .await?;
        self.provider(&slug).await
    }

    /// The key a save carries, checked before its write; `None` when it carries none.
    pub fn checked_key(
        &self,
        api_key: Option<String>,
    ) -> Result<Option<ProviderKey>, ProvidersError> {
        let Some(value) = api_key else {
            return Ok(None);
        };
        Self::validate_key(&value)?;
        Ok(Some(self.secrets.provider_key(value)?))
    }

    /// The command of one configuration save. A key enters its fingerprint only as the keyed
    /// one, and only when given: a save without a key replays one recorded before saves
    /// carried any.
    pub fn save_command(
        command_id: String,
        kind: &str,
        mut request: serde_json::Value,
        key: Option<&ProviderKey>,
    ) -> CommandContext {
        if let Some(key) = key {
            request["api_key_mac"] = key.value_mac().into();
        }
        CommandContext::user(command_id, kind, request)
    }

    /// Stores the provider's key after checking the provider exists, in one write.
    pub async fn set_key(
        &self,
        command_id: String,
        slug: &str,
        value: &str,
    ) -> Result<EnvEntry, ProvidersError> {
        Self::validate_key(value)?;
        let write = self.secrets.provider_key_write(command_id, slug, value)?;
        let slug = slug.to_owned();
        self.store
            .write(move |conn| {
                Box::pin(async move {
                    if let Some(entry) = Secrets::replayed_write_in(conn, &write).await? {
                        return Ok(entry);
                    }
                    ProvidersStore::models_in(conn, &slug).await?;
                    Ok(Secrets::put_in(conn, write).await?)
                })
            })
            .await
    }

    /// Removes the provider's key after checking the provider exists, in one write.
    pub async fn remove_key(&self, command_id: String, slug: &str) -> Result<(), ProvidersError> {
        let removal = self.secrets.provider_key_removal(command_id, slug)?;
        let slug = slug.to_owned();
        self.store
            .write(move |conn| {
                Box::pin(async move {
                    if Secrets::replayed_removal_in(conn, &removal).await? {
                        return Ok(());
                    }
                    ProvidersStore::models_in(conn, &slug).await?;
                    Ok(Secrets::remove_in(conn, removal).await?)
                })
            })
            .await
    }

    /// The provider's model ids, refusing an unknown provider, inside the caller's write.
    pub async fn models_in(conn: &mut Tx, slug: &str) -> Result<Vec<String>, ProvidersError> {
        ProvidersStore::models_in(conn, slug).await
    }

    /// Replaces a known provider's configuration, and its key when one is given, inside the
    /// caller's write. The caller validated `input` through `validated` and checked who uses
    /// the provider.
    ///
    /// A stored key belongs to the address it was saved for. A new address without a new key
    /// is refused while one is stored: keeping it would send it to the new address, and only
    /// the person removes a key.
    pub async fn update_in(
        &self,
        conn: &mut Tx,
        slug: &str,
        input: &ProviderInput,
        key: Option<&ProviderKey>,
    ) -> Result<(), ProvidersError> {
        let saved = ProvidersStore::get_in(conn, slug).await?;
        let moved = input.base_url.as_ref() != Some(&saved.base_url);
        if let Some(key) = key {
            self.secrets.put_provider_key_in(conn, slug, key).await?;
        } else if moved && Secrets::provider_key_set_in(conn, slug).await? {
            return Err(validation::invalid(
                "api_key",
                "The saved key belongs to the saved address. Enter a key for this address, or \
                    remove the saved key first.",
            ));
        }
        ProvidersStore::upsert_in(conn, slug, input).await
    }

    /// Removes a known provider and its key inside the caller's write.
    pub async fn delete_in(&self, conn: &mut Tx, slug: &str) -> Result<(), ProvidersError> {
        ProvidersStore::models_in(conn, slug).await?;
        self.secrets
            .remove_scope_in(conn, &Secrets::provider_scope(slug))
            .await?;
        ProvidersStore::delete_in(conn, slug).await
    }
}
