//! One job: a conversation on disk, one JSON line for each thing said.
//!
//! Lines are only ever added: the API ties a model's reasoning to what came before it, and a
//! conversation that was cut off must open again. A line `reset` starts the history over from a
//! summary; what was before it stays in the file.
use anthropic::types::beta::messages::{
    BetaContentBlockParam, BetaMessageContentParam, BetaMessageParam, BetaToolResultBlockParam,
};
use serde_json::{Value, json};
use shadows_agent::assistant::conversation;
use std::io::Write;
use std::path::{Path, PathBuf};

pub(crate) struct History {
    file: PathBuf,
    messages: Vec<BetaMessageParam>,
}

impl History {
    pub(crate) fn create(home: &Path, id: &str) -> std::io::Result<Self> {
        let file = conversation(home, id).ok_or(std::io::ErrorKind::InvalidInput)?;
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder)?;
        }
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&file)?;
        Ok(Self {
            file,
            messages: vec![],
        })
    }

    /// `None` when this home holds no conversation `id`.
    pub(crate) fn open(home: &Path, id: &str) -> std::io::Result<Option<Self>> {
        // The id becomes a file name, so it is one this engine gave.
        let Some(file) = conversation(home, id) else {
            return Ok(None);
        };
        let text = match std::fs::read_to_string(&file) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        let mut messages = Vec::new();
        for line in text.lines() {
            // A last line half written when the machine stopped is left out.
            let Ok(mut line) = serde_json::from_str::<Value>(line) else {
                continue;
            };
            if line.get("unsaid").is_some() {
                messages.pop();
                continue;
            }
            if line.get("reset").is_some() {
                messages.clear();
            }
            messages.push(BetaMessageParam::from_raw(line["message"].take()));
        }
        // What is added next starts on a line of its own.
        if !text.is_empty() && !text.ends_with('\n') {
            std::fs::OpenOptions::new()
                .append(true)
                .open(&file)?
                .write_all(b"\n")?;
        }
        let mut history = Self { file, messages };
        history.answer_open_calls("Shadows closed before this finished.")?;
        Ok(Some(history))
    }

    /// A copy under a new id, for a conversation that branches.
    pub(crate) fn fork(home: &Path, from: &str, id: &str) -> std::io::Result<Option<Self>> {
        if Self::open(home, from)?.is_none() {
            return Ok(None);
        }
        if let (Some(from), Some(to)) = (conversation(home, from), conversation(home, id)) {
            std::fs::copy(from, to)?;
        }
        Self::open(home, id)
    }

    pub(crate) fn messages(&self) -> &[BetaMessageParam] {
        &self.messages
    }

    pub(crate) fn push(&mut self, message: impl Into<BetaMessageParam>) -> std::io::Result<()> {
        let message = message.into();
        self.write(&json!({ "message": message }))?;
        self.messages.push(message);
        Ok(())
    }

    /// Takes the last message back: the model never answered it, and a message its provider
    /// refuses would have every later one refused too.
    pub(crate) fn unsay(&mut self) -> std::io::Result<()> {
        self.write(&json!({ "unsaid": true }))?;
        self.messages.pop();
        Ok(())
    }

    /// The history starts over from `summary`.
    pub(crate) fn reset(&mut self, summary: String) -> std::io::Result<()> {
        let message = BetaMessageParam::user(summary);
        self.write(&json!({ "reset": true, "message": message }))?;
        self.messages = vec![message];
        Ok(())
    }

    /// Every tool call needs its result before anything else is said; one that was cut off
    /// is told `why`.
    pub(crate) fn answer_open_calls(&mut self, why: &str) -> std::io::Result<()> {
        let Some(BetaMessageParam::Assistant(last)) = self.messages.last() else {
            return Ok(());
        };
        let BetaMessageContentParam::Blocks(blocks) = &last.content else {
            return Ok(());
        };
        let results: Vec<BetaToolResultBlockParam> = blocks
            .iter()
            .filter_map(|block| match block {
                BetaContentBlockParam::ToolUse(call) => Some(
                    BetaToolResultBlockParam::new(&call.id)
                        .content(why)
                        .is_error(true),
                ),
                _ => None,
            })
            .collect();
        if results.is_empty() {
            return Ok(());
        }
        self.push(BetaMessageParam::user(results))
    }

    fn write(&self, line: &Value) -> std::io::Result<()> {
        let mut file = std::fs::OpenOptions::new().append(true).open(&self.file)?;
        let mut bytes = serde_json::to_vec(line)?;
        bytes.push(b'\n');
        file.write_all(&bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anthropic::types::beta::messages::BetaMessageParam as Message;

    fn said(history: &History) -> Vec<String> {
        let list = history.messages().iter();
        list.map(|m| serde_json::to_value(m).unwrap()["content"].to_string())
            .collect()
    }

    #[test]
    fn a_conversation_that_was_cut_off_opens_again() {
        let home = tempfile::tempdir().unwrap();
        let id = uuid::Uuid::new_v4().to_string();
        let mut history = History::create(home.path(), &id).unwrap();
        history.push(Message::user("before")).unwrap();
        history.reset("a summary".into()).unwrap();
        history.push(Message::user("refused")).unwrap();
        history.unsay().unwrap();
        history
            .push(Message::from_raw(json!({"role": "assistant", "content": [
                {"type": "tool_use", "id": "t1", "name": "look", "input": {}}
            ]})))
            .unwrap();
        // The machine stops in the middle of a line.
        let file = home.path().join(format!("conversations/{id}.jsonl"));
        let mut bytes = std::fs::read(&file).unwrap();
        bytes.extend_from_slice(b"{\"message\": {\"ro");
        std::fs::write(&file, bytes).unwrap();

        let opened = History::open(home.path(), &id).unwrap().unwrap();
        let said = said(&opened);
        assert_eq!(said.len(), 3, "{said:?}");
        assert!(said[0].contains("a summary"));
        assert!(said[2].contains("t1") && said[2].contains("is_error"));
        // What was added after the half line is read too.
        let again = History::open(home.path(), &id).unwrap().unwrap();
        assert_eq!(again.messages().len(), 3);
        assert!(History::open(home.path(), "../x").unwrap().is_none());
    }
}
