# GitHub Repository Assistant — Project Status

**Last updated:** 2026-11-27
**Stack:** Rust (Axum + Tokio) · PostgreSQL · Qdrant · Redis · Candle · Groq LLM

---

## What This Project Is

A multi-user, multi-project, RAG-based GitHub repository chat backend.
Users create projects, attach GitHub repos, repos get ingested
(fetch → chunk → embed → Qdrant), then users chat with their codebases
with answers that cite exact files and line numbers.

```
User → Project → Repository (ingested once, shared across projects)
              → Conversations (independent per project)
              → RAG chat with [Source N] citations → GitHub deep links
```

---

## Phase Status Overview

| Phase | Name | Status |
|-------|------|--------|
| 1 | Foundation (server, config, errors, connections) | ✅ DONE |
| 2 | Data Layer (migrations, domain types, db functions) | ✅ DONE |
| 3 | Project & Repository Management (CRUD, dedup) | ✅ DONE |
| 4 | Ingestion Pipeline (GitHub fetch, filter, chunk, embed, Qdrant) | ✅ DONE |
| 5 | Conversations & RAG Chat (full loop, citations) | ✅ DONE |
| — | API Documentation (utoipa Swagger UI at /docs) | ✅ DONE |
| — | Docker Setup (Dockerfile, docker-compose) | ✅ DONE |
| — | Auto-ingestion on repo add | ✅ DONE |
| — | Structured response (sections + content items) | ✅ DONE |
| 6 | Authentication (JWT, register/login, ownership checks) | ⬜ TODO |
| 7 | Caching & Performance (vector memory, rate limiting) | ⬜ TODO |
| 8 | Observability (metrics, request IDs, error hardening) | ⬜ TODO |
| 9 | Evaluation (retrieval + answer quality) | ⬜ TODO |
| 10 | Deployment Polish (production-ready compose, README) | ⬜ TODO |

---

## Completed Details

### Phase 1 — Foundation ✅

- `src/config.rs` — all env vars with defaults
- `src/errors.rs` — AppError → HTTP response with error codes
- `src/startup.rs` — init postgres/redis/qdrant/embedder with health checks
- `src/state.rs` — AppState (db, redis, qdrant, embedder, llm)
- `GET /health` — checks all services
- Graceful shutdown
- `.env` + `.env.example` + `.gitignore`

### Phase 2 — Data Layer ✅

- 8 migrations in `migrations/`:
  - users, projects, repositories, project_repositories,
  - conversations, messages (with token_count + turn_index),
  - message_sources, seed dev user (nil UUID placeholder)
- Domain types in `src/domain/` (User, Project, Repository, Conversation,
  Message, MessageSource, IngestionStatus, MessageRole)
- DB query functions in `src/db/` for all tables
- Migrations run automatically on server startup

### Phase 3 — Project & Repo Management ✅

- `POST/GET /projects`, `GET/DELETE /projects/:id`
- `POST /projects/:id/repositories` — URL parsing, normalisation,
  deduplication (one row per github_url), **auto-triggers ingestion**
- `GET /projects/:id/repositories`, `DELETE .../repositories/:repo_id`
- `GET /repositories/:id/status` — ingestion status polling

### Phase 4 — Ingestion Pipeline ✅

- `src/ingestion/github.rs` — GitHub API client (file tree, contents,
  rate limit; auth with GITHUB_TOKEN)
- `src/ingestion/filter.rs` — allowed extensions, blocked paths
  (node_modules, target, etc.), blocked lockfiles, size limit
- `src/ingestion/chunker.rs` — syntax-aware chunking for code,
  heading-based for markdown, fixed-size fallback with overlap.
  Every chunk records start_line + end_line
- `src/ingestion/embedder.rs` — **Candle BERT** (pure Rust, no ONNX).
  Model: sentence-transformers/paraphrase-MiniLM-L3-v2 (384 dims)
  downloaded via hf-hub, cached in .model_cache
- `src/ingestion/pipeline.rs` — full async pipeline coordinator
- `src/vector/store.rs` — Qdrant collection creation + idempotent upsert
  (point ID = hash(repo_id+file_path+chunk_index))
