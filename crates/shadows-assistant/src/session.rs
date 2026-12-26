//! One job: a conversation on disk, one JSON line for each thing said.
//!
//! Lines are only ever added: the API ties a model's reasoning to what came before it, and a
//! conversation that was cut off must open again. A line `reset` starts the history over from a
//! summary, and `instead_of` puts others in the place of the last messages; what was before
//! them stays in the file.
use anthropic::types::beta::messages::{
    BetaContentBlockParam, BetaMessageContentParam, BetaMessageParam, BetaToolResultBlockParam,
};
use serde_json::{Value, json};
use shadows_agent::assistant::conversation;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

/// How long a tool's result or an old message may be, in characters, before a request that was
/// refused is sent without the rest of it.
const LIGHT: usize = 1_000;
const LIGHT_WORDS: usize = 20_000;

pub(crate) struct History {
    file: PathBuf,
    messages: Vec<BetaMessageParam>,
    /// The tokens the provider last counted in it; 0 when none did since it was opened.
    pub(crate) held: u64,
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
            held: 0,
        })
    }

    /// `None` when this home holds no conversation `id`. Only reads: a turn answers the calls
    /// that were cut off, so a conversation that is still running can be read beside it.
    pub(crate) fn open(home: &Path, id: &str) -> std::io::Result<Option<Self>> {
        // The id becomes a file name, so it is one this engine gave.
        let Some(file) = conversation(home, id) else {
            return Ok(None);
        };
        let bytes = match std::fs::read(&file) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        let mut messages = Vec::new();
        for line in bytes.split(|byte| *byte == b'\n') {
            // A line half written when the machine stopped is left out, even one that ends
            // inside a letter.
            let Ok(Value::Object(mut line)) = serde_json::from_slice(line) else {
                continue;
            };
            if line.contains_key("unsaid") {
                messages.pop();
                continue;
            }
            if let Some(last) = line.get("instead_of").and_then(Value::as_u64) {
                let kept = messages.len().saturating_sub(last as usize);
                messages.truncate(kept);
                if let Some(Value::Array(others)) = line.remove("messages") {
                    messages.extend(others.into_iter().map(BetaMessageParam::from_raw));
                }
                continue;
            }
            if line.contains_key("reset") {
                messages.clear();
            }
            if let Some(message @ Value::Object(_)) = line.remove("message") {
                messages.push(BetaMessageParam::from_raw(message));
            }
        }
        Ok(Some(Self {
            file,
            messages,
            held: 0,
        }))
    }

    /// Copies a conversation under a new id, for one that branches. `false` when this home
    /// does not hold it.
    pub(crate) fn fork(home: &Path, from: &str, id: &str) -> std::io::Result<bool> {
        let (Some(from), Some(to)) = (conversation(home, from), conversation(home, id)) else {
            return Ok(false);
        };
        match std::fs::copy(from, to) {
            Ok(_) => Ok(true),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error),
        }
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

    /// Whether the last message is the person's own words and answers no tool call.
    pub(crate) fn ends_with_words(&self) -> bool {
        matches!(self.messages.last(), Some(last @ BetaMessageParam::User(_)) if !answers(last))
    }

    /// Takes the last message back: its provider refused it, and would refuse every later one
    /// with it.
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
        self.held = 0;
        Ok(())
    }

    /// What the model has not answered yet, with no picture and no long result of a tool, each
    /// replaced by `why`: a provider that refused the history may take it so. What the person
    /// said last stays whole. `None` when there is nothing to leave out.
    pub(crate) fn lighter(&self, why: &str) -> Option<Vec<BetaMessageParam>> {
        let answered = |m: &BetaMessageParam| matches!(m, BetaMessageParam::Assistant(_));
        let from = self
            .messages
            .iter()
            .rposition(answered)
            .map_or(0, |at| at + 1);
        let to = self.messages.len() - usize::from(self.ends_with_words());
        let mut left_out = false;
        let mut open = self.messages[from..].to_vec();
        for message in open.iter_mut().take(to.saturating_sub(from)) {
            if let Some(light) = lighter(message, why) {
                *message = light;
                left_out = true;
            }
        }
        left_out.then_some(open)
    }

    /// Puts `last` in the place of as many messages at the end.
    pub(crate) fn replace_last(&mut self, last: Vec<BetaMessageParam>) -> std::io::Result<()> {
        self.write(&json!({ "instead_of": last.len(), "messages": last }))?;
        self.messages.truncate(self.messages.len() - last.len());
        self.messages.extend(last);
        Ok(())
    }

    /// The whole conversation with nothing long in it, to sum up what no longer fits.
    pub(crate) fn outline(&self) -> Vec<BetaMessageParam> {
        let light = |m: &BetaMessageParam| {
            lighter(m, "It is too long to be read again.").unwrap_or_else(|| m.clone())
        };
        self.messages.iter().map(light).collect()
    }

    /// Every tool call needs its result before anything else is said: one that was cut off is
    /// told `why`, and a search of the provider's own that was cut off is left out.
    pub(crate) fn close(&mut self, why: &str) -> std::io::Result<()> {
        let Some(last @ BetaMessageParam::Assistant(_)) = self.messages.last() else {
            return Ok(());
        };
        let mut last = serde_json::to_value(last)?;
        let Some(blocks) = last["content"].as_array_mut() else {
            return Ok(());
        };
        let answered: Vec<Value> = blocks.iter().map(|b| b["tool_use_id"].clone()).collect();
        let all = blocks.len();
        blocks.retain(|b| b["type"] != "server_tool_use" || answered.contains(&b["id"]));
        let results: Vec<BetaToolResultBlockParam> = blocks
            .iter()
            .filter(|block| block["type"] == "tool_use")
            .filter_map(|block| block["id"].as_str())
            .map(|id| {
                BetaToolResultBlockParam::new(id)
                    .content(why)
                    .is_error(true)
            })
            .collect();
        if blocks.is_empty() {
            self.unsay()?;
        } else if blocks.len() < all {
            self.replace_last(vec![BetaMessageParam::from_raw(last)])?;
        }
        if results.is_empty() {
            return Ok(());
        }
        self.push(BetaMessageParam::user(results))
    }

    /// Adds `line` on a line of its own, also after one that was only half written.
    fn write(&self, line: &Value) -> std::io::Result<()> {
        let mut file = std::fs::OpenOptions::new()
            .read(true)
            .append(true)
            .open(&self.file)?;
        let mut bytes = Vec::new();
        if file.seek(SeekFrom::End(0))? > 0 {
            let mut last = [0];
            file.seek(SeekFrom::End(-1))?;
            file.read_exact(&mut last)?;
            if last != *b"\n" {
                bytes.push(b'\n');
            }
        }
        serde_json::to_writer(&mut bytes, line)?;
        bytes.push(b'\n');
        file.write_all(&bytes)
    }
}

