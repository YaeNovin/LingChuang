use super::*;
mod books;
mod jobs;
mod validation;
pub(super) use validation::validate_restored;
mod revisions;
mod structure;
pub(crate) use jobs::check_context;
pub(super) use jobs::prune_bases;
pub use jobs::{WritingJob, WritingResult};
mod references;
pub use references::TextReference;
pub(super) use references::update_refs as references_update;
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BookDetails {
    pub id: String,
    pub title: String,
    pub synopsis: String,
    pub description: String,
    pub revision: i64,
    pub has_cover: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WritingItem {
    pub id: String,
    pub book_id: String,
    pub kind: String,
    pub title: String,
    pub preview: String,
    pub volume_id: String,
    pub position: i64,
    pub revision: i64,
    pub trashed: bool,
}
fn active_book(conn: &Connection, book: &str) -> Result<String> {
    conn.query_row("SELECT b.project_id FROM books b JOIN projects p ON p.id=b.project_id WHERE b.id=?1 AND b.trashed=0 AND p.trashed=0",[book],|r|r.get(0)).optional()?.ok_or(StoreError::NotFound)
}
pub(super) fn snapshot_doc(tx: &Transaction<'_>, d: &Document) -> Result<()> {
    tx.execute(
        "INSERT OR IGNORE INTO document_revisions VALUES(?1,?2,?3,?4,?5)",
        params![d.id, d.revision, d.title, d.body, now_ms()],
    )?;
    tx.execute(
        "DELETE FROM document_revisions WHERE document_id=?1 AND revision<?2",
        params![d.id, d.revision - 31],
    )?;
    loop {
        let (count,bytes):(i64,i64)=tx.query_row("SELECT count(*),coalesce(sum(length(CAST(body AS BLOB))),0) FROM document_revisions WHERE document_id=?1",[&d.id],|r|Ok((r.get(0)?,r.get(1)?)))?;
        if count <= 2 || bytes <= 8 * 1024 * 1024 {
            break;
        }
        tx.execute("DELETE FROM document_revisions WHERE document_id=?1 AND revision=(SELECT min(revision) FROM document_revisions WHERE document_id=?1)",[&d.id])?;
    }
    Ok(())
}

pub(super) fn write_doc(
    tx: &Transaction<'_>,
    old: &Document,
    revision: i64,
    title: &str,
    body: &str,
) -> Result<Document> {
    valid_title(title)?;
    if body.len() > 2_000_000 || old.revision != revision {
        return Err(StoreError::Conflict);
    }
    let sql = if old.kind == "chapter" {
        "UPDATE chapters SET title=?1,body=?2,revision=revision+1 WHERE id=?3 AND revision=?4 AND trashed=0 AND EXISTS(SELECT 1 FROM books b JOIN projects p ON p.id=b.project_id WHERE b.id=chapters.book_id AND b.trashed=0 AND p.trashed=0)"
    } else {
        "UPDATE writing_notes SET title=?1,body=?2,revision=revision+1 WHERE id=?3 AND revision=?4 AND trashed=0 AND EXISTS(SELECT 1 FROM books b JOIN projects p ON p.id=b.project_id WHERE b.id=writing_notes.book_id AND b.trashed=0 AND p.trashed=0)"
    };
    if tx.execute(sql, params![title, body, old.id, revision])? != 1 {
        return Err(StoreError::Conflict);
    }
    let next = Document {
        id: old.id.clone(),
        scope_id: old.scope_id.clone(),
        kind: old.kind.clone(),
        title: title.into(),
        body: body.into(),
        revision: revision + 1,
    };
    index_document(tx, &old.id, &old.kind, &old.scope_id, title, body)?;
    snapshot_doc(tx, old)?;
    references_update(tx, old, body, revision + 1)?;
    snapshot_doc(tx, &next)?;
    Ok(next)
}
