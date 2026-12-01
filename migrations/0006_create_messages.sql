CREATE TABLE messages (
    id              UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    conversation_id UUID        NOT NULL REFERENCES conversations(id) ON DELETE CASCADE,
    role            TEXT        NOT NULL
                                CONSTRAINT chk_message_role
                                CHECK (role IN ('user', 'assistant', 'system')),
    content         TEXT        NOT NULL,
    token_count     INT         NOT NULL DEFAULT 0,
    turn_index      INT         NOT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),

    CONSTRAINT uq_conversation_turn UNIQUE (conversation_id, turn_index)
);

CREATE INDEX idx_messages_conversation_id  ON messages(conversation_id);
CREATE INDEX idx_messages_created_at       ON messages(created_at);
CREATE INDEX idx_messages_turn_index       ON messages(conversation_id, turn_index);