fn answers(message: &BetaMessageParam) -> bool {
    let BetaMessageParam::User(user) = message else {
        return false;
    };
    let BetaMessageContentParam::Blocks(blocks) = &user.content else {
        return false;
    };
    let result = |b: &BetaContentBlockParam| matches!(b, BetaContentBlockParam::ToolResult(_));
    blocks.iter().any(result)
}

/// A message of the person's side with its pictures, its long results and the rest of its long
/// words left out. `None` when it has none.
fn lighter(message: &BetaMessageParam, why: &str) -> Option<BetaMessageParam> {
    if !matches!(message, BetaMessageParam::User(_)) {
        return None;
    }
    let mut message = serde_json::to_value(message).ok()?;
    let mut left_out = false;
    for block in message["content"].as_array_mut()? {
        match block["type"].as_str() {
            Some("tool_result") => {
                let parts = block["content"].as_array().into_iter().flatten();
                let text = parts.clone().filter_map(|part| part["text"].as_str());
                let long = text.map(|text| text.chars().count()).sum::<usize>() > LIGHT;
                if long || parts.clone().any(|part| part["type"] == "image") {
                    // It ran: a call that sent a mail must not be made again to see its answer.
                    block["content"] = format!(
                        "The tool ran, but its result could not be sent to you. {why} \
                         Ask for a smaller part of it, or for it in another form."
                    )
                    .into();
                    block["is_error"] = true.into();
                    left_out = true;
                }
            }
            Some("image") => {
                *block = json!({"type": "text", "text": "[a picture that could not be sent]"});
                left_out = true;
            }
            Some("text") => {
                let text = block["text"].as_str().unwrap_or_default();
                if let Some((cut, _)) = text.char_indices().nth(LIGHT_WORDS) {
                    block["text"] = format!("{} [cut here: too long]", &text[..cut]).into();
                    left_out = true;
                }
            }
            _ => {}
        }
    }
    left_out.then(|| BetaMessageParam::from_raw(message))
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
        // The machine stops in the middle of a line, and of an Arabic letter in it.
        let file = home.path().join(format!("conversations/{id}.jsonl"));
        let mut bytes = std::fs::read(&file).unwrap();
        let half = "{\"message\": {\"role\": \"user\", \"content\": \"مر".as_bytes();
        bytes.extend_from_slice(&half[..half.len() - 1]);
        std::fs::write(&file, &bytes).unwrap();

        // A branch and a look at it leave the file as it is, for it may still be running.
        let branch = uuid::Uuid::new_v4().to_string();
        assert!(History::fork(home.path(), &id, &branch).unwrap());
        let mut opened = History::open(home.path(), &id).unwrap().unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), bytes);
        opened.close("cut off").unwrap();
        let kept = said(&opened);
        assert_eq!(kept.len(), 3, "{kept:?}");
        assert!(kept[0].contains("a summary"));
        assert!(kept[2].contains("t1") && kept[2].contains("is_error"));
        // What was added after the half line is read too, and the branch goes on beside it.
        let again = History::open(home.path(), &id).unwrap().unwrap();
        assert_eq!(said(&again), kept);
        let branch = History::open(home.path(), &branch).unwrap().unwrap();
        assert_eq!(branch.messages().len(), 2);
        assert!(History::open(home.path(), "../x").unwrap().is_none());
    }
}
