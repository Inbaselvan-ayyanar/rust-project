CREATE TABLE repositories (
    id               UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    github_url       TEXT        NOT NULL UNIQUE,
    owner            TEXT        NOT NULL,
    name             TEXT        NOT NULL,
    default_branch   TEXT        NOT NULL DEFAULT 'main',
    ingestion_status TEXT        NOT NULL DEFAULT 'pending'
                                 CONSTRAINT chk_ingestion_status
                                 CHECK (ingestion_status IN (
                                     'pending',
                                     'running',
                                     'completed',
                                     'failed'
                                 )),
    ingested_at      TIMESTAMPTZ,
    created_at       TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_repositories_github_url       ON repositories(github_url);
CREATE INDEX idx_repositories_ingestion_status ON repositories(ingestion_status);
