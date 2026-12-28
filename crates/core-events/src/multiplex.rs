//! Connection-owned subscriptions. Only the lease drives and releases readers.
use crate::{Events, StreamControlError as Error, StreamKey, StreamTarget};
use std::{
    collections::{HashMap, VecDeque},
    sync::{Arc, Mutex, Weak},
    task::Poll,
};
use tokio::sync::{mpsc, watch};

#[derive(Debug)]
pub enum StreamPayload {
    Event(Box<crate::Delivery>),
    Check(core_runs::RecheckOutput),
    Environment(project_environment::EnvironmentEvent),
    Failure,
}

pub struct StreamItem {
    epoch: u64,
    pub key: StreamKey,
    pub view: u64,
    pub generation: u64,
    pub payload: StreamPayload,
}

#[derive(Default)]
pub(super) struct Registry(Mutex<HashMap<String, Connection>>);
struct Connection {
    origin: Option<String>,
    revision: u64,
    desired: watch::Sender<Vec<Slot>>,
}

#[derive(Clone)]
pub(super) struct Slot {
    pub(super) target: StreamTarget,
    // Even if watch coalesces removal and re-addition, never reuse that queue.
    pub(super) epoch: u64,
}

pub struct StreamLease {
    id: String,
    registry: Weak<Registry>,
    events: Weak<Events>,
    pub(super) desired: watch::Receiver<Vec<Slot>>,
    queues: VecDeque<Queue>,
}

impl Events {
    pub fn open_stream(self: &Arc<Self>, origin: Option<String>) -> StreamLease {
        self.registry.open(Arc::downgrade(self), origin)
    }
    pub fn replace_stream(
        &self,
        origin: Option<&str>,
        connection_id: &str,
        revision: u64,
        desired: Vec<StreamTarget>,
    ) -> Result<u64, Error> {
        self.registry
            .replace(origin, connection_id, revision, desired)
    }
}

impl StreamKey {
    fn sort_key(&self) -> (u8, &str) {
        match self {
            Self::Thread(id) => (0, id.as_str()),
            Self::Project(id) => (1, id.as_str()),
            Self::Recheck(id) => (2, id),
            Self::Environment(id) => (3, id.as_str()),
        }
    }
}

impl Registry {
    pub(super) fn open(
        self: &Arc<Self>,
        events: Weak<Events>,
        origin: Option<String>,
    ) -> StreamLease {
        let id = uuid::Uuid::new_v4().to_string();
        let (tx, desired) = watch::channel(Vec::new());
        self.0.lock().unwrap().insert(
            id.clone(),
            Connection {
                origin,
                revision: 0,
                desired: tx,
            },
        );
        StreamLease {
            id,
            registry: Arc::downgrade(self),
            events,
            desired,
            queues: VecDeque::new(),
        }
    }
    pub(super) fn replace(
        &self,
        origin: Option<&str>,
        id: &str,
        revision: u64,
        mut desired: Vec<StreamTarget>,
    ) -> Result<u64, Error> {
        const MAX: u64 = 9_007_199_254_740_991;
        if !(1..=MAX).contains(&revision)
            || desired.len() > 256
            || desired.iter().any(|d| {
                !(1..=MAX).contains(&d.generation)
                    || d.view > MAX
                    || !(0..=MAX as i64).contains(&d.after)
                    || d.key.sort_key().1.trim().is_empty()
                    || matches!(d.key, StreamKey::Recheck(_) | StreamKey::Environment(_))
                        && d.after != 0
            })
        {
            return Err(Error::Invalid);
        }
        desired.sort_by(|a, b| (a.key.sort_key(), a.view).cmp(&(b.key.sort_key(), b.view)));
        if desired
            .windows(2)
            .any(|a| a[0].key == a[1].key && a[0].view == a[1].view)
        {
            return Err(Error::Invalid);
        }
        let mut map = self.0.lock().unwrap();
        let conn = map
            .get_mut(id)
            .filter(|c| c.origin.as_deref() == origin)
            .ok_or(Error::Unknown)?;
        if revision <= conn.revision {
            return if revision == conn.revision
                && conn.desired.borrow().iter().map(|s| &s.target).eq(&desired)
            {
                Ok(revision)
            } else {
                Err(Error::Conflict)
            };
        }
        let next = {
            let old = conn.desired.borrow();
            desired
                .into_iter()
                .map(|target| {
                    let previous = old.iter().find(|s| {
                        s.target.key == target.key
                            && s.target.view == target.view
                            && s.target.generation == target.generation
                    });
                    // Cursor changes apply only to a fresh reader. Keep exact input
                    // for idempotent retries.
                    Slot {
                        target,
                        epoch: previous.map_or(revision, |s| s.epoch),
                    }
                })
                .collect()
        };
        conn.revision = revision;
        conn.desired.send_replace(next);
        Ok(revision)
    }
}

