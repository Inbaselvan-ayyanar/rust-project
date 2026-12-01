-- Insert a placeholder user for development (Phase 1-5 before auth is built).
-- All projects created before Phase 6 auth will belong to this user.
-- The nil UUID (all zeros) matches Uuid::nil() used in handlers.
-- ON CONFLICT DO NOTHING makes this safe to run multiple times.
INSERT INTO users (id, email, password_hash)
VALUES (
    '00000000-0000-0000-0000-000000000000',
    'dev@localhost',
    'placeholder-not-a-real-hash'
)
ON CONFLICT (id) DO NOTHING;
