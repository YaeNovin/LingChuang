use super::*;
fn table(kind: &str) -> Result<&'static str> {
    match kind {
        "project" => Ok("projects"),
        "book" => Ok("books"),
        "chapter" => Ok("chapters"),
        "volume" => Ok("volumes"),
        "outline" | "note" => Ok("writing_notes"),
        _ => Err(StoreError::Invalid),
    }
}
fn item_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<WritingItem> {
    Ok(WritingItem {
        id: r.get(0)?,
        book_id: r.get(1)?,
        kind: r.get(2)?,
        title: r.get(3)?,
        preview: r.get(4)?,
        volume_id: r.get(5)?,
        position: r.get(6)?,
        revision: r.get(7)?,
        trashed: r.get(8)?,
    })
}
impl Store {
    pub fn scope_page(&self, kind: &str, trash: bool, after: &str) -> Result<Vec<Named>> {
        let (table, filter) = match kind {
            "project" => ("projects", format!("trashed={}", i32::from(trash))),
            "world" if !trash => ("worlds", "1".into()),
            "conversation" if !trash => ("conversations", "kind='chat'".into()),
            _ => return Err(StoreError::Invalid),
        };
        Ok(self.conn.prepare(&format!("SELECT id,title FROM {table} WHERE {filter} AND (?1='' OR rowid<(SELECT rowid FROM {table} WHERE id=?1)) ORDER BY rowid DESC LIMIT 100"))?.query_map([after],|r|Ok(Named{id:r.get(0)?,title:r.get(1)?}))?.collect::<rusqlite::Result<_>>()?)
    }
    pub fn rename_project(&mut self, project: &str, title: &str) -> Result<()> {
        valid_title(title)?;
        if self.conn.execute(
            "UPDATE projects SET title=?1 WHERE id=?2 AND trashed=0",
            params![title, project],
        )? != 1
        {
            return Err(StoreError::NotFound);
        }
        Ok(())
    }

