ALTER TABLE provider ADD COLUMN profile_id TEXT NOT NULL DEFAULT 'legacy';
ALTER TABLE provider ADD COLUMN protocol TEXT NOT NULL DEFAULT 'openai_chat';
ALTER TABLE provider ADD COLUMN parameters_json TEXT NOT NULL DEFAULT '{}';
ALTER TABLE provider ADD COLUMN stream INTEGER NOT NULL DEFAULT 1 CHECK(stream IN (0,1));
CREATE TABLE provider_profiles(id TEXT PRIMARY KEY,base_url TEXT NOT NULL,model TEXT NOT NULL DEFAULT '',protocol TEXT NOT NULL,parameters_json TEXT NOT NULL DEFAULT '{}',stream INTEGER NOT NULL DEFAULT 1 CHECK(stream IN (0,1)));
INSERT INTO provider_profiles(id,base_url,protocol) VALUES
('openai','https://api.openai.com/v1','openai_responses'),
('claude','https://api.anthropic.com/v1','anthropic'),
('gemini','https://generativelanguage.googleapis.com/v1beta','google'),
('deepseek','https://api.deepseek.com/v1','openai_chat'),
('qwen','https://dashscope.aliyuncs.com/compatible-mode/v1','openai_chat');
INSERT INTO provider_profiles SELECT 'legacy',base_url,model,protocol,parameters_json,stream FROM provider;
INSERT OR IGNORE INTO provider(id,base_url,model,profile_id,protocol) SELECT 1,base_url,model,id,protocol FROM provider_profiles WHERE id='openai';

ALTER TABLE projects ADD COLUMN trashed INTEGER NOT NULL DEFAULT 0 CHECK(trashed IN (0,1));
ALTER TABLE books ADD COLUMN trashed INTEGER NOT NULL DEFAULT 0 CHECK(trashed IN (0,1));
ALTER TABLE books ADD COLUMN position INTEGER NOT NULL DEFAULT 0;
UPDATE books SET position=rowid*1024;
CREATE TABLE book_details(book_id TEXT PRIMARY KEY REFERENCES books(id) ON DELETE CASCADE,synopsis TEXT NOT NULL DEFAULT '',description TEXT NOT NULL DEFAULT '',revision INTEGER NOT NULL DEFAULT 0);
INSERT INTO book_details(book_id) SELECT id FROM books;
CREATE TABLE book_covers(book_id TEXT PRIMARY KEY REFERENCES books(id) ON DELETE CASCADE,bytes BLOB NOT NULL CHECK(length(bytes) BETWEEN 1 AND 524288));
CREATE TABLE volumes(id TEXT PRIMARY KEY,book_id TEXT NOT NULL REFERENCES books(id) ON DELETE CASCADE,title TEXT NOT NULL,position INTEGER NOT NULL,revision INTEGER NOT NULL DEFAULT 0,trashed INTEGER NOT NULL DEFAULT 0 CHECK(trashed IN (0,1)));
CREATE INDEX volumes_book ON volumes(book_id,trashed,position,id);
ALTER TABLE chapters ADD COLUMN volume_id TEXT REFERENCES volumes(id);
ALTER TABLE chapters ADD COLUMN position INTEGER NOT NULL DEFAULT 0;
ALTER TABLE chapters ADD COLUMN trashed INTEGER NOT NULL DEFAULT 0 CHECK(trashed IN (0,1));
UPDATE chapters SET position=rowid*1024;
UPDATE books SET position=rowid*1024;
CREATE INDEX chapters_order ON chapters(book_id,trashed,position,id);
CREATE TABLE writing_notes(id TEXT PRIMARY KEY,book_id TEXT NOT NULL REFERENCES books(id) ON DELETE CASCADE,kind TEXT NOT NULL CHECK(kind IN ('outline','note')),title TEXT NOT NULL,body TEXT NOT NULL DEFAULT '',revision INTEGER NOT NULL DEFAULT 0,position INTEGER NOT NULL,trashed INTEGER NOT NULL DEFAULT 0 CHECK(trashed IN (0,1)));
CREATE INDEX notes_book ON writing_notes(book_id,kind,trashed,position,id);
CREATE TABLE document_revisions(document_id TEXT NOT NULL,revision INTEGER NOT NULL,title TEXT NOT NULL,body TEXT NOT NULL,created_ms INTEGER NOT NULL,PRIMARY KEY(document_id,revision));
INSERT INTO document_revisions SELECT id,revision,title,body,0 FROM chapters;
CREATE TABLE text_entity_refs(id TEXT PRIMARY KEY,document_id TEXT NOT NULL REFERENCES chapters(id) ON DELETE CASCADE,entity_id TEXT NOT NULL REFERENCES entries(id),start_utf16 INTEGER NOT NULL,end_utf16 INTEGER NOT NULL,revision INTEGER NOT NULL);
CREATE INDEX text_refs_document ON text_entity_refs(document_id,revision);

