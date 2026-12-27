-- SQLite scans the whole child table for every deleted parent row when the
-- foreign key has no index. One job's stages could hold the writer for minutes,
-- and a retention sweep for hours.
CREATE INDEX IF NOT EXISTS job_events_stage_id_idx
    ON job_events(stage_id) WHERE stage_id IS NOT NULL;

CREATE INDEX IF NOT EXISTS jobs_root_job_id_idx
    ON jobs(root_job_id) WHERE root_job_id IS NOT NULL;

CREATE INDEX IF NOT EXISTS jobs_parent_job_id_idx
    ON jobs(parent_job_id) WHERE parent_job_id IS NOT NULL;
