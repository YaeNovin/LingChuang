use super::*;
impl Store {
    /// Scoped literal search: aliases are first-class candidates, not copied
    /// into raw body offsets. Visibility is applied before the result limit.
    pub fn world_search(
        &self,
        world: &str,
        query: &str,
        mode: &str,
        author: bool,
        after: &str,
    ) -> Result<Vec<Entity>> {
        if query.is_empty() {
            return self.entity_page(world, author, false, after);
        }
        if query.chars().count() > 256 || !matches!(mode, "exact" | "name" | "full") {
            return Err(StoreError::Invalid);
        }
        let needle = nfc(query);
        let (candidate, parameter) = if mode == "exact" {
            (
                "SELECT entity_id FROM entity_names WHERE world_id=?1 AND name_norm=?2".to_string(),
                needle.clone(),
            )
        } else if needle.contains('\0') {
            (
                "SELECT object_id AS entity_id FROM search_documents WHERE kind='entity' AND scope_id=?1 AND (instr(title_norm,?2)>0 OR instr(body_norm,?2)>0)".to_string(),
                needle.clone(),
            )
        } else if needle.chars().count() < 3 {
            (
                "SELECT d.object_id AS entity_id FROM short_grams g JOIN search_documents d ON d.id=g.doc_rowid WHERE g.gram=?3 AND d.kind='entity' AND d.scope_id=?1".to_string(),
                needle.clone(),
            )
        } else {
            (
                "SELECT d.object_id AS entity_id FROM search_fts JOIN search_documents d ON d.id=search_fts.rowid WHERE search_fts MATCH ?3 AND d.kind='entity' AND d.scope_id=?1".to_string(),
                format!("\"{}\"", needle.replace('"', "\"\"")),
            )
        };
        // Numbered parameters retain the same slots across all query routes.
        let name_filter = if mode == "name" {
            "AND EXISTS(SELECT 1 FROM entity_names n WHERE n.entity_id=entries.id AND instr(n.name_norm,?2)>0)"
        } else {
            ""
        };
        let sql = format!(
            "WITH candidates AS ({candidate}) SELECT {} FROM entries WHERE id IN (SELECT entity_id FROM candidates) AND world_id=?1 AND trashed=0 AND (?4 OR (canon_status='approved' AND author_secret=0)) {name_filter} AND rowid>coalesce((SELECT rowid FROM entries WHERE id=?5 AND world_id=?1),0) ORDER BY rowid LIMIT 50",
            preview_columns()
        );
        Ok(self
            .conn
            .prepare(&sql)?
            .query_map(params![world, needle, parameter, author, after], entity_row)?
            .collect::<rusqlite::Result<_>>()?)
    }
    pub fn rebuild_search(&mut self) -> Result<i64> {
        let tx = self.conn.transaction()?;
        // Preserve search_documents row identities: assets reference object_id.
        tx.execute("INSERT INTO search_fts(search_fts) VALUES('rebuild')", [])?;
        tx.execute("DELETE FROM short_grams", [])?;
        tx.execute("DELETE FROM entity_names", [])?;
        let mut count = 0;
        for table in ["chapters", "entries", "writing_notes"] {
            let mut after = 0i64;
            loop {
                let ids: Vec<(i64, String)> = tx
                    .prepare(&format!(
                        "SELECT rowid,id FROM {table} WHERE rowid>?1 ORDER BY rowid LIMIT 100"
                    ))?
                    .query_map([after], |r| Ok((r.get(0)?, r.get(1)?)))?
                    .collect::<rusqlite::Result<_>>()?;
                if ids.is_empty() {
                    break;
                }
                for (rowid, id) in ids {
                    if table == "entries" {
                        let e = read_entity(&tx, &id)?;
                        index_entity(&tx, &e)?;
                    } else if table == "writing_notes" {
                        let (scope,kind,title,body):(String,String,String,String)=tx.query_row("SELECT b.project_id,n.kind,n.title,n.body FROM writing_notes n JOIN books b ON b.id=n.book_id WHERE n.id=?1",[&id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?)))?;
                        index_document(&tx, &id, &kind, &scope, &title, &body)?;
                    } else {
                        let (scope, title, body): (String, String, String) = tx.query_row(
                            "SELECT project_id,title,body FROM chapters WHERE id=?1",
                            [&id],
                            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                        )?;
                        index_document(&tx, &id, "chapter", &scope, &title, &body)?;
                    }
                    after = rowid;
                    count += 1;
                }
            }
        }
        tx.execute(
            "INSERT INTO search_fts(search_fts) VALUES('integrity-check')",
            [],
        )?;
        tx.commit()?;
        Ok(count)
    }
}