- `src/vector/search.rs` — semantic search filtered by project repo_ids
- `POST .../ingest` endpoint (manual trigger, still available)
- 11 unit tests for filter + chunker, all passing

### Phase 5 — Conversations & RAG Chat ✅

- `POST/GET /projects/:id/conversations`, `GET/DELETE .../:conv_id`
- `src/llm/prompt.rs` — system prompt (structured JSON output),
  sliding window history (3000 token budget), source block builder
- `src/llm/openai.rs` — OpenAI-compatible client (works with Groq).
  Model: openai/gpt-oss-120b via https://api.groq.com/openai/v1
- `src/services/chat.rs` — full RAG loop: embed query → Qdrant search
  → build prompt → LLM → persist messages + sources. Parses structured
  JSON response, falls back to plain text if JSON invalid
- **Structured response format** (latest addition):

```
ChatResponse:
  question, summary, conversation_id, message_id
  sections[] — each: title, type (text|code|code_suggestion),
               language, file_path, start_line, end_line, github_url,
               content[] — typed items:
                 paragraph {text}
                 heading   {level, text}
                 point     {level, text}
                 code_line {indent, text}
                 blank
  sources[]  — file_path, lines, repo, owner, name, language, github_url
```

### Extras ✅

- utoipa + Swagger UI at `/docs` — all endpoints documented
- Dockerfile (multi-stage, cargo-chef for layer caching, model
  pre-downloaded at build)
- docker-compose.yml — postgres, redis, qdrant, app + volumes
- Auto-ingestion when repo is added (no separate ingest call needed)
- `src/bin/test_github.rs` — standalone GitHub client test binary
- `src/bin/download_model.rs` — model pre-download binary for Docker

---

## How to Run

```powershell
# Services (Redis + Qdrant via Docker, Postgres local)
docker compose up redis qdrant -d

# App locally (fast dev loop)
cargo run

# OR everything in Docker (slow first build ~20min, then ~3min)
docker compose up --build

# Swagger UI
http://localhost:8080/docs

# GitHub client test
cargo run --bin test_github -- https://github.com/owner/repo

# Postgres access
& "C:\Program Files\PostgreSQL\19\bin\psql.exe" -U postgres -h localhost -d proj1
# password: 1234
```

### Current .env Values

```
DATABASE_URL=postgres://postgres:1234@localhost:5432/proj1
REDIS_URL=redis://127.0.0.1:6379
QDRANT_URL=http://127.0.0.1:6334
QDRANT_COLLECTION=repository_chunks
EMBEDDING_MODEL=sentence-transformers/paraphrase-MiniLM-L3-v2
EMBEDDING_BATCH_SIZE=128
INGESTION_CONCURRENCY=20
MODEL_CACHE_DIR=.model_cache
LLM_API_KEY=gsk_... (Groq)
LLM_MODEL=openai/gpt-oss-120b
LLM_BASE_URL=https://api.groq.com/openai/v1
GITHUB_TOKEN=github_pat_...
JWT_SECRET=change-me-in-production
```

---

## Known Issues / Gotchas

1. **user_id is placeholder** — all projects owned by nil-UUID dev user
   until Phase 6. No ownership enforcement exists yet.

2. **CPU embedding is slowish** — paraphrase-MiniLM-L3-v2 on CPU takes
   minutes for large repos. Options if too slow: OpenAI embeddings API
   (needs key, 1536 dims — would need Qdrant collection recreate) or
   GPU.

3. **Structured JSON from LLM can fail** — if GPT returns invalid JSON,
   the response falls back to a plain text section. Check server logs
   for "LLM did not return valid structured JSON" warnings.

4. **Groq model list changed** — llama-3.3-70b-versatile no longer
   available on the account; now using openai/gpt-oss-120b. If 404
   from LLM, check `GET https://api.groq.com/openai/v1/models` with
   the key.

5. **conversation history in messages table** — assistant messages are
   stored as raw JSON strings. History replay sends these as text —
   could confuse the LLM slightly. Improvement: store a plain-text
   rendering alongside, or strip JSON in history loading.

6. **Token estimate is crude** — content.len()/4. Fine for now.

---

## TODO — Phase 6: Authentication & Authorization

**Goal:** Real users, JWT auth, ownership enforcement.

