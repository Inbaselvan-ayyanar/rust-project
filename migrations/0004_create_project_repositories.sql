CREATE TABLE project_repositories (
    project_id UUID        NOT NULL REFERENCES projects(id)     ON DELETE CASCADE,
    repo_id    UUID        NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
    added_at   TIMESTAMPTZ NOT NULL DEFAULT now(),

    PRIMARY KEY (project_id, repo_id)
);

CREATE INDEX idx_project_repositories_project_id ON project_repositories(project_id);
CREATE INDEX idx_project_repositories_repo_id    ON project_repositories(repo_id);
