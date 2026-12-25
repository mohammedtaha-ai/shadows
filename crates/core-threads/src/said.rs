//! One job: the messages that hold the words a person remembers.
//!
//! Nothing is indexed: the messages are read, newest conversation first, a short while at a time.
//! Only messages are read, so no tool call, output, card or notice can be found.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use crate::{Said, SaidHit, SaidMark, Threads, ThreadsError};

/// Most messages one answer holds.
const HITS: usize = 20;
/// Most messages of one conversation, so that one long talk does not fill the answer.
const OF_ONE: usize = 3;
/// Messages read at a time. Between two reads an asker who went away ends the search.
const AT_ONCE: i64 = 200;
/// No conversation is begun after this; the answer says where the next one goes on.
const LONGEST: Duration = Duration::from_millis(400);
/// Letters shown of a message, and how many of them stand before the match.
const SHOWN: usize = 160;
const BEFORE: usize = 40;

impl Threads {
    /// What people and agents wrote that holds every one of `words`, whichever way either spells
    /// them; `from` is the `next` of the answer before. A removed conversation or project, an
    /// agent group's member threads and the threads executors run in are never read.
    pub async fn said(&self, words: &str, from: Option<&str>) -> Result<Said, ThreadsError> {
        let words = words_of(words);
        if words.iter().map(|word| word.chars().count()).sum::<usize>() < 2 {
            return Err(ThreadsError::InvalidCommand(
                "Give at least two letters to look for.".into(),
            ));
        }
        let from = from.map(|from| from.split_once('/').unwrap_or((from, "")));
        let began = Instant::now();
        let live = self.projects.list().await?;
        let live: HashSet<_> = live.into_iter().map(|project| project.id).collect();
        let mut talks = self.store.talks(from).await?;
        talks.retain(|talk| live.contains(&talk.project_id));

        let mut hits = Vec::new();
        for (read, talk) in talks.iter().enumerate() {
            // One is always read, so whoever goes on from `next` comes to the end.
            if read > 0 && (hits.len() + OF_ONE > HITS || began.elapsed() >= LONGEST) {
                let next = Some(format!("{}/{}", talk.last_at, talk.id.as_str()));
                return Ok(Said { hits, next });
            }
            let (mut before, mut of_one) = (i64::MAX, 0);
            loop {
                let messages = self.store.messages(talk, before, AT_ONCE).await?;
                let whole = messages.len() < AT_ONCE as usize;
                for message in messages {
                    before = message.ordinal;
                    if of_one == OF_ONE || !holds(&message.body, &words) {
                        continue;
                    }
                    of_one += 1;
                    let (excerpt, marks) = excerpt(&message.body, &words);
                    hits.push(SaidHit {
                        project_id: talk.project_id.clone(),
                        thread_id: talk.id.clone(),
                        title: talk.title.clone(),
                        agent: talk.agent.clone(),
                        ordinal: message.ordinal,
                        by: message.by,
                        at: message.at,
                        excerpt,
                        marks,
                    });
                }
                if whole || of_one == OF_ONE {
                    break;
                }
            }
        }
        Ok(Said { hits, next: None })
    }
}

/// One letter as it is compared: Arabic is typed without its vowel marks, and its hamzas and
/// endings vary by hand. The page folds what it searches by itself the same way (`matching.ts`).
fn folded(letter: char) -> Option<char> {
    match letter {
        '\0'..='\u{7F}' => Some(letter.to_ascii_lowercase()),
        '\u{64B}'..='\u{652}' | '\u{670}' | '\u{640}' => None,
        'أ' | 'إ' | 'آ' | 'ٱ' => Some('ا'),
        'ى' => Some('ي'),
        'ة' => Some('ه'),
        // The rest of the Arabic letters: they have one case, and most of what is read is these.
        '\u{600}'..='\u{6FF}' => Some(letter),
        _ => letter.to_lowercase().next(),
    }
}

fn words_of(typed: &str) -> Vec<String> {
    let words = typed.split_whitespace();
    let words = words.map(|word| word.chars().filter_map(folded).collect());
    words.filter(|word: &String| !word.is_empty()).collect()
}

fn holds(body: &str, words: &[String]) -> bool {
    let mut text = String::with_capacity(body.len());
    text.extend(body.chars().filter_map(folded));
    words.iter().all(|word| text.contains(word.as_str()))
}

/// The part of `body` around the longest word, as it was written, and where the words stand in it.
fn excerpt(body: &str, words: &[String]) -> (String, Vec<SaidMark>) {
    let (places, letters): (Vec<usize>, Vec<char>) = body
        .char_indices()
        .filter_map(|(at, letter)| Some((at, folded(letter)?)))
        .unzip();
    let words: Vec<Vec<char>> = words.iter().map(|word| word.chars().collect()).collect();
    let stands = |word: &[char], from: usize| {
        letters[from..]
            .windows(word.len())
            .position(|there| there == word)
            .map(|at| from + at)
    };
    let longest = words.iter().max_by_key(|word| word.len());
    let (at, length) = longest
        .and_then(|word| Some((stands(word, 0)?, word.len())))
        .unwrap_or((0, 0));
    let space = |at: &usize| letters[*at].is_whitespace();

    // Whole words at both ends, where the text has spaces.
    let early = at.saturating_sub(BEFORE);
    let start = match early {
        0 => 0,
        _ => (early..at).find(space).map_or(early, |at| at + 1),
    };
    let late = (start + SHOWN).max(at + length).min(letters.len());
    let end = match late == letters.len() {
        true => late,
        false => (at + length..late).rev().find(space).unwrap_or(late),
    };
    let place = |at: usize| places.get(at).copied().unwrap_or(body.len());

    let mut found: Vec<(usize, usize)> = Vec::new();
    for word in &words {
        let mut from = start;
        while let Some(at) = stands(word, from).filter(|at| at + word.len() <= end) {
            found.push((at, at + word.len()));
            from = at + word.len();
        }
    }
    found.sort_unstable();
    found.dedup_by(|next, kept| {
        let joined = next.0 <= kept.1;
        if joined {
            kept.1 = kept.1.max(next.1);
        }
        joined
    });
    let units = |from: usize, to: usize| {
        let units = body[place(from)..place(to)].encode_utf16().count();
        u32::try_from(units).unwrap_or(u32::MAX)
    };
    let marks = found.into_iter().map(|(from, to)| SaidMark {
        start: units(start, from),
        length: units(from, to),
    });
    let marks = marks.collect();
    (body[place(start)..place(end)].to_owned(), marks)
}
