//! One job: keeping secret values out of a text.
use crate::token_shape::TokenShape;

/// A shorter value is part of ordinary text, and hiding it would garble every line.
const SHORTEST: usize = 4;

/// Replaces each secret's value by `[secret NAME]`: in a stream read in pieces, or in a whole
/// text. A value split across two reads is still found: the end of a piece that could begin one
/// waits for the next.
#[derive(Clone, Default)]
pub struct Redactor {
    /// Longest first, so a value that contains another is replaced whole.
    values: Vec<(Vec<u8>, Vec<u8>)>,
    pending: Vec<u8>,
}

impl Redactor {
    /// Over each secret's name and value.
    pub fn new(secrets: &[(String, String)]) -> Self {
        let mut values = Vec::new();
        for (name, value) in secrets {
            // A program may print a value of several lines, such as a key, line by line.
            for part in std::iter::once(value.as_str()).chain(value.lines()) {
                let part = part.trim();
                if part.len() >= SHORTEST {
                    values.push((
                        part.as_bytes().to_vec(),
                        format!("[secret {name}]").into_bytes(),
                    ));
                }
            }
        }
        values.sort_by_key(|(value, _)| std::cmp::Reverse(value.len()));
        values.dedup_by(|a, b| a.0 == b.0);
        Self {
            values,
            pending: Vec::new(),
        }
    }

    /// The part of the stream that is safe to pass on now.
    pub fn push(&mut self, bytes: &[u8]) -> Vec<u8> {
        if self.values.is_empty() {
            return bytes.to_vec();
        }
        self.pending.extend_from_slice(bytes);
        self.take(false)
    }

    /// The rest, once the stream ended.
    pub fn finish(&mut self) -> Vec<u8> {
        self.take(true)
    }

    /// A whole text that is kept: without the saved values, and without what has the shape of a
    /// secret nobody saved. A stream passes such a shape, since a person may run a command to
    /// read a token it prints.
    pub fn text(&self, text: &str) -> String {
        let mut whole = Self {
            values: self.values.clone(),
            pending: text.as_bytes().to_vec(),
        };
        TokenShape::hide(&String::from_utf8_lossy(&whole.take(true)))
    }

    fn take(&mut self, last: bool) -> Vec<u8> {
        let input = std::mem::take(&mut self.pending);
        let mut out = Vec::with_capacity(input.len());
        let mut at = 0;
        while at < input.len() {
            let rest = &input[at..];
            if !last
                && self
                    .values
                    .iter()
                    .any(|(v, _)| v.len() > rest.len() && v.starts_with(rest))
            {
                self.pending = rest.to_vec();
                break;
            }
            // What is hidden already stays as it is, even when a value is a word of the mark:
            // a kept text goes through here again.
            if let Some((_, mark)) = self.values.iter().find(|(_, m)| rest.starts_with(m)) {
                out.extend_from_slice(mark);
                at += mark.len();
                continue;
            }
            match self
                .values
                .iter()
                .find(|(value, _)| rest.starts_with(value))
            {
                Some((value, mark)) => {
                    out.extend_from_slice(mark);
                    at += value.len();
                }
                None => {
                    out.push(input[at]);
                    at += 1;
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::Redactor;

    #[test]
    fn what_is_hidden_already_stays_as_it_is() {
        let redactor = Redactor::new(&[("KEY".to_string(), "secret".to_string())]);
        let kept = redactor.text("the secret");
        assert_eq!(kept, "the [secret KEY]");
        assert_eq!(redactor.text(&kept), kept);
    }

    #[test]
    fn a_secret_never_passes_whole_or_split_across_reads() {
        let secrets = [
            ("KEY".to_string(), "sk-live-12345".to_string()),
            ("PEM".to_string(), "BEGIN one\nmiddle\nEND one".to_string()),
        ];
        let text = "a sk-live-12345 b sk-live-9 \nmiddle\n sk-li";
        for size in 1..text.len() {
            let mut redactor = Redactor::new(&secrets);
            let mut out = Vec::new();
            for piece in text.as_bytes().chunks(size) {
                out.extend(redactor.push(piece));
            }
            out.extend(redactor.finish());
            assert_eq!(
                String::from_utf8(out).unwrap(),
                "a [secret KEY] b sk-live-9 \n[secret PEM]\n sk-li",
                "read in pieces of {size}"
            );
        }
    }
}
