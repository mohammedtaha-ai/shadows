-- Which checks of earlier tasks an attempt did not run again, and where each last passed: chosen
-- once, before its checks begin, and read by the done mark and a restart. NULL runs them all.
ALTER TABLE run_attempts ADD COLUMN check_choice_json TEXT NULL
    CHECK (check_choice_json IS NULL OR json_valid(check_choice_json));
