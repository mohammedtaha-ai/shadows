//! One job: finding the marks Git wrote between two versions of a text.
//!
//! The two commit ids in them tell them from every other line that looks like a mark, such as an
//! example in a manual. The line between the versions carries no id, so it is known by the lines
//! beside it.
use std::collections::HashMap;

type Line = Option<Vec<u8>>;

/// The marks of the one merge that put `own` and `theirs` together.
pub(crate) struct Marks<'a> {
    pub(crate) own: &'a str,
    pub(crate) theirs: &'a str,
}

/// A line between two versions: what stands before it, the line itself, what stands after it.
type Middle = (Line, Vec<u8>, Line);

fn lines(text: &[u8]) -> impl Iterator<Item = &[u8]> {
    text.split(|byte| *byte == b'\n')
        .map(|line| line.strip_suffix(b"\r").unwrap_or(line))
}

/// Whether `line` is nothing but `=`.
fn is_middle(line: &[u8]) -> bool {
    !line.is_empty() && line.iter().all(|byte| *byte == b'=')
}

impl Marks<'_> {
    /// How many signs open or close the versions on this line; none when it is no mark.
    fn signs(&self, line: &[u8]) -> Option<usize> {
        let (sign, id) = match line.first()? {
            b'<' => (b'<', self.own),
            b'>' => (b'>', self.theirs),
            _ => return None,
        };
        let count = line.iter().take_while(|byte| **byte == sign).count();
        let rest = line[count..].strip_prefix(b" ")?;
        rest.starts_with(id.as_bytes()).then_some(count)
    }

    /// Whether Git wrote a mark into `text`.
    pub(crate) fn are_in(&self, text: &[u8]) -> bool {
        lines(text).any(|line| self.signs(line).is_some())
    }

    /// Whether `text` still has a mark, `marked` being what Git wrote.
    pub(crate) fn left_in(&self, text: &[u8], marked: &[u8]) -> bool {
        if self.are_in(text) {
            return true;
        }
        let (found, before) = (self.neighbours(text), self.neighbours(marked));
        // One that stood in a version itself is in Git's text as often, and is no mark.
        self.middles(marked).iter().any(|(middle, marks)| {
            let of = |all: &HashMap<Middle, usize>| all.get(middle).copied().unwrap_or_default();
            of(&found) > of(&before).saturating_sub(*marks)
        })
    }

    /// Every line of `=` in `text` with its neighbours, the other marks left out, and how many
    /// times each is there.
    fn neighbours(&self, text: &[u8]) -> HashMap<Middle, usize> {
        let kept: Vec<&[u8]> = lines(text).filter(|l| self.signs(l).is_none()).collect();
        let at = |at: Option<usize>| at.and_then(|at| kept.get(at)).map(|line| line.to_vec());
        let mut found = HashMap::new();
        for (place, line) in kept.iter().enumerate().filter(|(_, line)| is_middle(line)) {
            let middle = (at(place.checked_sub(1)), line.to_vec(), at(Some(place + 1)));
            *found.entry(middle).or_default() += 1;
        }
        found
    }

    /// Those of `neighbours` that Git wrote between two versions. A place where a version has
    /// such a line itself is passed over: nobody can tell the two apart.
    fn middles(&self, marked: &[u8]) -> HashMap<Middle, usize> {
        let mut found: HashMap<Middle, usize> = HashMap::new();
        let mut open: Option<(usize, Vec<Middle>)> = None;
        let all: Vec<&[u8]> = lines(marked).collect();
        let no_mark = |line: &&&[u8]| self.signs(line).is_none();
        for (place, line) in all.iter().enumerate() {
            match (self.signs(line), &mut open) {
                (Some(signs), None) => open = Some((signs, Vec::new())),
                (Some(_), Some((_, middles))) => {
                    if let [middle] = &middles[..] {
                        *found.entry(middle.clone()).or_default() += 1;
                    }
                    open = None;
                }
                (None, Some((signs, middles))) if is_middle(line) && line.len() == *signs => {
                    let before = all[..place].iter().rev().find(no_mark);
                    let after = all[place + 1..].iter().find(no_mark);
                    let of = |line: Option<&&[u8]>| line.map(|line| line.to_vec());
                    middles.push((of(before), line.to_vec(), of(after)));
                }
                _ => {}
            }
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MARKS: Marks = Marks {
        own: "aaaa",
        theirs: "bbbb",
    };
    const TEXT: &str = "one\n<<<<<<< aaaa\nmine\n=======\nyours\n>>>>>>> bbbb\nend\n";

    fn left(text: &str) -> bool {
        MARKS.left_in(text.as_bytes(), TEXT.as_bytes())
    }

    #[test]
    fn each_mark_alone_is_a_mark_that_was_left() {
        assert!(MARKS.are_in(TEXT.as_bytes()));
        assert!(left(TEXT));
        assert!(left("one\n<<<<<<< aaaa\nmine\nyours\nend\n"));
        assert!(left("one\nmine\n=======\nyours\nend\n"));
        assert!(left("one\r\nmine\r\n=======\r\nyours\r\nend\r\n"));
        assert!(left("one\nmine\nyours\n>>>>>>> bbbb\nend\n"));
    }

    #[test]
    fn a_line_that_only_looks_like_a_mark_is_none() {
        assert!(!left("one\nmine and yours\nend\n"));
        assert!(!left("<<<<<<< HEAD\nx\n=======\ny\n>>>>>>> other\n"));
        assert!(!left("Install\n=======\nmine\nyours\n"));
        // The same line with the same neighbours stood there before the merge.
        let other = "\n=======\n\n";
        let marked = format!("{other}<<<<<<< aaaa\n\n=======\n\n>>>>>>> bbbb\n");
        assert!(!MARKS.left_in(other.as_bytes(), marked.as_bytes()));
        let twice = format!("{other}{other}");
        assert!(MARKS.left_in(twice.as_bytes(), marked.as_bytes()));
    }
}
