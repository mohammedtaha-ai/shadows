-- The conversation entry that holds a Planner's decision card, so the person is
-- linked to the card. An external agent's decision, and an earlier one, have none.
ALTER TABLE design_decisions ADD COLUMN entry_id TEXT NULL REFERENCES thread_entry(id) ON DELETE RESTRICT;
