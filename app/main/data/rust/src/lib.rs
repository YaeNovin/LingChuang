#[cfg(test)]
mod tests;
use lingchuang_text::{find, nfc};
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, path::Path, time::Duration};
use uuid::Uuid;
const APPLICATION_ID: i64 = 0x4c434731;
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("数据库错误：{0}")]
    Sql(#[from] rusqlite::Error),
    #[error("内容已被修改，请重新载入")]
    Conflict,
    #[error("未找到记录")]
    NotFound,
    #[error("数据库版本或来源不匹配，未修改现有数据")]
    WrongDatabase,
    #[error("名称或内容无效")]
    Invalid,
}
pub type Result<T> = std::result::Result<T, StoreError>;
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Named {
    pub id: String,
    pub title: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Document {
    pub id: String,
    pub scope_id: String,
    pub kind: String,
    pub title: String,
    pub body: String,
    pub revision: i64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Message {
    pub id: String,
    pub conversation_id: String,
    pub role: String,
    pub body: String,
    pub status: String,
    pub error: String,
    pub generation_id: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Provider {
    pub base_url: String,
    pub model: String,
}
#[derive(Clone, Debug)]
pub struct SearchResult {
    pub object_id: String,
    pub kind: String,
    pub scope_id: String,
    pub title: String,
    pub snippet: String,
    pub route: String,
    pub start_utf16: usize,
    pub end_utf16: usize,
}
pub struct Store {
    conn: Connection,
}
fn id() -> String {
    Uuid::new_v4().to_string()
}
fn valid_title(s: &str) -> Result<()> {
    if s.trim().is_empty() || s.len() > 1024 {
        Err(StoreError::Invalid)
    } else {
        Ok(())
    }
}
fn document_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Document> {
    Ok(Document {
        id: r.get(0)?,
        scope_id: r.get(1)?,
        kind: r.get(2)?,
        title: r.get(3)?,
        body: r.get(4)?,
        revision: r.get(5)?,
    })
}
impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        let mut conn = Connection::open(path)?;
        conn.busy_timeout(Duration::from_secs(5))?;
        conn.execute_batch(
            "PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL;",
        )?;
        let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        let app_id: i64 = conn.query_row("PRAGMA application_id", [], |r| r.get(0))?;
        if version == 0 && app_id == 0 {
            let count: i64 = conn.query_row(
                "SELECT count(*) FROM sqlite_master WHERE name NOT LIKE 'sqlite_%'",
                [],
                |r| r.get(0),
            )?;
            if count != 0 {
                return Err(StoreError::WrongDatabase);
            }
            let tx = conn.transaction()?;
            tx.execute_batch(include_str!("schema.sql"))?;
            tx.pragma_update(None, "application_id", APPLICATION_ID)?;
            tx.pragma_update(None, "user_version", 1)?;
            tx.commit()?;
        } else if version != 1 || app_id != APPLICATION_ID {
            return Err(StoreError::WrongDatabase);
        }
        conn.execute("UPDATE messages SET status='interrupted',error='上次生成被中断，可手动重试' WHERE status IN ('queued','streaming')",[])?;
        Ok(Self { conn })
    }
    fn named_list(&self, sql: &str) -> Result<Vec<Named>> {
        Ok(self
            .conn
            .prepare(sql)?
            .query_map([], |r| {
                Ok(Named {
                    id: r.get(0)?,
                    title: r.get(1)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?)
    }
    pub fn projects(&self) -> Result<Vec<Named>> {
        self.named_list("SELECT id,title FROM projects ORDER BY rowid DESC")
    }
    pub fn worlds(&self) -> Result<Vec<Named>> {
        self.named_list("SELECT id,title FROM worlds ORDER BY rowid DESC")
    }
    pub fn conversations(&self) -> Result<Vec<Named>> {
        self.named_list("SELECT id,title FROM conversations ORDER BY rowid DESC")
    }
    pub fn create_project(&mut self, title: &str) -> Result<Named> {
        valid_title(title)?;
        let p = Named {
            id: id(),
            title: title.trim().into(),
        };
        let chapter = id();
        let tx = self.conn.transaction()?;
        tx.execute("INSERT INTO projects VALUES(?1,?2)", params![p.id, p.title])?;
        tx.execute(
            "INSERT INTO chapters(id,project_id,title) VALUES(?1,?2,'第一章')",
            params![chapter, p.id],
        )?;
        index_document(&tx, &chapter, "chapter", &p.id, "第一章", "")?;
        tx.commit()?;
        Ok(p)
    }
    pub fn create_world(&mut self, title: &str) -> Result<Named> {
        valid_title(title)?;
        let p = Named {
            id: id(),
            title: title.trim().into(),
        };
        self.conn
            .execute("INSERT INTO worlds VALUES(?1,?2)", params![p.id, p.title])?;
        Ok(p)
    }
    pub fn create_conversation(&mut self) -> Result<Named> {
        let p = Named {
            id: id(),
            title: "新对话".into(),
        };
        self.conn.execute(
            "INSERT INTO conversations VALUES(?1,?2)",
            params![p.id, p.title],
        )?;
        Ok(p)
    }
    pub fn documents(&self, kind: &str, scope: &str) -> Result<Vec<Document>> {
        let sql = match kind {
            "chapter" => {
                "SELECT id,project_id,'chapter',title,body,revision FROM chapters WHERE project_id=?1 ORDER BY rowid"
            }
            "entity" => {
                "SELECT id,world_id,kind,title,body,revision FROM entries WHERE world_id=?1 ORDER BY rowid"
            }
            _ => return Err(StoreError::Invalid),
        };
        Ok(self
            .conn
            .prepare(sql)?
            .query_map([scope], document_row)?
            .collect::<rusqlite::Result<_>>()?)
    }
    pub fn document(&self, id: &str) -> Result<Document> {
        self.conn.query_row("SELECT id,project_id,'chapter',title,body,revision FROM chapters WHERE id=?1 UNION ALL SELECT id,world_id,kind,title,body,revision FROM entries WHERE id=?1",[id],document_row).optional()?.ok_or(StoreError::NotFound)
    }
    pub fn create_document(&mut self, scope: &str, kind: &str, title: &str) -> Result<Document> {
        valid_title(title)?;
        let item = id();
        let tx = self.conn.transaction()?;
        if kind == "chapter" {
            tx.execute(
                "INSERT INTO chapters(id,project_id,title) VALUES(?1,?2,?3)",
                params![item, scope, title],
            )?;
        } else {
            valid_title(kind)?;
            tx.execute(
                "INSERT INTO entries(id,world_id,kind,title) VALUES(?1,?2,?3,?4)",
                params![item, scope, kind, title],
            )?;
        }
        index_document(
            &tx,
            &item,
            if kind == "chapter" {
                "chapter"
            } else {
                "entity"
            },
            scope,
            title,
            "",
        )?;
        tx.commit()?;
        self.document(&item)
    }
    pub fn save_document(
        &mut self,
        id: &str,
        revision: i64,
        title: &str,
        body: &str,
    ) -> Result<Document> {
        valid_title(title)?;
        if body.len() > 2_000_000 {
            return Err(StoreError::Invalid);
        }
        let old = self.document(id)?;
        let tx = self.conn.transaction()?;
        let sql = if old.kind == "chapter" {
            "UPDATE chapters SET title=?1,body=?2,revision=revision+1 WHERE id=?3 AND revision=?4"
        } else {
            "UPDATE entries SET title=?1,body=?2,revision=revision+1 WHERE id=?3 AND revision=?4"
        };
        if tx.execute(sql, params![title, body, id, revision])? != 1 {
            return Err(StoreError::Conflict);
        }
        index_document(
            &tx,
            id,
            if old.kind == "chapter" {
                "chapter"
            } else {
                "entity"
            },
            &old.scope_id,
            title,
            body,
        )?;
        tx.commit()?;
        self.document(id)
    }
    pub fn search(&self, query: &str, kind: &str, scope: &str) -> Result<Vec<SearchResult>> {
        if query.is_empty() {
            return Ok(Vec::new());
        }
        if query.chars().count() > 256 {
            return Err(StoreError::Invalid);
        }
        let needle = nfc(query);
        let (sql, parameter, route) = if needle.contains('\0') {
            (
                "SELECT d.object_id,d.kind,d.scope_id,d.title,d.body FROM search_documents d WHERE (instr(d.title_norm,?1)>0 OR instr(d.body_norm,?1)>0) AND (?2='' OR d.kind=?2) AND (?3='' OR d.scope_id=?3) LIMIT 100",
                needle.clone(),
                "literal-scan",
            )
        } else if needle.chars().count() < 3 {
            (
                "SELECT d.object_id,d.kind,d.scope_id,d.title,d.body FROM short_grams g JOIN search_documents d ON d.id=g.doc_rowid WHERE g.gram=?1 AND (?2='' OR d.kind=?2) AND (?3='' OR d.scope_id=?3) LIMIT 100",
                needle.clone(),
                "short-gram-index",
            )
        } else {
            (
                "SELECT d.object_id,d.kind,d.scope_id,d.title,d.body FROM search_fts JOIN search_documents d ON d.id=search_fts.rowid WHERE search_fts MATCH ?1 AND (?2='' OR d.kind=?2) AND (?3='' OR d.scope_id=?3) LIMIT 100",
                format!("\"{}\"", needle.replace('"', "\"\"")),
                "fts5-trigram",
            )
        };
        let mut stmt = self.conn.prepare(sql)?;
        let rows = stmt.query_map(params![parameter, kind, scope], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
            ))
        })?;
        let mut results = Vec::new();
        for row in rows {
            let (object_id, kind, scope_id, title, body) = row?;
            if let Some(hit) = find(&body, query, 1).into_iter().next() {
                let start = body[..hit.start_utf8]
                    .char_indices()
                    .rev()
                    .take(20)
                    .last()
                    .map(|x| x.0)
                    .unwrap_or(hit.start_utf8);
                let end = body[hit.end_utf8..]
                    .char_indices()
                    .nth(40)
                    .map(|x| x.0 + hit.end_utf8)
                    .unwrap_or(body.len());
                results.push(SearchResult {
                    object_id,
                    kind,
                    scope_id,
                    title,
                    snippet: body[start..end].into(),
                    route: route.into(),
                    start_utf16: hit.start_utf16,
                    end_utf16: hit.end_utf16,
                });
            } else if !find(&title, query, 1).is_empty() {
                results.push(SearchResult {
                    object_id,
                    kind,
                    scope_id,
                    snippet: title.clone(),
                    title,
                    route: route.into(),
                    start_utf16: 0,
                    end_utf16: 0,
                });
            }
        }
        Ok(results)
    }
    pub fn messages(&self, conversation: &str) -> Result<Vec<Message>> {
        Ok(self.conn.prepare("SELECT id,conversation_id,role,body,status,error,generation_id FROM messages WHERE conversation_id=?1 ORDER BY seq")?.query_map([conversation],|r|Ok(Message{id:r.get(0)?,conversation_id:r.get(1)?,role:r.get(2)?,body:r.get(3)?,status:r.get(4)?,error:r.get(5)?,generation_id:r.get(6)?}))?.collect::<rusqlite::Result<_>>()?)
    }
    pub fn begin_turn(
        &mut self,
        conversation: &str,
        prompt: &str,
        generation: &str,
    ) -> Result<String> {
        if prompt.trim().is_empty() || prompt.len() > 64000 {
            return Err(StoreError::Invalid);
        }
        let pending:i64=self.conn.query_row("SELECT count(*) FROM messages WHERE conversation_id=?1 AND status IN ('queued','streaming')",[conversation],|r|r.get(0))?;
        if pending > 0 {
            return Err(StoreError::Conflict);
        }
        let reply = id();
        let tx = self.conn.transaction()?;
        tx.execute("INSERT INTO messages(id,conversation_id,role,body,status) VALUES(?1,?2,'user',?3,'complete')",params![id(),conversation,prompt])?;
        tx.execute("INSERT INTO messages(id,conversation_id,role,body,status,generation_id) VALUES(?1,?2,'assistant','','queued',?3)",params![reply,conversation,generation])?;
        let title: String = prompt.chars().take(24).collect();
        tx.execute(
            "UPDATE conversations SET title=?1 WHERE id=?2 AND title='新对话'",
            params![title, conversation],
        )?;
        tx.commit()?;
        Ok(reply)
    }
    pub fn save_reply(&mut self, id: &str, body: &str, status: &str, error: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE messages SET body=?1,status=?2,error=?3 WHERE id=?4",
            params![body, status, error, id],
        )?;
        Ok(())
    }
    pub fn provider(&self) -> Result<Provider> {
        Ok(self
            .conn
            .query_row("SELECT base_url,model FROM provider WHERE id=1", [], |r| {
                Ok(Provider {
                    base_url: r.get(0)?,
                    model: r.get(1)?,
                })
            })
            .optional()?
            .unwrap_or(Provider {
                base_url: "https://api.openai.com/v1".into(),
                model: String::new(),
            }))
    }
    pub fn save_provider(&mut self, base_url: &str, model: &str) -> Result<()> {
        self.conn.execute("INSERT INTO provider VALUES(1,?1,?2) ON CONFLICT(id) DO UPDATE SET base_url=excluded.base_url,model=excluded.model",params![base_url,model])?;
        Ok(())
    }
    pub fn backup(&self, path: &Path) -> Result<()> {
        let mut to = Connection::open(path)?;
        rusqlite::backup::Backup::new(&self.conn, &mut to)?.run_to_completion(
            64,
            Duration::from_millis(5),
            None,
        )?;
        Ok(())
    }
    pub fn restore(&mut self, path: &Path) -> Result<()> {
        let from = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let version: i64 = from.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        let app_id: i64 = from.query_row("PRAGMA application_id", [], |r| r.get(0))?;
        let integrity: String = from.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
        let fk = from
            .prepare("PRAGMA foreign_key_check")?
            .query([])?
            .next()?
            .is_some();
        if version != 1 || app_id != APPLICATION_ID || integrity != "ok" || fk {
            return Err(StoreError::WrongDatabase);
        }
        // Validate before replacing the live database: a matching version number
        // alone does not guarantee the required tables, indexes, and triggers exist.
        let expected = Connection::open_in_memory()?;
        expected.execute_batch(include_str!("schema.sql"))?;
        if schema_signature(&from)? != schema_signature(&expected)? {
            return Err(StoreError::WrongDatabase);
        }
        rusqlite::backup::Backup::new(&from, &mut self.conn)?.run_to_completion(
            64,
            Duration::from_millis(5),
            None,
        )?;
        self.conn.execute(
            "UPDATE messages SET status='interrupted' WHERE status IN ('queued','streaming')",
            [],
        )?;
        Ok(())
    }
    pub fn sqlite_version(&self) -> String {
        rusqlite::version().into()
    }
}
fn schema_signature(conn: &Connection) -> Result<Vec<(String, String, String)>> {
    Ok(conn.prepare("SELECT name,type,sql FROM sqlite_master WHERE name NOT LIKE 'sqlite_%' AND name NOT GLOB 'search_fts_*' ORDER BY name")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?)
}
fn index_document(
    tx: &Transaction<'_>,
    object_id: &str,
    kind: &str,
    scope: &str,
    title: &str,
    body: &str,
) -> Result<()> {
    let title_norm = nfc(title);
    let body_norm = nfc(body);
    let rowid:i64=tx.query_row("INSERT INTO search_documents(object_id,kind,scope_id,title,body,title_norm,body_norm) VALUES(?1,?2,?3,?4,?5,?6,?7) ON CONFLICT(object_id) DO UPDATE SET title=excluded.title,body=excluded.body,title_norm=excluded.title_norm,body_norm=excluded.body_norm RETURNING id",params![object_id,kind,scope,title,body,title_norm,body_norm],|r|r.get(0))?;
    tx.execute("DELETE FROM short_grams WHERE doc_rowid=?1", [rowid])?;
    let chars: Vec<char> = format!("{title_norm}\n{body_norm}").chars().collect();
    let mut grams = HashSet::new();
    for n in 1..=2 {
        for window in chars.windows(n) {
            grams.insert(window.iter().collect::<String>());
        }
    }
    let mut stmt = tx.prepare_cached("INSERT INTO short_grams VALUES(?1,?2)")?;
    for gram in grams {
        stmt.execute(params![gram, rowid])?;
    }
    Ok(())
}