pub(super) struct Queue {
    pub(super) target: StreamTarget,
    pub(super) epoch: u64,
    pub(super) rx: mpsc::Receiver<StreamPayload>,
    pub(super) job: tokio::task::JoinHandle<()>,
}
impl Drop for Queue {
    fn drop(&mut self) {
        self.job.abort();
    }
}
impl Drop for StreamLease {
    fn drop(&mut self) {
        if let Some(registry) = self.registry.upgrade() {
            registry.0.lock().unwrap().remove(&self.id);
        }
    }
}

impl StreamLease {
    pub fn id(&self) -> &str {
        &self.id
    }
    fn refresh(&mut self) -> Option<()> {
        let events = self.events.upgrade()?;
        let desired = self.desired.borrow_and_update();
        let retained = |q: &Queue, s: &Slot| {
            q.target.key == s.target.key && q.target.view == s.target.view && q.epoch == s.epoch
        };
        self.queues
            .retain(|q| desired.iter().any(|s| retained(q, s)));
        for slot in desired.iter() {
            if self.queues.iter().any(|q| retained(q, slot)) {
                continue;
            }
            let (tx, rx) = mpsc::channel(64);
            let target = slot.target.clone();
            let job = tokio::spawn(forward(events.clone(), target.clone(), tx));
            self.queues.push_back(Queue {
                target,
                epoch: slot.epoch,
                rx,
                job,
            });
        }
        Some(())
    }

    pub async fn next(&mut self) -> Option<StreamItem> {
        loop {
            tokio::select! {
                biased;
                changed = self.desired.changed() => {
                    changed.ok()?;
                    self.refresh()?;
                }
                item = Queue::receive(&mut self.queues) => {
                    // Replacement can race the wakeup, even in a biased select.
                    if self.desired.has_changed().ok()? {
                        self.refresh()?;
                        let live = self
                            .queues
                            .iter()
                            .any(|q| {
                                q.target.key == item.key
                                    && q.target.view == item.view
                                    && q.epoch == item.epoch
                            });
                        if !live {
                            continue;
                        }
                    }
                    return Some(item);
                }
            }
        }
    }
}

impl Queue {
    // Every receiver registers the same waker. Rotation gives one turn per ready
    // key, without a second notification buffer that can contain obsolete keys.
    pub(super) async fn receive(queues: &mut VecDeque<Queue>) -> StreamItem {
        std::future::poll_fn(|cx| {
            for _ in 0..queues.len() {
                let queue = queues.front_mut().unwrap();
                let polled = queue.rx.poll_recv(cx);
                let target = &queue.target;
                let item = match polled {
                    Poll::Ready(Some(payload)) => Some(StreamItem {
                        epoch: queue.epoch,
                        key: target.key.clone(),
                        view: target.view,
                        generation: target.generation,
                        payload,
                    }),
                    _ => None,
                };
                queues.rotate_left(1);
                if let Some(item) = item {
                    return Poll::Ready(item);
                }
            }
            Poll::Pending
        })
        .await
    }
}

async fn forward(events: Arc<Events>, target: StreamTarget, tx: mpsc::Sender<StreamPayload>) {
    let mut sub = match target.key {
        StreamKey::Thread(id) => events.subscribe(id, target.after),
        StreamKey::Project(id) => match events.subscribe_project(id, target.after).await {
            Ok(sub) => sub,
            Err(_) => {
                let _ = tx.send(StreamPayload::Failure).await;
                return;
            }
        },
        StreamKey::Recheck(id) => {
            let Ok(mut check) = events.runs.watch_recheck(&id).await else {
                let _ = tx.send(StreamPayload::Failure).await;
                return;
            };
            while let Some(output) = check.next().await {
                if tx.send(StreamPayload::Check(output)).await.is_err() {
                    break;
                }
            }
            return;
        }
        StreamKey::Environment(id) => {
            let Ok(mut watch) = events.environment.watch(&id).await else {
                let _ = tx.send(StreamPayload::Failure).await;
                return;
            };
            while let Some(event) = watch.next().await {
                if tx.send(StreamPayload::Environment(event)).await.is_err() {
                    break;
                }
            }
            return;
        }
    };
    while let Ok(item) = sub.next().await {
        if tx.send(StreamPayload::Event(Box::new(item))).await.is_err() {
            break;
        }
    }
}