CREATE TABLE context_bundles(id TEXT PRIMARY KEY,world_id TEXT NOT NULL REFERENCES worlds(id),json TEXT NOT NULL,created_ms INTEGER NOT NULL);
ALTER TABLE conversations ADD COLUMN leaf_id TEXT REFERENCES messages(id);
ALTER TABLE conversations ADD COLUMN context_id TEXT REFERENCES context_bundles(id);
ALTER TABLE conversations ADD COLUMN kind TEXT NOT NULL DEFAULT 'chat';
ALTER TABLE conversations ADD COLUMN world_scope TEXT REFERENCES worlds(id);
ALTER TABLE messages ADD COLUMN parent_id TEXT REFERENCES messages(id);
UPDATE messages SET parent_id=(SELECT p.id FROM messages p WHERE p.conversation_id=messages.conversation_id AND p.seq<messages.seq AND (messages.role='user' OR p.role='user') ORDER BY p.seq DESC LIMIT 1);
UPDATE conversations SET leaf_id=(SELECT id FROM messages WHERE conversation_id=conversations.id ORDER BY seq DESC LIMIT 1);
CREATE INDEX messages_parent ON messages(conversation_id,parent_id,seq);
ALTER TABLE generations ADD COLUMN profile_id TEXT NOT NULL DEFAULT 'legacy';
ALTER TABLE generations ADD COLUMN protocol TEXT NOT NULL DEFAULT 'openai_chat';
ALTER TABLE generations ADD COLUMN parameters_json TEXT NOT NULL DEFAULT '{}';
ALTER TABLE generations ADD COLUMN context_id TEXT REFERENCES context_bundles(id);
ALTER TABLE generations ADD COLUMN stream INTEGER NOT NULL DEFAULT 1 CHECK(stream IN (0,1));
CREATE TABLE writing_jobs(id TEXT PRIMARY KEY,document_id TEXT NOT NULL REFERENCES chapters(id),base_revision INTEGER NOT NULL,base_body TEXT NOT NULL,start_utf16 INTEGER NOT NULL,end_utf16 INTEGER NOT NULL,mode TEXT NOT NULL,conversation_id TEXT NOT NULL REFERENCES conversations(id),generation_id TEXT REFERENCES generations(id),context_id TEXT REFERENCES context_bundles(id),applied_revision INTEGER,applied_body TEXT);
CREATE INDEX writing_jobs_document ON writing_jobs(document_id);
CREATE TABLE proposal_batches(id TEXT PRIMARY KEY,world_id TEXT NOT NULL REFERENCES worlds(id),generation_id TEXT NOT NULL REFERENCES generations(id),context_id TEXT NOT NULL REFERENCES context_bundles(id),changes_json TEXT NOT NULL,applied_ms INTEGER NOT NULL,reverted INTEGER NOT NULL DEFAULT 0 CHECK(reverted IN (0,1)));

ALTER TABLE writing_jobs ADD COLUMN prompt TEXT NOT NULL DEFAULT '';
ALTER TABLE writing_jobs ADD COLUMN state TEXT NOT NULL DEFAULT 'prepared';
CREATE TABLE proposal_changes(batch_id TEXT NOT NULL REFERENCES proposal_batches(id) ON DELETE CASCADE,object_id TEXT NOT NULL,kind TEXT NOT NULL,before_json TEXT,after_json TEXT NOT NULL,PRIMARY KEY(batch_id,object_id,kind));
CREATE INDEX proposal_changes_object ON proposal_changes(object_id,batch_id);

CREATE UNIQUE INDEX proposal_batches_generation ON proposal_batches(generation_id);

CREATE TABLE writing_bases(document_id TEXT NOT NULL REFERENCES chapters(id) ON DELETE CASCADE,revision INTEGER NOT NULL,body TEXT NOT NULL,PRIMARY KEY(document_id,revision));
ALTER TABLE writing_jobs ADD COLUMN original_selection TEXT NOT NULL DEFAULT '';

CREATE INDEX books_order ON books(project_id,trashed,position,id);
CREATE INDEX writing_jobs_base ON writing_jobs(document_id,state,applied_revision,base_revision);
CREATE INDEX context_bundles_world ON context_bundles(world_id,created_ms,id);
CREATE INDEX chapters_volume ON chapters(volume_id,trashed,position,id);
