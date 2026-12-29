pub mod atlas;
mod context;
mod migration;
mod providers;
pub use lingchuang_context::{ContextBundle, Source as ContextSource};
pub use world::{ProposalChange, ProposalReceipt};
mod writing;
use search::index_document;
pub use writing::{BookDetails, TextReference, WritingItem, WritingJob, WritingResult};
mod assets;
mod backup;
mod chat;
mod search;
mod world;
pub use assets::{Asset, MAX_ASSET_BYTES};
pub use chat::{Attempt, Branch, PreparedTurn};
pub use lingchuang_world::{Book, Entity, Relation, RelationType, Revision, WorldEvent};
#[cfg(test)]
mod tests;
#[cfg(test)]
mod third_batch_tests;
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde::{Deserialize, Serialize};
use std::{path::Path, time::Duration};
use uuid::Uuid;
const APPLICATION_ID: i64 = 0x4c434731;
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("提案格式、世界、来源版本或引用无效，请重新检查差异")]
    InvalidProposal,
    #[error("此对话已关联其他世界，请新建对话以隔离历史")]
    ContextScope,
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
    pub id: String,
    pub protocol: String,
    pub parameters_json: String,
    pub stream: bool,
}
impl Default for Provider {
    fn default() -> Self {
        Self {
            base_url: "https://api.openai.com/v1".into(),
            model: String::new(),
            id: "legacy".into(),
            protocol: "openai_chat".into(),
            parameters_json: "{}".into(),
            stream: true,
        }
    }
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
    pub fn projects(&self) -> Result<Vec<Named>> {
        self.scope_page("project", false, "")
    }
    pub fn worlds(&self) -> Result<Vec<Named>> {
        self.scope_page("world", false, "")
    }
    pub fn conversations(&self) -> Result<Vec<Named>> {
        self.scope_page("conversation", false, "")
    }
    pub fn create_project(&mut self, title: &str) -> Result<Named> {
        valid_title(title)?;
        let p = Named {
            id: id(),
            title: title.trim().into(),
        };
        let chapter = id();
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO projects(id,title) VALUES(?1,?2)",
            params![p.id, p.title],
        )?;
        tx.execute(
            "INSERT INTO chapters(id,project_id,title,position) VALUES(?1,?2,'第一章',1024)",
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
        tx.execute(
            "INSERT INTO book_details(book_id) VALUES(?1)",
            [format!("book:{}", p.id)],
        )?;
        writing::snapshot_doc(
            &tx,
            &Document {
                id: chapter,
                scope_id: p.id.clone(),
                kind: "chapter".into(),
                title: "第一章".into(),
                body: String::new(),
                revision: 0,
            },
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
            "INSERT INTO conversations(id,title) VALUES(?1,?2)",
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
                "SELECT id,project_id,'chapter',title,substr(body,1,160),revision FROM chapters WHERE project_id=?1 AND trashed=0 AND EXISTS(SELECT 1 FROM books b JOIN projects p ON p.id=b.project_id LEFT JOIN volumes v ON v.id=chapters.volume_id WHERE b.id=chapters.book_id AND b.trashed=0 AND p.trashed=0 AND (v.id IS NULL OR v.trashed=0)) AND rowid>coalesce((SELECT rowid FROM chapters WHERE id=?2 AND project_id=?1),0) ORDER BY rowid LIMIT 100"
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
        self.conn.query_row("SELECT c.id,c.project_id,'chapter',c.title,c.body,c.revision FROM chapters c JOIN books b ON b.id=c.book_id JOIN projects p ON p.id=c.project_id LEFT JOIN volumes v ON v.id=c.volume_id WHERE c.id=?1 AND c.trashed=0 AND b.trashed=0 AND p.trashed=0 AND (v.id IS NULL OR v.trashed=0) UNION ALL SELECT n.id,b.project_id,n.kind,n.title,n.body,n.revision FROM writing_notes n JOIN books b ON b.id=n.book_id JOIN projects p ON p.id=b.project_id WHERE n.id=?1 AND n.trashed=0 AND b.trashed=0 AND p.trashed=0 UNION ALL SELECT id,world_id,kind,title,body,revision FROM entries WHERE id=?1 AND trashed=0",[id],document_row).optional()?.ok_or(StoreError::NotFound)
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
                "SELECT id FROM books WHERE project_id=?1 AND trashed=0 ORDER BY position,id LIMIT 1",
                [scope],
                |r| r.get(0),
            )
            .optional()?
            .ok_or(StoreError::NotFound)?;
        self.create_book_chapter(&book, title)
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
        let note: bool = self.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM writing_notes WHERE id=?1)",
            [id],
            |r| r.get(0),
        )?;
        if old.kind != "chapter" && !note {
            let mut entity = self.entity(id)?;
            entity.title = title.into();
            entity.body = body.into();
            entity.revision = revision;
            self.save_entity(entity)?;
            return self.document(id);
        }
        let tx = self.conn.transaction()?;
        let next = writing::write_doc(&tx, &old, revision, title, body)?;
        writing::prune_bases(&tx, id, next.revision)?;
        tx.commit()?;
        Ok(next)
    }
    pub fn sqlite_version(&self) -> String {
        rusqlite::version().into()
    }
}
