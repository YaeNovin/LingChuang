mod migration;
use search::index_document;
mod assets;
mod backup;
mod chat;
mod search;
mod world;
pub use assets::{Asset, MAX_ASSET_BYTES};
pub use chat::{Attempt, PreparedTurn};
pub use lingchuang_world::{Book, Entity, Relation, RelationType, Revision, WorldEvent};
#[cfg(test)]
mod tests;
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde::{Deserialize, Serialize};
use std::{path::Path, time::Duration};
use uuid::Uuid;
const APPLICATION_ID: i64 = 0x4c434731;
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("文件读写失败，请检查权限与可用空间")]
    Io(#[from] std::io::Error),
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
    #[error("此条目仍被关系、事件或类型字段引用，请先移除引用")]
    Referenced,
    #[error("事件先后关系不能形成循环")]
    Cycle,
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
fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(i64::MAX as u128) as i64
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
        conn.execute_batch("PRAGMA foreign_keys=ON;")?;
        migration::migrate(&mut conn)?;
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL;")?;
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
        tx.execute(
            "INSERT INTO books(id,project_id,title) VALUES(?1,?2,?3)",
            params![format!("book:{}", p.id), p.id, p.title],
        )?;
        tx.execute(
            "UPDATE chapters SET book_id=?1 WHERE id=?2",
            params![format!("book:{}", p.id), chapter],
        )?;
        tx.commit()?;
        Ok(p)
    }
    pub fn create_world(&mut self, title: &str) -> Result<Named> {
        valid_title(title)?;
        let p = Named {
            id: id(),
            title: title.trim().into(),
        };
        let tx = self.conn.transaction()?;
        tx.execute("INSERT INTO worlds VALUES(?1,?2)", params![p.id, p.title])?;
        world::initialize_world(&tx, &p.id)?;
        tx.commit()?;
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
        self.document_page(kind, scope, "")
    }
    pub fn document_page(&self, kind: &str, scope: &str, after_id: &str) -> Result<Vec<Document>> {
        let sql = match kind {
            "chapter" => {
                "SELECT id,project_id,'chapter',title,substr(body,1,160),revision FROM chapters WHERE project_id=?1 AND rowid>coalesce((SELECT rowid FROM chapters WHERE id=?2 AND project_id=?1),0) ORDER BY rowid LIMIT 100"
            }
            "entity" => {
                "SELECT id,world_id,kind,title,substr(body,1,160),revision FROM entries WHERE world_id=?1 AND trashed=0 AND canon_status='approved' AND author_secret=0 AND rowid>coalesce((SELECT rowid FROM entries WHERE id=?2 AND world_id=?1),0) ORDER BY rowid LIMIT 100"
            }
            _ => return Err(StoreError::Invalid),
        };
        Ok(self
            .conn
            .prepare(sql)?
            .query_map([scope, after_id], document_row)?
            .collect::<rusqlite::Result<_>>()?)
    }
    pub fn document(&self, id: &str) -> Result<Document> {
        self.conn.query_row("SELECT id,project_id,'chapter',title,body,revision FROM chapters WHERE id=?1 UNION ALL SELECT id,world_id,kind,title,body,revision FROM entries WHERE id=?1 AND trashed=0",[id],document_row).optional()?.ok_or(StoreError::NotFound)
    }
    pub fn create_document(&mut self, scope: &str, kind: &str, title: &str) -> Result<Document> {
        valid_title(title)?;
        if kind != "chapter" {
            let entity = self.create_entity_with_status(scope, kind, title, "approved")?;
            return self.document(&entity.id);
        }
        let book: String = self
            .conn
            .query_row(
                "SELECT id FROM books WHERE project_id=?1 ORDER BY rowid LIMIT 1",
                [scope],
                |r| r.get(0),
            )
            .optional()?
            .ok_or(StoreError::NotFound)?;
        let item = id();
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO chapters(id,project_id,title,book_id) VALUES(?1,?2,?3,?4)",
            params![item, scope, title, book],
        )?;
        index_document(&tx, &item, "chapter", scope, title, "")?;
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
        if old.kind != "chapter" {
            let mut entity = self.entity(id)?;
            entity.title = title.into();
            entity.body = body.into();
            entity.revision = revision;
            self.save_entity(entity)?;
            return self.document(id);
        }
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
    pub fn sqlite_version(&self) -> String {
        rusqlite::version().into()
    }
}
