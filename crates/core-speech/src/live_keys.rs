//! The person's keys for live calls: which are tried, in what order, and what the provider's
//! refusal says about one of them.
use super::SpeechError;
use super::live::LABEL;
use core_db::Storage;
use serde_json::Value;
use time::{Duration, OffsetDateTime};

/// More keys than this are a mistake, and could not all be tried while a call opens.
pub(super) const MOST_KEYS: usize = 10;
const NAME_CHARS: usize = 40;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum LiveKeyState {
    /// Nothing was asked of the provider with it yet.
    Untried,
    Works,
    /// Its project has used up a limit.
    Limited,
    /// The provider does not take it: it needs another value, or a test that passes.
    Refused,
}

impl LiveKeyState {
    pub(super) const fn as_str(self) -> &'static str {
        match self {
            Self::Untried => "untried",
            Self::Works => "works",
            Self::Limited => "limited",
            Self::Refused => "refused",
        }
    }

    pub(super) fn parse(text: &str) -> Self {
        match text {
            "works" => Self::Works,
            "limited" => Self::Limited,
            "refused" => Self::Refused,
            _ => Self::Untried,
        }
    }
}

/// One of the keys, without its value.
#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct LiveKey {
    pub id: String,
    /// The person's own name for it.
    pub name: String,
    pub state: LiveKeyState,
    /// When its limit ends, if the provider said so.
    pub limited_until: Option<String>,
}

/// A call that was cut off because its key reached a limit, for the one that goes on with it.
#[derive(Debug, Clone, serde::Deserialize, utoipa::ToSchema)]
pub struct LiveCut {
    /// The key that call was opened with.
    pub key: String,
    /// The keys this interruption has used up before it; none is tried twice.
    #[serde(default)]
    pub tried: Vec<String>,
    /// The provider's error as the client got it. Only the limit's end is read from it.
    #[serde(default)]
    pub error: Value,
}

/// A key as it is stored; `secret_scope` is where its value is.
#[derive(Debug, Clone)]
pub(super) struct StoredKey {
    pub id: String,
    pub name: String,
    pub secret_scope: String,
    pub state: LiveKeyState,
    pub limited_until: Option<OffsetDateTime>,
    pub state_at: OffsetDateTime,
    pub revision: i64,
}

impl StoredKey {
    /// The state now: a limit that has ended is one no longer.
    fn state_now(&self, now: OffsetDateTime) -> LiveKeyState {
        // A limit without an end is taken for the day's.
        let ends = (self.limited_until).unwrap_or_else(|| next_day(self.state_at));
        if self.state == LiveKeyState::Limited && now >= ends {
            return LiveKeyState::Works;
        }
        self.state
    }

    pub(super) fn shown(&self, now: OffsetDateTime) -> LiveKey {
        let state = self.state_now(now);
        LiveKey {
            id: self.id.clone(),
            name: self.name.clone(),
            state,
            limited_until: (self.limited_until)
                .filter(|_| state == LiveKeyState::Limited)
                .map(Storage::format_time),
        }
    }
}

/// The keys to try, in order, and those passed over with the reason.
pub(super) fn to_try<'a>(
    keys: &'a [StoredKey],
    cut: Option<&LiveCut>,
    now: OffsetDateTime,
) -> (Vec<&'a StoredKey>, Vec<(&'a StoredKey, Trouble)>) {
    let mut tried = Vec::new();
    let mut last = Vec::new();
    let mut passed = Vec::new();
    for key in keys {
        let limit = Trouble::Limit(key.limited_until.filter(|until| *until > now));
        match key.state_now(now) {
            LiveKeyState::Refused => passed.push((key, Trouble::Refused)),
            _ if cut.is_some_and(|cut| cut.key == key.id || cut.tried.contains(&key.id)) => {
                passed.push((key, limit));
            }
            // Nobody said when this limit ends, so when no other key is left a person who
            // calls may ask again; a call that goes on by itself may not, or it could loop.
            LiveKeyState::Limited if key.limited_until.is_none() && cut.is_none() => {
                last.push(key);
            }
            LiveKeyState::Limited => passed.push((key, limit)),
            LiveKeyState::Untried | LiveKeyState::Works => tried.push(key),
        }
    }
    tried.extend(last);
    (tried, passed)
}

/// Why a key opened no call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Trouble {
    /// Until then, when the provider said so.
    Limit(Option<OffsetDateTime>),
    Refused,
    Unreachable,
    /// The provider's own failure.
    Failing(u16),
    /// The provider did not accept the request: the fault may be the key's or ours.
    Rejected(u16),
    Unexpected,
    /// The stored value cannot be decrypted here.
    Unreadable,
    /// The others took all the time an opening has.
    NoTime,
}

