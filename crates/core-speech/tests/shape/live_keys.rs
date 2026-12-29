//! What a refusal says about a limit's end, and which keys are tried.
use super::*;
use time::macros::datetime;

const NOW: OffsetDateTime = datetime!(2026-07-01 20:00 UTC);
const MIDNIGHT: OffsetDateTime = datetime!(2026-07-02 07:00 UTC);

#[test]
fn a_limit_ends_when_the_answer_says_and_a_day_ends_at_googles_midnight() {
    let day = serde_json::json!({ "details": [
        { "violations": [{ "quotaId": "GenerateRequestsPerDayPerProjectPerModel-FreeTier" }] },
        { "retryDelay": "34s" },
    ]});
    assert_eq!(limit_ends(&day, NOW), Some(MIDNIGHT));
    let minute = serde_json::json!({ "details": [{ "retryDelay": "34.5s" }] });
    let after = |wait| Some(NOW + wait);
    assert_eq!(limit_ends(&minute, NOW), after(Duration::seconds_f64(34.5)));
    let said = |message: &str| limit_ends(&serde_json::json!({ "message": message }), NOW);
    assert_eq!(
        said("Quota exceeded. Please retry in 1h2m3s."),
        after(Duration::seconds(3723))
    );
    assert_eq!(said("Please retry in 535.8ms."), after(Duration::SECOND));
    assert_eq!(
        said("Too many requests per minute."),
        after(Duration::MINUTE)
    );
    assert_eq!(
        said("Resource has been exhausted (e.g. check quota)."),
        None
    );
    assert_eq!(limit_ends(&Value::Null, NOW), None);
    // Winter time is an hour later.
    assert_eq!(
        next_day(datetime!(2026-12-29 07:59 UTC)),
        datetime!(2026-12-29 08:00 UTC)
    );
}

fn key(id: &str, state: LiveKeyState, until: Option<OffsetDateTime>) -> StoredKey {
    StoredKey {
        id: id.into(),
        name: id.into(),
        secret_scope: id.into(),
        state,
        limited_until: until,
        state_at: NOW,
        revision: 0,
    }
}

#[test]
fn keys_are_tried_in_order_and_those_that_cannot_open_a_call_are_passed_over() {
    use LiveKeyState::{Limited, Refused, Untried, Works};
    let keys = [
        key("unsaid", Limited, None),
        key("minute", Limited, Some(NOW + Duration::MINUTE)),
        key("refused", Refused, None),
        key("works", Works, None),
        key("new", Untried, None),
    ];
    let order = |cut: Option<&LiveCut>, now| -> Vec<String> {
        let (tried, passed) = to_try(&keys, cut, now);
        assert_eq!(tried.len() + passed.len(), keys.len());
        tried.iter().map(|key| key.id.clone()).collect()
    };
    // A limit whose end nobody said is asked again last, when a person calls.
    assert_eq!(order(None, NOW), ["works", "new", "unsaid"]);
    let later = NOW + Duration::MINUTE;
    assert_eq!(order(None, later), ["minute", "works", "new", "unsaid"]);
    assert_eq!(order(None, MIDNIGHT), ["unsaid", "minute", "works", "new"]);
    // One interruption tries no key twice, and never one that may be at its limit.
    let cut = LiveCut {
        key: "works".into(),
        tried: vec!["minute".into()],
        error: Value::Null,
    };
    assert_eq!(order(Some(&cut), later), ["new"]);
}
