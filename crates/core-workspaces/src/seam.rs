//! One job: the points a test can hold an operation at, to look at the disk between two steps
//! or to leave it there, as a daemon that died would. Without `test-support` it does nothing.

/// A point between two steps that each change something.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// The row says the workspace is opening; there is no folder.
    OpenRecorded,
    /// The folder is made; the row still says opening.
    FolderMade,
    /// Everything was checked and the row says applying; Git has not run.
    MoveRecorded,
    /// The branch moved; the row still says applying.
    BranchMoved,
    /// The throwaway folder of a prepared result is made.
    PreparedFolderMade,
    /// The row says the person's branch is on its way into a work; its folder is as it was.
    BringInRecorded,
    /// The work's folder holds both versions; the row still says they are on their way.
    BroughtIn,
    /// The work's changes are out of its folder for a run, and nothing stands in their place.
    ChangesOut,
    /// They are back; the row still says that they are out.
    ChangesBack,
    /// The row says the workspace is being deleted; nothing else happened.
    DeleteRecorded,
    /// What it held is kept; its folder is still there.
    WorkKept,
    /// Its folder has another name and is about to be removed.
    FolderAside,
    /// Its folder is gone; its branch is still there.
    FolderGone,
}

#[cfg(feature = "test-support")]
mod held {
    use super::Step;
    use std::sync::{Arc, Mutex};
    use tokio::sync::Notify;

    /// An operation held at a step.
    #[derive(Clone)]
    pub struct Pause {
        arrived: Arc<Notify>,
        go: Arc<Notify>,
    }

    impl Pause {
        /// Waits until the operation is at the step.
        pub async fn arrived(&self) {
            self.arrived.notified().await;
        }

        /// Lets it go on. Never called, the operation stays there for good.
        pub fn go(&self) {
            self.go.notify_one();
        }
    }

    #[derive(Default)]
    pub(crate) struct Seam {
        armed: Mutex<Option<(Step, Pause)>>,
    }

    impl Seam {
        pub(crate) fn hold(&self, step: Step) -> Pause {
            let pause = Pause {
                arrived: Arc::new(Notify::new()),
                go: Arc::new(Notify::new()),
            };
            let mut armed = self.armed.lock().unwrap_or_else(|e| e.into_inner());
            *armed = Some((step, pause.clone()));
            pause
        }

        pub(crate) async fn reached(&self, step: Step) {
            let pause = {
                let mut armed = self.armed.lock().unwrap_or_else(|e| e.into_inner());
                match &*armed {
                    Some((at, _)) if *at == step => armed.take().map(|(_, pause)| pause),
                    _ => None,
                }
            };
            if let Some(pause) = pause {
                pause.arrived.notify_one();
                pause.go.notified().await;
            }
        }
    }
}

#[cfg(feature = "test-support")]
pub use held::Pause;
#[cfg(feature = "test-support")]
pub(crate) use held::Seam;

#[cfg(not(feature = "test-support"))]
#[derive(Default)]
pub(crate) struct Seam;

#[cfg(not(feature = "test-support"))]
impl Seam {
    pub(crate) async fn reached(&self, _: Step) {}
}