```
1. POST /auth/register { email, password }
   → argon2 hash (crate already in Cargo.toml)
   → insert into users table
   → return user

2. POST /auth/login { email, password }
   → verify hash → issue JWT (jsonwebtoken crate already declared)
   → claims: { user_id, exp }  (JWT_SECRET, JWT_EXPIRY_SECONDS in .env)

3. src/api/middleware/auth.rs
   → Axum middleware: extract Bearer token → verify → insert user_id
     into request extensions
   → 401 if missing/invalid

4. Replace `let user_id = Uuid::nil();` in ALL handlers
   (projects.rs, and pass through to services)

5. Ownership checks in services:
   get_project / delete_project / add_repository / list_repositories
   / conversations / chat → verify project.user_id == current user_id
   → 403 Forbidden otherwise

6. Remove the dev placeholder user migration (or keep for tests)

7. Update Swagger docs with auth endpoints + security scheme
```

**Estimated effort:** 1-2 sessions.

---

## TODO — Phase 7: Caching & Performance

```
1. Vector memory for conversation history (Qdrant conversation_memory
   collection — designed in earlier discussion):
   - upsert message embeddings (token_count >= 10 only)
   - retrieval: recent 6 turns + top-6 by similarity, dedup,
     sort by turn_index, token budget

2. Redis caching:
   - project → repo_ids list (invalidate on repo add/remove)
   - embedding vectors for repeated queries (TTL)
   - ingestion status (short TTL)

3. Rate limiting — Redis sliding window per user per endpoint

4. LLM response streaming (SSE) — complete_stream() exists in
   openai.rs but unused; needs an SSE endpoint variant
```

---

## TODO — Phase 8: Observability

```
1. Request ID propagation (tower-http request-id layer partially set up)
2. Prometheus metrics endpoint (axum-prometheus or hand-rolled)
3. Structured JSON logging option
4. Ingestion progress (files processed / total) in status endpoint
5. Retry with backoff: GitHub API, LLM API, Qdrant
```

---

## TODO — Phase 9: Evaluation

```
1. Retrieval eval: golden set of (question, expected_file) pairs
   → precision@5, recall@5
2. Answer eval: faithfulness (grounded in sources?), relevance
3. Standalone eval binary: src/bin/eval.rs
4. Store results in a table for trend tracking
```

---

## TODO — Phase 10: Deployment Polish

```
1. Production docker-compose (secrets, resource limits, restart policy)
2. README with full setup instructions
3. CI (GitHub Actions: build + test)
4. Health checks wired into compose (mostly done)
5. Optional: TLS termination, reverse proxy example
```

---

## Improvements Backlog (not in phases)

- Store plain-text version of assistant messages for cleaner history
- Incremental ingestion (skip unchanged files via chunk hash)
- Hybrid search (vector + keyword BM25) for better retrieval
- Streaming SSE chat endpoint
- OpenAI embeddings API option (faster ingestion, needs dimension
  migration for Qdrant collection)
- File-type-specific extension filter per repo language
- Conversation titles auto-generated from first message
- Delete repository row when no project references it (garbage collect)

---


## Quick Reference — API Endpoints

```
GET    /health
GET    /docs                            ← Swagger UI

POST   /projects                        create project
GET    /projects                        list projects
GET    /projects/:id                    get project
DELETE /projects/:id                    delete project

POST   /projects/:id/repositories       add repo (auto-ingests)
GET    /projects/:id/repositories       list project repos
DELETE /projects/:id/repositories/:rid  remove association
POST   /projects/:id/repositories/:rid/ingest  manual re-ingest
GET    /repositories/:rid/status        ingestion status

POST   /projects/:id/conversations      create conversation
GET    /projects/:id/conversations      list conversations
GET    /projects/:id/conversations/:cid get with messages
DELETE /projects/:id/conversations/:cid delete conversation

POST   /projects/:id/conversations/:cid/message   RAG chat (structured response)
```

---

## Quick Reference — Project IDs (current test data)

```
Project: Cinematic Response Engine
  project_id: 3eb51f82-f0c6-41de-98f9-57d7a9128105
  repo:       (recreated after reset — check via GET /projects/:id/repositories)
```
