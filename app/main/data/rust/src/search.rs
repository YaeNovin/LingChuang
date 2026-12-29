use super::*;
use lingchuang_text::{find, nfc};
use std::collections::HashSet;
impl Store {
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
        let sql=sql.replace(" LIMIT 100", " AND (d.kind<>'chapter' OR EXISTS(SELECT 1 FROM chapters c JOIN books b ON b.id=c.book_id JOIN projects p ON p.id=c.project_id LEFT JOIN volumes v ON v.id=c.volume_id WHERE c.id=d.object_id AND c.trashed=0 AND b.trashed=0 AND p.trashed=0 AND (v.id IS NULL OR v.trashed=0))) AND (d.kind NOT IN ('outline','note') OR EXISTS(SELECT 1 FROM writing_notes n JOIN books b ON b.id=n.book_id JOIN projects p ON p.id=b.project_id WHERE n.id=d.object_id AND n.trashed=0 AND b.trashed=0 AND p.trashed=0)) AND (d.kind<>'entity' OR EXISTS(SELECT 1 FROM entries e WHERE e.id=d.object_id AND e.trashed=0 AND e.canon_status='approved' AND e.author_secret=0)) LIMIT 100");
        let mut stmt = self.conn.prepare(&sql)?;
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
}
pub(super) fn index_document(
    tx: &Transaction<'_>,
    object_id: &str,
    kind: &str,
    scope: &str,
    title: &str,
    body: &str,
) -> Result<()> {
    index_document_with_extra(tx, object_id, kind, scope, title, body, "")
}
pub(super) fn index_document_with_extra(
    tx: &Transaction<'_>,
    object_id: &str,
    kind: &str,
    scope: &str,
    title: &str,
    body: &str,
    extra: &str,
) -> Result<()> {
    let title_norm = nfc(title);
    let body_norm = if extra.is_empty() {
        nfc(body)
    } else {
        nfc(&format!("{body}\n{extra}"))
    };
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
