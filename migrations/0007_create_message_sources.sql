CREATE TABLE message_sources (
    id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    message_id UUID NOT NULL REFERENCES messages(id)      ON DELETE CASCADE,
    repo_id    UUID NOT NULL REFERENCES repositories(id)  ON DELETE RESTRICT,
    file_path  TEXT NOT NULL,
    start_line INT  NOT NULL,
    end_line   INT  NOT NULL,
    chunk_text TEXT NOT NULL,

    CONSTRAINT chk_line_order CHECK (end_line >= start_line)
);

CREATE INDEX idx_message_sources_message_id ON message_sources(message_id);
CREATE INDEX idx_message_sources_repo_id    ON message_sources(repo_id);
