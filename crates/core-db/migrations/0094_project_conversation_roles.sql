ALTER TABLE planning_thread ADD COLUMN agent_role TEXT CHECK (agent_role IN ('planner','ui_ux'));
ALTER TABLE planning_thread ADD COLUMN design_targets TEXT NOT NULL DEFAULT '[]' CHECK(json_valid(design_targets));
ALTER TABLE planning_thread ADD COLUMN scope_revision INTEGER CHECK(scope_revision > 0);
UPDATE planning_thread SET agent_role = CASE WHEN design_offer_id IS NULL THEN 'planner' ELSE 'ui_ux' END,
    scope_revision = CASE WHEN design_offer_id IS NOT NULL THEN 1 END
 WHERE kind='planning' AND profile IS NULL AND harness_kind != 'aylul';
CREATE TRIGGER project_thread_role AFTER INSERT ON planning_thread
 WHEN NEW.kind='planning' AND NEW.profile IS NULL AND NEW.harness_kind != 'aylul' AND NEW.agent_role IS NULL
 BEGIN UPDATE planning_thread SET agent_role='planner' WHERE id=NEW.id; END;
