//! One job: the rules a saved environment keeps.
use crate::run::SETUP;
use crate::{CommandLine, EnvironmentContent, EnvironmentError, RunCommand};
use core_secrets::Secrets;
use std::collections::BTreeSet;

const MAX_ITEMS: usize = 200;
const MAX_TEXT: usize = 32_768;

fn invalid(text: impl Into<String>) -> EnvironmentError {
    EnvironmentError::Invalid(text.into())
}

fn text(what: &str, value: &str, limit: usize) -> Result<(), EnvironmentError> {
    if value.len() > limit || value.contains('\0') {
        return Err(invalid(format!("{what} is too long or holds a null byte")));
    }
    Ok(())
}

impl EnvironmentContent {
    /// The content with blank options left out, or the first rule it breaks.
    pub(crate) fn checked(mut self) -> Result<Self, EnvironmentError> {
        if self.variables.len() > MAX_ITEMS
            || self.commands.len() > MAX_ITEMS
            || self.secret_names.len() > MAX_ITEMS
        {
            return Err(invalid(format!(
                "an environment holds at most {MAX_ITEMS} of each"
            )));
        }
        let mut names = BTreeSet::new();
        for variable in &self.variables {
            Secrets::validate_project_name(&variable.name)?;
            text(&variable.name, &variable.value, MAX_TEXT)?;
            if !names.insert(variable.name.as_str()) {
                return Err(invalid(format!("{} is set twice", variable.name)));
            }
        }
        for name in &self.secret_names {
            Secrets::validate_project_name(name)?;
            if !names.insert(name) {
                return Err(invalid(format!("{name} is named twice")));
            }
        }
        for script in [
            &mut self.setup.linux,
            &mut self.setup.macos,
            &mut self.setup.windows,
        ] {
            *script = script.take().filter(|body| !body.trim().is_empty());
            if let Some(body) = script {
                text("the setup script", body, MAX_TEXT)?;
            }
        }
        self.dev_url = Self::url(self.dev_url.take())?;
        let mut ids = BTreeSet::new();
        for command in &mut self.commands {
            command.check()?;
            if !ids.insert(command.id.clone()) {
                return Err(invalid(format!("two commands are called `{}`", command.id)));
            }
        }
        Ok(self)
    }

    fn url(url: Option<String>) -> Result<Option<String>, EnvironmentError> {
        let url = url
            .map(|url| url.trim().to_owned())
            .filter(|url| !url.is_empty());
        match &url {
            Some(url)
                if url.len() > 2048
                    || !(url.starts_with("http://") || url.starts_with("https://"))
                    || url.chars().any(|c| c.is_whitespace() || c.is_control()) =>
            {
                Err(invalid(format!("`{url}` is not an http address")))
            }
            _ => Ok(url),
        }
    }
}

impl RunCommand {
    fn check(&mut self) -> Result<(), EnvironmentError> {
        let id = &self.id;
        if !Self::is_id(id) || id == SETUP {
            return Err(invalid(format!(
                "`{id}` is not a command id: use up to 64 lowercase letters, digits, - and _, \
                 and not `{SETUP}`"
            )));
        }
        self.name = self.name.trim().to_owned();
        if self.name.is_empty() {
            self.name = self.id.clone();
        }
        text("a command's name", &self.name, 200)?;
        match &self.run {
            CommandLine::Program { program, args } => {
                if program.trim().is_empty() {
                    return Err(invalid(format!("`{id}` names no program")));
                }
                for part in std::iter::once(program).chain(args) {
                    text("a command's argument", part, MAX_TEXT)?;
                }
            }
            CommandLine::Shell { line } => {
                if line.trim().is_empty() {
                    return Err(invalid(format!("`{id}` has no command line")));
                }
                text("a command line", line, 8_000)?;
            }
        }
        self.folder = self
            .folder
            .take()
            .map(|folder| folder.trim().trim_end_matches('/').to_owned())
            .filter(|folder| !folder.is_empty() && folder != ".");
        if let Some(folder) = &self.folder {
            text("a folder", folder, 4_096)?;
            let inside = std::path::Path::new(folder)
                .components()
                .all(|part| matches!(part, std::path::Component::Normal(_)));
            if !inside {
                return Err(invalid(format!(
                    "`{folder}` is not a folder inside the project"
                )));
            }
        }
        if self.port == Some(0) {
            self.port = None;
        }
        self.url = EnvironmentContent::url(self.url.take())?;
        Ok(())
    }

    fn is_id(id: &str) -> bool {
        (1..=64).contains(&id.len())
            && !id.starts_with(['-', '_'])
            && id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
    }
}
