-- When the agent that proposed a card withdrew it. The row's status is then
-- Superseded (superseded for a decision); this column tells a withdrawal from a
-- replacement, so the person reads "Withdrawn".
ALTER TABLE design_vision_proposal ADD COLUMN withdrawn_at TEXT NULL;
ALTER TABLE design_map_proposal ADD COLUMN withdrawn_at TEXT NULL;
ALTER TABLE design_roadmap_proposal ADD COLUMN withdrawn_at TEXT NULL;
ALTER TABLE design_decisions ADD COLUMN withdrawn_at TEXT NULL;
