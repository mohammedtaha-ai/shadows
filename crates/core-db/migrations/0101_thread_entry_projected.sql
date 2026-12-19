-- The one projection of a thread entry, owned by Threads: a resolved design
-- target's status is written into its card, so a page, a single card and the
-- whole array read the same row.
CREATE VIEW thread_entry_projected AS
SELECT thread_entry.id, thread_entry.thread_id, thread_entry.ordinal, thread_entry.kind,
       thread_entry.author_kind, thread_entry.author_id, thread_entry.body,
       thread_entry.refs_json, thread_entry.created_at, thread_entry.operation_id,
       CASE WHEN r.status IS NOT NULL
            THEN json_set(thread_entry.card_json,'$.status',r.status)
            ELSE thread_entry.card_json END AS card_json,
       thread_entry.attachments_json
  FROM thread_entry
  LEFT JOIN design_target_resolution r ON r.entry_id = thread_entry.id;
