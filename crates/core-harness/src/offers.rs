//! One job: the latest choices each open session offers.
//!
//! Every `session/set_config_option` answer and every `config_option_update`
//! notification is the complete set, so each one replaces the thread's entry
//! here and is published to whoever watches (the SSE `options` frame).

use std::collections::HashMap;
use std::sync::Mutex;

use tokio::sync::{broadcast, mpsc};

use core_threads::ThreadId;
use shadows_agent::choices::Offered;
use shadows_agent::events::HarnessEvent;

pub(super) struct Offers {
    latest: Mutex<HashMap<ThreadId, Offered>>,
    models: Mutex<HashMap<ThreadId, (Vec<String>, String)>>,
    changed: broadcast::Sender<(ThreadId, Offered)>,
}

impl Offers {
    pub(super) fn new() -> Self {
        Self {
            latest: Mutex::new(HashMap::new()),
            models: Mutex::new(HashMap::new()),
            changed: broadcast::channel(256).0,
        }
    }

    pub(super) fn restrict_models(&self, thread: &ThreadId, models: Vec<String>, default: String) {
        self.models
            .lock()
            .expect("model rules")
            .insert(thread.clone(), (models, default));
    }

    /// Keeps the normalized choices as the thread's latest and publishes them.
    pub(super) fn record(&self, thread: &ThreadId, options: &Offered) -> Offered {
        let mut offered = options.clone();
        if let Some((models, default)) = self.models.lock().expect("model rules").get(thread) {
            // The adapter names a provider's model as the provider does; Shadows names its
            // provider too.
            let ours = |name: &str| models.iter().find(|id| crate::model_name(id) == name);
            let mut seen = std::collections::BTreeSet::new();
            offered.models.retain_mut(|model| {
                let Some(id) = ours(&model.id).filter(|_| model.id != "default") else {
                    return false;
                };
                model.label = std::mem::replace(&mut model.id, id.clone());
                seen.insert(model.id.clone())
            });
            offered.current.model = ours(&offered.current.model).unwrap_or(default).clone();
            if crate::split_provider_model(default).is_some() {
                offered.efforts.clear();
                offered.current.effort = None;
                offered.ids.effort = None;
            }
        }
        self.latest
            .lock()
            .expect("offers lock")
            .insert(thread.clone(), offered.clone());
        // Nobody watching is not a failure: the next opening answers them.
        let _ = self.changed.send((thread.clone(), offered.clone()));
        offered
    }

    pub(super) fn get(&self, thread: &ThreadId) -> Option<Offered> {
        self.latest
            .lock()
            .expect("offers lock")
            .get(thread)
            .cloned()
    }

    pub(super) fn forget(&self, thread: &ThreadId) {
        self.latest.lock().expect("offers lock").remove(thread);
        self.models.lock().expect("model rules").remove(thread);
    }

    pub(super) fn subscribe(&self) -> broadcast::Receiver<(ThreadId, Offered)> {
        self.changed.subscribe()
    }
}

/// Forwards a connection's events to `to`, recording every options update
/// on the way: the harness sends them between turns too, when nobody reads
/// the thread's event channel. Synchronous dispatch keeps each options update
/// ahead of the prompt answer, so a turn reads its final offer before ending.
/// `to` closes when the connection drops this.
impl Offers {
    pub(super) fn intercept(
        offers: std::sync::Arc<Offers>,
        thread: ThreadId,
        to: mpsc::UnboundedSender<HarnessEvent>,
    ) -> impl Fn(HarnessEvent) + Clone + Send + Sync + 'static {
        move |event| {
            if let HarnessEvent::Options(options) = &event {
                offers.record(&thread, options);
            }
            let _ = to.send(event);
        }
    }
}
