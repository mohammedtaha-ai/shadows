-- Nothing reads draft_intent: an external draft_start replays under its own
-- command_id, recorded in command_record.
DROP TABLE draft_intent;
