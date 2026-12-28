use super::*;
fn row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Book> {
    Ok(Book {
        id: r.get(0)?,
        project_id: r.get(1)?,
        title: r.get(2)?,
        world_id: r.get(3)?,
        continuity_id: r.get(4)?,
    })
}
impl Store {
    pub fn books(&self, project: &str) -> Result<Vec<Book>> {
        Ok(self.conn.prepare("SELECT id,project_id,title,coalesce(world_id,''),coalesce(continuity_id,'') FROM books WHERE project_id=?1 ORDER BY rowid LIMIT 100")?.query_map([project],row)?.collect::<rusqlite::Result<_>>()?)
    }
    pub fn create_book(&mut self, project: &str, title: &str) -> Result<Book> {
        valid_title(title)?;
        let book = id();
        self.conn.execute(
            "INSERT INTO books(id,project_id,title) VALUES(?1,?2,?3)",
            params![book, project, title],
        )?;
        Ok(Book {
            id: book,
            project_id: project.into(),
            title: title.into(),
            world_id: String::new(),
            continuity_id: String::new(),
        })
    }
    pub fn bind_book(&mut self, book: &str, world: &str) -> Result<()> {
        let changed = self.conn.execute(
            "UPDATE books SET world_id=?1,continuity_id=?2 WHERE id=?3",
            params![
                optional_id(world),
                if world.is_empty() {
                    None
                } else {
                    Some(format!("continuity:{world}"))
                },
                book
            ],
        )?;
        if changed == 1 {
            Ok(())
        } else {
            Err(StoreError::NotFound)
        }
    }
    pub fn delete_book(&mut self, book: &str) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM search_documents WHERE object_id IN (SELECT id FROM chapters WHERE book_id=?1)",[book])?;
        if tx.execute("DELETE FROM books WHERE id=?1", [book])? != 1 {
            return Err(StoreError::NotFound);
        }
        tx.commit()?;
        Ok(())
    }
    pub fn book_chapters(&self, book: &str, after: &str) -> Result<Vec<Document>> {
        Ok(self.conn.prepare("SELECT id,project_id,'chapter',title,substr(body,1,160),revision FROM chapters WHERE book_id=?1 AND rowid>coalesce((SELECT rowid FROM chapters WHERE id=?2 AND book_id=?1),0) ORDER BY rowid LIMIT 100")?.query_map(params![book,after],document_row)?.collect::<rusqlite::Result<_>>()?)
    }
    pub fn create_book_chapter(&mut self, book: &str, title: &str) -> Result<Document> {
        valid_title(title)?;
        let project: String = self
            .conn
            .query_row("SELECT project_id FROM books WHERE id=?1", [book], |r| {
                r.get(0)
            })
            .optional()?
            .ok_or(StoreError::NotFound)?;
        let chapter = id();
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO chapters(id,project_id,title,book_id) VALUES(?1,?2,?3,?4)",
            params![chapter, project, title, book],
        )?;
        index_document(&tx, &chapter, "chapter", &project, title, "")?;
        tx.commit()?;
        self.document(&chapter)
    }
}
