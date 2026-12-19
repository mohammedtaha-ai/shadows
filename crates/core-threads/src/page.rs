//! Bounded reads of retained history, including removed conversations.
use crate::{EntryPage, EntryWindow, ThreadEntry, ThreadEntryId, ThreadId, Threads, ThreadsError};

impl Threads {
    pub async fn entry_page(
        &self,
        thread: &ThreadId,
        window: EntryWindow,
    ) -> Result<EntryPage, ThreadsError> {
        let positions = [window.before, window.after, window.around];
        let limit = window.limit.unwrap_or(200);
        if !(1..=200).contains(&limit)
            || positions.iter().flatten().count() > 1
            || positions
                .into_iter()
                .flatten()
                .any(|n| !(0..=9_007_199_254_740_991).contains(&n))
        {
            return Err(ThreadsError::InvalidCommand(
                "Use one nonnegative cursor and a limit from 1 to 200.".into(),
            ));
        }
        Ok(self.store.page(thread, window, i64::from(limit)).await?)
    }
    pub async fn projected_entry(
        &self,
        thread: &ThreadId,
        id: &ThreadEntryId,
    ) -> Result<ThreadEntry, ThreadsError> {
        Ok(self.store.projected(thread, id).await?)
    }
}
