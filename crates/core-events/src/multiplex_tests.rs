use super::multiplex::{Queue, Registry, receive};
use super::{StreamControlError as Error, StreamKey, StreamTarget};
use std::sync::{Arc, Weak};
use tokio::sync::mpsc;

fn target(id: &str, generation: u64) -> StreamTarget {
    StreamTarget {
        key: StreamKey::Recheck(id.into()),
        view: 0,
        generation,
        after: 0,
    }
}

#[tokio::test]
async fn replacement_is_atomic_and_idempotent() {
    let r = Arc::new(Registry::default());
    let lease = r.open(Weak::new(), Some("origin".into()));
    let put = |rev, set| r.replace(Some("origin"), lease.id(), rev, set);
    let a = target("a", 1);
    let b = target("b", 1);
    assert_eq!(put(1, vec![a.clone(), b.clone()]), Ok(1));
    assert_eq!(put(1, vec![b.clone(), a.clone()]), Ok(1));
    assert_eq!(put(1, vec![]), Err(Error::Conflict));
    assert_eq!(put(2, vec![a.clone(), a.clone()]), Err(Error::Invalid));
    assert_eq!(
        put(2, (0..257).map(|i| target(&i.to_string(), 1)).collect()),
        Err(Error::Invalid)
    );
    assert_eq!(
        put(
            2,
            vec![StreamTarget {
                view: 1 << 53,
                ..a.clone()
            }]
        ),
        Err(Error::Invalid)
    );
    assert_eq!(put(1, vec![a, b]), Ok(1));
    assert_eq!(put(2, vec![]), Ok(2));
    assert_eq!(put(1, vec![]), Err(Error::Conflict));
    assert_eq!(r.replace(None, lease.id(), 3, vec![]), Err(Error::Unknown));
}

#[tokio::test]
async fn disconnect_releases_watchers() {
    let r = Arc::new(Registry::default());
    let id = r.open(Weak::new(), None).id().to_owned();
    assert_eq!(r.replace(None, &id, 1, vec![]), Err(Error::Unknown));
}

#[tokio::test]
async fn drops_old_generation_before_delivery() {
    let r = Arc::new(Registry::default());
    let lease = r.open(Weak::new(), None);
    let id = lease.id();
    r.replace(None, id, 1, vec![target("a", 1)]).unwrap();
    r.replace(None, id, 2, vec![]).unwrap();
    r.replace(None, id, 3, vec![target("a", 1)]).unwrap();
    assert_eq!(lease.desired.borrow()[0].epoch, 3);
}

#[tokio::test]
async fn overflow_does_not_starve_another_key() {
    let mut queues = std::collections::VecDeque::new();
    let mut senders = vec![];
    for id in ["hot", "cold"] {
        let (tx, rx) = mpsc::channel(64);
        for _ in 0..64 {
            tx.try_send(super::StreamPayload::Failure).unwrap();
        }
        assert!(tx.try_send(super::StreamPayload::Failure).is_err());
        senders.push(tx);
        queues.push_back(Queue {
            target: target(id, 1),
            epoch: 1,
            rx,
            job: tokio::spawn(std::future::pending()),
        });
    }
    for id in ["hot", "cold", "hot", "cold"] {
        assert_eq!(
            receive(&mut queues).await.key,
            StreamKey::Recheck(id.into())
        );
    }
}

#[tokio::test]
async fn removing_one_view_leaves_the_other_reader() {
    let r = Arc::new(Registry::default());
    let lease = r.open(Weak::new(), None);
    let id = lease.id();
    let view = |view, after| StreamTarget {
        view,
        after,
        ..target("a", 1)
    };
    let all: Vec<_> = (0..256).map(|v| view(v, 0)).collect();
    assert_eq!(r.replace(None, id, 1, all), Ok(1));
    assert_eq!(r.replace(None, id, 2, vec![view(1, 0), view(2, 0)]), Ok(2));
    assert_eq!(r.replace(None, id, 3, vec![view(2, 0)]), Ok(3));
    let desired = lease.desired.borrow();
    assert_eq!(desired.len(), 1);
    assert_eq!(desired[0].target.view, 2);
    // The epoch of the first set: view 2's reader was never restarted.
    assert_eq!(desired[0].epoch, 1);
}
