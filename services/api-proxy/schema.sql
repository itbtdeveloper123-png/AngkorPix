-- AngkorPix Cloud AI Billing & API Key Schema (Cloudflare D1 / SQLite)
-- Apply with: npx wrangler d1 execute angkorpix-billing --remote --file=schema.sql

CREATE TABLE IF NOT EXISTS api_keys (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    api_key TEXT NOT NULL UNIQUE,
    email TEXT NOT NULL DEFAULT '',
    plan TEXT NOT NULL DEFAULT 'pro',
    credits_remaining INTEGER NOT NULL DEFAULT 0,
    credits_monthly INTEGER NOT NULL DEFAULT 200,
    expires_at TEXT NOT NULL,
    active INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX IF NOT EXISTS idx_api_keys_key ON api_keys(api_key);

CREATE TABLE IF NOT EXISTS usage_logs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    api_key_id INTEGER NOT NULL,
    action TEXT NOT NULL,
    credits_cost INTEGER NOT NULL DEFAULT 1,
    status TEXT NOT NULL DEFAULT 'ok',
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    FOREIGN KEY (api_key_id) REFERENCES api_keys(id)
);

CREATE INDEX IF NOT EXISTS idx_usage_logs_key ON usage_logs(api_key_id, created_at);
