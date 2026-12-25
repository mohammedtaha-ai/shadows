//! The ready add-ons Shadows ships, and each project's switches over them by role.
//!
//! An add-on is one entry of `assets/add-ons.json`: an MCP server, what it needs on this
//! machine and what an agent is told of it. Adding one is adding an entry.
use crate::{Extensions, ExtensionsError, McpServerConfig};
use core_db::CommandContext;
use core_projects::ProjectId;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::LazyLock;

static CATALOG: LazyLock<Vec<Entry>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../assets/add-ons.json")).expect("add-ons.json is valid")
});

/// Starts the program that follows in another folder: a server started over MCP is given none.
/// `npx` is a script on Windows, which only a shell runs.
const IN_FOLDER: &str = "process.chdir(process.argv[1]);\
    require('node:child_process').spawn(process.argv[2],process.argv.slice(3),\
    {stdio:'inherit',shell:process.platform==='win32'}).on('exit',c=>process.exit(c??1))";

/// How this machine reaches the network, which an agent's session does not pass on: behind a
/// proxy `npx` would find no package without it.
const NETWORK: [&str; 7] = [
    "ALL_PROXY",
    "HTTPS_PROXY",
    "HTTP_PROXY",
    "NODE_EXTRA_CA_CERTS",
    "NO_PROXY",
    "NPM_CONFIG_CAFILE",
    "SSL_CERT_FILE",
];

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum AddOnRole {
    Planner,
    Designer,
    Executor,
    /// AYLUL's agents: their conversations live in AYLUL's own project.
    Aylul,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    id: String,
    name: String,
    gives: String,
    license: String,
    source: String,
    /// The MCP server's name, which its tools carry.
    server: String,
    run: Run,
    /// How it runs instead while the desktop has a browser open that it can work in.
    in_open_browser: Option<InOpenBrowser>,
    /// Where to start it when the project lacks a file it reads: a folder Shadows writes.
    folder_without: Option<FolderWithout>,
    #[serde(default)]
    secrets: Vec<AddOnSecret>,
    needs: Vec<Need>,
    roles: Vec<AddOnRole>,
    settings: Vec<Setting>,
    /// Installs a program of its own on the machine.
    #[serde(default)]
    installs_on_machine: bool,
    /// Each use asks the person, because it reaches beyond the project.
    #[serde(default)]
    asks: bool,
    /// What the agent is told.
    r#use: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Run {
    program: String,
    args: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct InOpenBrowser {
    /// Followed by the browser's Chrome DevTools address.
    args: Vec<String>,
    r#use: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FolderWithout {
    file: String,
    files: BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Need {
    program: String,
    /// Other names or full paths the same program has.
    #[serde(default)]
    or: Vec<String>,
    install: String,
    install_windows: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Setting {
    id: String,
    label: String,
    default: bool,
    /// Added when the setting is on.
    args: Vec<String>,
}

/// A project secret the add-on is given when it is set.
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct AddOnSecret {
    pub name: String,
    pub required: bool,
    pub about: String,
}

/// A program the add-on needs and this machine lacks.
#[derive(Debug, Clone, Serialize, utoipa::ToSchema)]
pub struct AddOnMissing {
    pub program: String,
    /// A command, or where to get it.
    pub install: String,
}

#[derive(Debug, Clone, Serialize, utoipa::ToSchema)]
pub struct AddOnSetting {
    pub id: String,
    pub label: String,
    pub on: bool,
}

/// One add-on as a project sees it.
#[derive(Debug, Clone, Serialize, utoipa::ToSchema)]
pub struct AddOn {
    pub id: String,
    pub name: String,
    pub gives: String,
    pub license: String,
    pub source: String,
    /// What Shadows runs, as a person would type it.
    pub command: String,
    pub installs_on_machine: bool,
    pub asks: bool,
    pub missing: Vec<AddOnMissing>,
    pub secrets: Vec<AddOnSecret>,
    pub settings: Vec<AddOnSetting>,
    /// The roles of this project it suits; another role may still be switched on.
    pub suits: Vec<AddOnRole>,
    /// The roles of this project that have it now.
    pub roles: Vec<AddOnRole>,
}

#[derive(Debug, Clone, Serialize, utoipa::ToSchema)]
pub struct ProjectAddOns {
    /// The roles this project's agents have.
    pub roles: Vec<AddOnRole>,
    pub add_ons: Vec<AddOn>,
}

/// A project's whole choice for one add-on; no role turns it off.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct AddOnChoice {
    pub roles: Vec<AddOnRole>,
    /// Settings that differ from their default, by id.
    #[serde(default)]
    pub settings: BTreeMap<String, bool>,
}

/// An add-on on its way into a session.
#[derive(Debug)]
pub struct OpenedAddOn {
    pub name: String,
    /// `None` when this machine lacks a program it needs.
    pub server: Option<McpServerConfig>,
    pub asks: bool,
    pub about: String,
    pub missing: Vec<AddOnMissing>,
}

impl Need {
    fn missing(&self, path: &std::ffi::OsStr) -> Option<AddOnMissing> {
        let found = std::iter::once(&self.program)
            .chain(&self.or)
            .any(|name| shadows_process::find_command(name, path).is_some());
        let install = match &self.install_windows {
            Some(windows) if cfg!(windows) => windows,
            _ => &self.install,
        };
        (!found).then(|| AddOnMissing {
            program: self.program.clone(),
            install: install.clone(),
        })
    }
}

impl Entry {
    fn missing(&self) -> Vec<AddOnMissing> {
        let path = std::env::var_os("PATH").unwrap_or_default();
        self.needs.iter().filter_map(|n| n.missing(&path)).collect()
    }

    fn args(&self, choice: &AddOnChoice) -> Vec<String> {
        let mut args = self.run.args.clone();
        for setting in &self.settings {
            if *choice.settings.get(&setting.id).unwrap_or(&setting.default) {
                args.extend(setting.args.iter().cloned());
            }
        }
        args
    }

    fn view(&self, offered: &[AddOnRole], choice: Option<&AddOnChoice>) -> AddOn {
        let choice = choice.cloned().unwrap_or_default();
        let of = |roles: &[AddOnRole]| -> Vec<AddOnRole> {
            offered
                .iter()
                .copied()
                .filter(|r| roles.contains(r))
                .collect()
        };
        let args = self.args(&choice);
        AddOn {
            id: self.id.clone(),
            name: self.name.clone(),
            gives: self.gives.clone(),
            license: self.license.clone(),
            source: self.source.clone(),
            command: std::iter::once(&self.run.program)
                .chain(&args)
                .map(String::as_str)
                .collect::<Vec<_>>()
                .join(" "),
            installs_on_machine: self.installs_on_machine,
            asks: self.asks,
            missing: self.missing(),
            secrets: self.secrets.clone(),
            settings: self
                .settings
                .iter()
                .map(|setting| AddOnSetting {
                    id: setting.id.clone(),
                    label: setting.label.clone(),
                    on: *choice.settings.get(&setting.id).unwrap_or(&setting.default),
                })
                .collect(),
            suits: of(&self.roles),
            roles: of(&choice.roles),
        }
    }

    /// The server's command, in the folder Shadows keeps for it when the project lacks the
    /// file it reads.
    fn command(
        &self,
        choice: &AddOnChoice,
        project: &Path,
        data: &Path,
        browser: Option<&str>,
    ) -> std::io::Result<(String, Vec<String>)> {
        let program = self.run.program.clone();
        let mut args = match self.in_open_browser.as_ref().zip(browser) {
            Some((open, address)) => {
                let mut args = open.args.clone();
                args.push(address.into());
                args
            }
            None => self.args(choice),
        };
        if let Some(without) = &self.folder_without
            && !project.join(&without.file).is_file()
        {
            let folder = data.join("add-ons").join(&self.id);
            std::fs::create_dir_all(&folder)?;
            for (name, body) in &without.files {
                std::fs::write(folder.join(name), serde_json::to_vec_pretty(body)?)?;
            }
            args.insert(0, program);
            let folder = folder.to_string_lossy().into_owned();
            args.splice(0..0, ["-e".into(), IN_FOLDER.into(), folder]);
            return Ok(("node".into(), args));
        }
        let path = std::env::var_os("PATH").unwrap_or_default();
        let script = shadows_process::find_command(&program, &path)
            .and_then(|found| found.extension().map(std::ffi::OsStr::to_ascii_lowercase))
            .is_some_and(|ending| ending == "cmd" || ending == "bat");
        if script {
            args.splice(0..0, ["/c".into(), program]);
            return Ok(("cmd".into(), args));
        }
        Ok((program, args))
    }
}

impl Extensions {
    pub async fn add_ons(&self, project: &ProjectId) -> Result<ProjectAddOns, ExtensionsError> {
        let (assistant, choices) = self.store.add_on_choices(project).await?;
        let roles = Self::roles_of(assistant);
        Ok(ProjectAddOns {
            add_ons: CATALOG
                .iter()
                .map(|entry| entry.view(&roles, choices.get(&entry.id)))
                .collect(),
            roles,
        })
    }

    fn roles_of(assistant: bool) -> Vec<AddOnRole> {
        if assistant {
            vec![AddOnRole::Aylul]
        } else {
            vec![AddOnRole::Planner, AddOnRole::Designer, AddOnRole::Executor]
        }
    }

    /// Saves which roles have an add-on and its settings. Conversations that are open and
    /// idle take it at their next turn.
    pub async fn set_add_on(
        &self,
        command_id: String,
        project: &ProjectId,
        id: &str,
        mut choice: AddOnChoice,
    ) -> Result<AddOn, ExtensionsError> {
        let entry = Self::entry(id)?;
        let (assistant, _) = self.store.add_on_choices(project).await?;
        let offered = Self::roles_of(assistant);
        choice.roles.sort();
        choice.roles.dedup();
        if choice.roles.iter().any(|role| !offered.contains(role)) {
            return Err(ExtensionsError::Invalid(
                "this project has no agent in that role".into(),
            ));
        }
        if let Some(unknown) = choice
            .settings
            .keys()
            .find(|key| !entry.settings.iter().any(|s| s.id == **key))
        {
            return Err(ExtensionsError::Invalid(format!(
                "{} has no setting `{unknown}`",
                entry.name
            )));
        }
        let command = CommandContext::user(
            command_id,
            "add_on.set",
            serde_json::json!({"project": project, "add_on": id, "choice": choice}),
        );
        self.store.set_add_on(command, project, id, &choice).await?;
        Ok(entry.view(&offered, Some(&choice)))
    }

    fn entry(id: &str) -> Result<&'static Entry, ExtensionsError> {
        CATALOG
            .iter()
            .find(|entry| entry.id == id)
            .ok_or(ExtensionsError::NotFound)
    }

    /// What a session of `role` opens with. `values` are the project's own, by name; each
    /// server is given only the ones its entry names. `browser` is the desktop's, while it is open.
    pub async fn opened_add_ons(
        &self,
        project: &ProjectId,
        role: AddOnRole,
        folder: &Path,
        data: &Path,
        browser: Option<&str>,
        value: impl Fn(&str) -> Option<String>,
    ) -> Result<Vec<OpenedAddOn>, ExtensionsError> {
        let (_, choices) = self.store.add_on_choices(project).await?;
        let mut opened = Vec::new();
        for entry in CATALOG.iter() {
            let Some(choice) = choices.get(&entry.id).filter(|c| c.roles.contains(&role)) else {
                continue;
            };
            let missing = entry.missing();
            let server = if missing.is_empty() {
                let (command, args) =
                    entry
                        .command(choice, folder, data, browser)
                        .map_err(|error| {
                            ExtensionsError::Invalid(format!("{}: {error}", entry.name))
                        })?;
                let network = std::env::vars()
                    .filter(|(name, _)| NETWORK.contains(&name.to_ascii_uppercase().as_str()));
                let secrets = entry
                    .secrets
                    .iter()
                    .filter_map(|secret| Some((secret.name.clone(), value(&secret.name)?)));
                let env = network.chain(secrets).collect();
                Some(McpServerConfig::Stdio {
                    name: entry.server.clone(),
                    command,
                    args,
                    env,
                    rules: Vec::new(),
                })
            } else {
                None
            };
            opened.push(OpenedAddOn {
                name: entry.name.clone(),
                server,
                asks: entry.asks,
                about: match entry.in_open_browser.as_ref().zip(browser) {
                    Some((open, _)) => open.r#use.clone(),
                    None => entry.r#use.clone(),
                },
                missing,
            });
        }
        Ok(opened)
    }

    /// Changes whenever the project's choices do, and when `browser`, the desktop's, opens or
    /// closes under an add-on that works in it.
    pub async fn add_on_stamp(
        &self,
        project: &ProjectId,
        browser: Option<&str>,
    ) -> Result<String, ExtensionsError> {
        let stamp = self.store.add_on_stamp(project).await?;
        let Some(browser) = browser else {
            return Ok(stamp);
        };
        let (_, choices) = self.store.add_on_choices(project).await?;
        let uses = |entry: &Entry| {
            let choice = choices.get(&entry.id);
            entry.in_open_browser.is_some() && choice.is_some_and(|c| !c.roles.is_empty())
        };
        Ok(if CATALOG.iter().any(uses) {
            format!("{stamp} {browser}")
        } else {
            stamp
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn npx_runs_an_exact_version_of_an_add_on_never_the_newest() {
        for entry in CATALOG.iter().filter(|entry| entry.run.program == "npx") {
            let open = entry.in_open_browser.as_ref().map(|open| &open.args);
            for args in [Some(&entry.run.args), open].into_iter().flatten() {
                let package = args.iter().find(|arg| !arg.starts_with('-'));
                let version = package.and_then(|name| name.get(1..)?.split_once('@'));
                assert!(
                    version.is_some_and(|(_, v)| v.split('.').count() == 3
                        && v.split('.').all(|n| n.parse::<u32>().is_ok())),
                    "{} runs {package:?}, which can change without a change here",
                    entry.id
                );
            }
        }
    }
}
