CREATE TABLE assets(
 id TEXT PRIMARY KEY,
 owner_id TEXT NOT NULL REFERENCES search_documents(object_id) ON DELETE CASCADE,
 name TEXT NOT NULL,
 media_type TEXT NOT NULL,
 bytes BLOB NOT NULL CHECK(length(bytes) BETWEEN 1 AND 8388608)
);
CREATE INDEX assets_owner ON assets(owner_id);
CREATE TABLE generations(
 id TEXT PRIMARY KEY,
 message_id TEXT NOT NULL UNIQUE REFERENCES messages(id) ON DELETE CASCADE,
 user_message_id TEXT NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
 retry_of TEXT REFERENCES generations(id),
 base_url TEXT NOT NULL,
 model TEXT NOT NULL,
 request_json TEXT NOT NULL,
 status TEXT NOT NULL,
 input_tokens INTEGER NOT NULL DEFAULT 0,
 output_tokens INTEGER NOT NULL DEFAULT 0,
 started_ms INTEGER NOT NULL,
 updated_ms INTEGER NOT NULL
);
CREATE INDEX generations_user ON generations(user_message_id,started_ms);
CREATE INDEX generations_status ON generations(status);
