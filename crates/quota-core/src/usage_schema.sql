CREATE TABLE usage_records (
    id TEXT PRIMARY KEY,
    service TEXT NOT NULL,
    session TEXT NOT NULL,
    project TEXT NOT NULL,
    model TEXT NOT NULL,
    date REAL NOT NULL,
    input INTEGER NOT NULL,
    output INTEGER NOT NULL,
    cached INTEGER NOT NULL,
    cache_write INTEGER NOT NULL,
    cache_write_long INTEGER NOT NULL,
    cache_write_reported INTEGER,
    input_reported INTEGER,
    output_reported INTEGER,
    cached_reported INTEGER,
    service_tier TEXT NOT NULL,
    is_us_only INTEGER NOT NULL,
    service_tier_reported INTEGER,
    estimated_duration REAL,
    estimated_first_token REAL,
    cost TEXT,
    cost_input TEXT,
    cost_output TEXT,
    cost_cached TEXT,
    cost_write TEXT,
    reasoning_effort TEXT
) STRICT;

CREATE INDEX usage_date ON usage_records(date);
CREATE INDEX usage_service_date ON usage_records(service, date);
CREATE INDEX usage_session ON usage_records(service, session, date);
CREATE INDEX usage_model ON usage_records(service, model, date);
CREATE INDEX usage_project ON usage_records(project);

CREATE TABLE usage_pricing (id INTEGER PRIMARY KEY CHECK (id = 1), catalog TEXT NOT NULL);
CREATE TABLE project_roots (project TEXT PRIMARY KEY, root TEXT NOT NULL);
CREATE TABLE scan_sources (
    service TEXT NOT NULL,
    path TEXT NOT NULL,
    state TEXT NOT NULL,
    PRIMARY KEY (service, path)
) WITHOUT ROWID;
CREATE TABLE codex_fork_replays (
    id TEXT NOT NULL,
    date REAL NOT NULL,
    PRIMARY KEY (id, date)
) WITHOUT ROWID;
CREATE TABLE antigravity_import_times (session TEXT PRIMARY KEY, modified TEXT NOT NULL);
CREATE TABLE legacy_records (id TEXT PRIMARY KEY, service TEXT, project TEXT, value TEXT NOT NULL);
CREATE TABLE legacy_metadata (key TEXT PRIMARY KEY, value TEXT NOT NULL);
