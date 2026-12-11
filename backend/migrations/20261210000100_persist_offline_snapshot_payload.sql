ALTER TABLE offline_snapshot_issue
    ADD COLUMN payload JSONB;

UPDATE offline_snapshot_issue
SET payload = '{}'::jsonb
WHERE payload IS NULL;

ALTER TABLE offline_snapshot_issue
    ALTER COLUMN payload SET NOT NULL;