impl Trouble {
    /// A sentence the client knows by heart and can translate; its times are RFC 3339.
    pub(super) fn told(self, name: &str) -> String {
        match self {
            Self::Limit(Some(until)) => format!(
                "The key “{name}” is at its limit until {}.",
                Storage::format_time(until)
            ),
            Self::Limit(None) => format!("The key “{name}” is at its limit."),
            Self::Refused => format!("{LABEL} refused the key “{name}”."),
            Self::Unreachable => format!("{LABEL} could not be reached with the key “{name}”."),
            Self::Failing(status) => {
                format!("{LABEL} failed with the key “{name}” (error {status}).")
            }
            Self::Rejected(status) => {
                format!(
                    "{LABEL} did not accept the request with the key “{name}” (error {status})."
                )
            }
            Self::Unexpected => {
                format!("{LABEL} gave an answer Shadows cannot read, with the key “{name}”.")
            }
            Self::Unreadable => format!("The key “{name}” cannot be read here. Paste it again."),
            Self::NoTime => format!("There was no time left to try the key “{name}”."),
        }
    }
}

/// Why no key opened the call, one sentence on each line.
pub(super) fn told(troubles: &[(&StoredKey, Trouble)]) -> SpeechError {
    if let [(_, Trouble::Rejected(status)), rest @ ..] = troubles
        && !rest.is_empty()
        && rest.iter().all(|(_, t)| matches!(t, Trouble::Rejected(_)))
    {
        // The same answer whichever key asks: it is about the request.
        return SpeechError::Provider(format!(
            "{LABEL} did not accept the request itself (error {status}), with any key."
        ));
    }
    let lines: Vec<_> = (troubles.iter())
        .map(|(key, trouble)| trouble.told(&key.name))
        .collect();
    SpeechError::Provider(lines.join("\n"))
}

/// The provider's midnight, when it renews what a day allows.
pub(super) fn next_day(from: OffsetDateTime) -> OffsetDateTime {
    let midnight = || -> Result<i64, jiff::Error> {
        let there =
            jiff::Timestamp::from_second(from.unix_timestamp())?.in_tz("America/Los_Angeles")?;
        Ok(there.tomorrow()?.start_of_day()?.timestamp().as_second())
    };
    (midnight().ok())
        .and_then(|at| OffsetDateTime::from_unix_timestamp(at).ok())
        .unwrap_or(from + Duration::DAY)
}

/// When the limit in the provider's `error` ends, if it says. A day's limit ends at its
/// midnight, also when a short wait is named beside it.
pub(super) fn limit_ends(error: &Value, now: OffsetDateTime) -> Option<OffsetDateTime> {
    let details = error["details"].as_array().map_or(&[][..], Vec::as_slice);
    let quotas: Vec<_> = (details.iter())
        .filter_map(|detail| detail["violations"].as_array())
        .flatten()
        .filter_map(|violation| violation["quotaId"].as_str())
        .collect();
    let message = error["message"].as_str().unwrap_or("").to_lowercase();
    let names = |id: &str, words: &str| {
        quotas.iter().any(|quota| quota.contains(id)) || message.contains(words)
    };
    if names("PerDay", "per day") {
        return Some(next_day(now));
    }
    let wait = (details.iter())
        .find_map(|detail| wait(detail["retryDelay"].as_str()?))
        .or_else(|| wait(message.split_once("retry in ")?.1));
    match wait {
        Some(wait) => Some(now + wait.clamp(Duration::SECOND, Duration::DAY)),
        None if names("PerMinute", "per minute") => Some(now + Duration::MINUTE),
        None => None,
    }
}

/// A wait at the start of `text`, as Google writes it: `34s`, `1h2m3.5s`, `535.8ms`.
fn wait(text: &str) -> Option<Duration> {
    let mut rest = text;
    let mut seconds = 0.0;
    let mut found = false;
    loop {
        let digits = rest
            .find(|c: char| !c.is_ascii_digit() && c != '.')
            .unwrap_or(rest.len());
        let Ok(number) = rest[..digits].parse::<f64>() else {
            break;
        };
        rest = &rest[digits..];
        let (unit, worth) = [("ms", 0.001), ("s", 1.0), ("m", 60.0), ("h", 3600.0)]
            .into_iter()
            .find(|(unit, _)| rest.starts_with(unit))?;
        rest = &rest[unit.len()..];
        seconds += number * worth;
        found = true;
    }
    found.then(|| Duration::seconds_f64(seconds.min(1e6)))
}

/// Whether the provider's `error` is about the key, which it answers with status 400 too.
pub(super) fn blames_key(error: &Value) -> bool {
    let text = error.to_string();
    let lower = text.to_lowercase();
    text.contains("API_KEY_INVALID")
        || lower.contains("api key not valid")
        || lower.contains("api key expired")
}

pub(super) fn valid_name(name: &str) -> Result<String, SpeechError> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > NAME_CHARS || name.chars().any(char::is_control) {
        return Err(SpeechError::Invalid(format!(
            "A key's name is 1 to {NAME_CHARS} characters."
        )));
    }
    Ok(name.to_owned())
}

#[cfg(test)]
#[path = "../tests/shape/live_keys.rs"]
mod tests;