    pub fn writing_page(
        &self,
        book: &str,
        kind: &str,
        trash: bool,
        after: &str,
    ) -> Result<Vec<WritingItem>> {
        active_book(&self.conn, book)?;
        let sql = match kind {
            "chapter" => {
                "SELECT c.id,c.book_id,'chapter',c.title,substr(c.body,1,160),coalesce(c.volume_id,''),c.position,c.revision,c.trashed FROM chapters c LEFT JOIN volumes v ON v.id=c.volume_id WHERE c.book_id=?1 AND c.trashed=?2 AND (v.id IS NULL OR v.trashed=0 OR ?2) AND (?3='' OR (c.position,c.id)>(SELECT position,id FROM chapters WHERE id=?3 AND book_id=?1)) ORDER BY c.position,c.id LIMIT 100"
            }
            "volume" => {
                "SELECT id,book_id,'volume',title,'','',position,revision,trashed FROM volumes WHERE book_id=?1 AND trashed=?2 AND (?3='' OR (position,id)>(SELECT position,id FROM volumes WHERE id=?3 AND book_id=?1)) ORDER BY position,id LIMIT 100"
            }
            "outline" | "note" => {
                "SELECT id,book_id,kind,title,substr(body,1,160),'',position,revision,trashed FROM writing_notes WHERE book_id=?1 AND trashed=?2 AND kind=?4 AND (?3='' OR (position,id)>(SELECT position,id FROM writing_notes WHERE id=?3 AND book_id=?1)) ORDER BY position,id LIMIT 100"
            }
            _ => return Err(StoreError::Invalid),
        };
        let mut stmt = self.conn.prepare(sql)?;
        if matches!(kind, "outline" | "note") {
            Ok(stmt
                .query_map(params![book, trash, after, kind], item_row)?
                .collect::<rusqlite::Result<_>>()?)
        } else {
            Ok(stmt
                .query_map(params![book, trash, after], item_row)?
                .collect::<rusqlite::Result<_>>()?)
        }
    }
    pub fn create_writing_item(
        &mut self,
        book: &str,
        kind: &str,
        title: &str,
        volume: &str,
    ) -> Result<WritingItem> {
        valid_title(title)?;
        let project = active_book(&self.conn, book)?;
        let t = table(kind)?;
        if !matches!(kind, "chapter" | "volume" | "outline" | "note") {
            return Err(StoreError::Invalid);
        }
        if !volume.is_empty() {
            let valid: bool = self.conn.query_row(
                "SELECT EXISTS(SELECT 1 FROM volumes WHERE id=?1 AND book_id=?2 AND trashed=0)",
                params![volume, book],
                |r| r.get(0),
            )?;
            if kind != "chapter" || !valid {
                return Err(StoreError::Invalid);
            }
        }
        let object = id();
        let tx = self.conn.transaction()?;
        let position: i64 = tx.query_row(
            &format!("SELECT coalesce(max(position),0)+1024 FROM {t} WHERE book_id=?1"),
            [book],
            |r| r.get(0),
        )?;
        match kind {
            "chapter" => {
                tx.execute("INSERT INTO chapters(id,project_id,title,book_id,volume_id,position) VALUES(?1,?2,?3,?4,?5,?6)",params![object,project,title,book,if volume.is_empty(){None}else{Some(volume)},position])?;
            }
            "volume" => {
                tx.execute(
                    "INSERT INTO volumes(id,book_id,title,position) VALUES(?1,?2,?3,?4)",
                    params![object, book, title, position],
                )?;
            }
            _ => {
                tx.execute("INSERT INTO writing_notes(id,book_id,kind,title,position) VALUES(?1,?2,?3,?4,?5)",params![object,book,kind,title,position])?;
            }
        }
        if kind != "volume" {
            index_document(&tx, &object, kind, &project, title, "")?;
            snapshot_doc(
                &tx,
                &Document {
                    id: object.clone(),
                    scope_id: project,
                    kind: kind.into(),
                    title: title.into(),
                    body: String::new(),
                    revision: 0,
                },
            )?;
        }
        tx.commit()?;
        Ok(WritingItem {
            id: object,
            book_id: book.into(),
            kind: kind.into(),
            title: title.into(),
            preview: String::new(),
            volume_id: volume.into(),
            position,
            revision: 0,
            trashed: false,
        })
    }
    pub fn trash_writing(&mut self, kind: &str, object: &str, trash: bool) -> Result<()> {
        let t = table(kind)?;
        let tx = self.conn.transaction()?;
        if tx.execute(
            &format!(
                "UPDATE {t} SET trashed=?1{} WHERE id=?2",
                if matches!(kind, "chapter" | "volume" | "outline" | "note") {
                    ",revision=revision+1"
                } else {
                    ""
                }
            ),
            params![trash, object],
        )? != 1
        {
            return Err(StoreError::NotFound);
        }
        tx.commit()?;
        Ok(())
    }
    pub fn writing_trash(&self, project: &str) -> Result<Vec<WritingItem>> {
        self.book_trash_page(project, "")
    }
    pub fn book_trash_page(&self, project: &str, after: &str) -> Result<Vec<WritingItem>> {
        Ok(self.conn.prepare("SELECT b.id,b.id,'book',b.title,'','',b.position,0,b.trashed FROM books b WHERE b.project_id=?1 AND b.trashed=1 AND (?2='' OR (b.position,b.id)>(SELECT position,id FROM books WHERE id=?2 AND project_id=?1)) ORDER BY b.position,b.id LIMIT 100")?.query_map(params![project,after],item_row)?.collect::<rusqlite::Result<_>>()?)
    }
    pub fn move_writing(&mut self, kind: &str, object: &str, up: bool) -> Result<()> {
        let t = table(kind)?;
        if kind == "project" {
            return Err(StoreError::Invalid);
        }
        let scope = if kind == "book" {
            "project_id"
        } else {
            "book_id"
        };
        let tx = self.conn.transaction()?;
        let (group, position): (String, i64) = tx
            .query_row(
                &format!("SELECT {scope},position FROM {t} WHERE id=?1 AND trashed=0"),
                [object],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
            .ok_or(StoreError::NotFound)?;
        let cmp = if up { "<" } else { ">" };
        let order = if up { "DESC" } else { "ASC" };
        let filter = if t == "writing_notes" {
            format!(" AND kind='{kind}'")
        } else {
            String::new()
        };
        let neighbor:Option<(String,i64)>=tx.query_row(&format!("SELECT id,position FROM {t} WHERE {scope}=?1 AND trashed=0 AND (position,id){cmp}(?2,?3){filter} ORDER BY position {order},id {order} LIMIT 1"),params![group,position,object],|r|Ok((r.get(0)?,r.get(1)?))).optional()?;
        if let Some((other, pos)) = neighbor {
            tx.execute(
                &format!("UPDATE {t} SET position=?1 WHERE id=?2"),
                params![pos, object],
            )?;
            tx.execute(
                &format!("UPDATE {t} SET position=?1 WHERE id=?2"),
                params![position, other],
            )?;
        }
        tx.commit()?;
        Ok(())
    }
    pub fn rename_volume(&mut self, volume: &str, revision: i64, title: &str) -> Result<()> {
        valid_title(title)?;
        if self.conn.execute("UPDATE volumes SET title=?1,revision=revision+1 WHERE id=?2 AND revision=?3 AND trashed=0",params![title,volume,revision])?!=1{return Err(StoreError::Conflict)}
        Ok(())
    }
    pub fn assign_volume(
        &mut self,
        chapter: &str,
        revision: i64,
        volume: &str,
    ) -> Result<Document> {
        let d = self.document(chapter)?;
        if d.kind != "chapter" || d.revision != revision {
            return Err(StoreError::Conflict);
        }
        let book: String =
            self.conn
                .query_row("SELECT book_id FROM chapters WHERE id=?1", [chapter], |r| {
                    r.get(0)
                })?;
        if !volume.is_empty() {
            let valid: bool = self.conn.query_row(
                "SELECT EXISTS(SELECT 1 FROM volumes WHERE id=?1 AND book_id=?2 AND trashed=0)",
                params![volume, book],
                |r| r.get(0),
            )?;
            if !valid {
                return Err(StoreError::Invalid);
            }
        }
        let tx = self.conn.transaction()?;
        let next = write_doc(&tx, &d, revision, &d.title, &d.body)?;
        tx.execute(
            "UPDATE chapters SET volume_id=?1 WHERE id=?2",
            params![
                if volume.is_empty() {
                    None
                } else {
                    Some(volume)
                },
                chapter
            ],
        )?;
        tx.commit()?;
        Ok(next)
    }
}
