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
        self.book_page(project, "")
    }
    pub fn book_page(&self, project: &str, after: &str) -> Result<Vec<Book>> {
        Ok(self.conn.prepare("SELECT b.id,b.project_id,b.title,coalesce(b.world_id,''),coalesce(b.continuity_id,'') FROM books b JOIN projects p ON p.id=b.project_id WHERE b.project_id=?1 AND b.trashed=0 AND p.trashed=0 AND (?2='' OR (b.position,b.id)>(SELECT position,id FROM books WHERE id=?2 AND project_id=?1)) ORDER BY b.position,b.id LIMIT 100")?.query_map(params![project,after],row)?.collect::<rusqlite::Result<_>>()?)
    }
    pub fn document_book(&self, id: &str) -> Result<Option<Book>> {
        let book:Option<String>=self.conn.query_row("SELECT book_id FROM chapters WHERE id=?1 UNION ALL SELECT book_id FROM writing_notes WHERE id=?1",[id],|r|r.get(0)).optional()?;
        book.map(|s| self.book(&s)).transpose()
    }
    pub fn book(&self, book: &str) -> Result<Book> {
        active_book(&self.conn, book)?;
        self.conn.query_row("SELECT id,project_id,title,coalesce(world_id,''),coalesce(continuity_id,'') FROM books WHERE id=?1",[book],row).map_err(Into::into)
    }
    pub fn create_book(&mut self, project: &str, title: &str) -> Result<Book> {
        valid_title(title)?;
        let active: bool = self.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM projects WHERE id=?1 AND trashed=0)",
            [project],
            |r| r.get(0),
        )?;
        if !active {
            return Err(StoreError::NotFound);
        }
        let book = id();
        let tx = self.conn.transaction()?;
        tx.execute("INSERT INTO books(id,project_id,title,position) VALUES(?1,?2,?3,(SELECT coalesce(max(position),0)+1024 FROM books WHERE project_id=?2))",params![book,project,title])?;
        tx.execute("INSERT INTO book_details(book_id) VALUES(?1)", [&book])?;
        tx.commit()?;
        Ok(Book {
            id: book,
            project_id: project.into(),
            title: title.into(),
            world_id: String::new(),
            continuity_id: String::new(),
        })
    }
    pub fn bind_book(&mut self, book: &str, world: &str) -> Result<()> {
        active_book(&self.conn, book)?;
        let previous: Option<String> =
            self.conn
                .query_row("SELECT world_id FROM books WHERE id=?1", [book], |r| {
                    r.get(0)
                })?;
        if previous.as_deref().unwrap_or("") != world {
            let used:bool=self.conn.query_row("SELECT EXISTS(SELECT 1 FROM text_entity_refs r JOIN chapters c ON c.id=r.document_id WHERE c.book_id=?1)",[book],|r|r.get(0))?;
            if used {
                return Err(StoreError::Referenced);
            }
        }
        let changed = self.conn.execute(
            "UPDATE books SET world_id=?1,continuity_id=?2 WHERE id=?3",
            params![
                if world.is_empty() { None } else { Some(world) },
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
        self.trash_writing("book", book, true)
    }
    pub fn book_details(&self, book: &str) -> Result<BookDetails> {
        active_book(&self.conn, book)?;
        self.conn.query_row("SELECT b.id,b.title,coalesce(d.synopsis,''),coalesce(d.description,''),coalesce(d.revision,0),EXISTS(SELECT 1 FROM book_covers c WHERE c.book_id=b.id) FROM books b LEFT JOIN book_details d ON d.book_id=b.id WHERE b.id=?1",[book],|r|Ok(BookDetails{id:r.get(0)?,title:r.get(1)?,synopsis:r.get(2)?,description:r.get(3)?,revision:r.get(4)?,has_cover:r.get(5)?})).map_err(Into::into)
    }
    pub fn save_book_details(
        &mut self,
        book: &str,
        revision: i64,
        title: &str,
        synopsis: &str,
        description: &str,
    ) -> Result<BookDetails> {
        valid_title(title)?;
        if synopsis.len() > 64000 || description.len() > 64000 {
            return Err(StoreError::Invalid);
        }
        active_book(&self.conn, book)?;
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT OR IGNORE INTO book_details(book_id) VALUES(?1)",
            [book],
        )?;
        if tx.execute("UPDATE book_details SET synopsis=?1,description=?2,revision=revision+1 WHERE book_id=?3 AND revision=?4",params![synopsis,description,book,revision])?!=1{return Err(StoreError::Conflict)}
        tx.execute(
            "UPDATE books SET title=?1 WHERE id=?2",
            params![title, book],
        )?;
        tx.commit()?;
        self.book_details(book)
    }
    pub fn set_book_cover(&mut self, book: &str, path: &Path) -> Result<()> {
        active_book(&self.conn, book)?;
        if std::fs::metadata(path)?.len() > 524288 {
            return Err(StoreError::Invalid);
        }
        let bytes = std::fs::read(path)?;
        if !bytes.starts_with(&[0xff, 0xd8, 0xff]) {
            return Err(StoreError::Invalid);
        }
        let total: i64 = self.conn.query_row(
            "SELECT coalesce(sum(length(bytes)),0) FROM book_covers WHERE book_id<>?1",
            [book],
            |r| r.get(0),
        )?;
        if total + bytes.len() as i64 > 32 * 1024 * 1024 {
            return Err(StoreError::Invalid);
        }
        self.conn.execute("INSERT INTO book_covers(book_id,bytes) VALUES(?1,?2) ON CONFLICT(book_id) DO UPDATE SET bytes=excluded.bytes",params![book,bytes])?;
        Ok(())
    }
    pub fn export_book_cover(&self, book: &str, path: &Path) -> Result<()> {
        active_book(&self.conn, book)?;
        let bytes: Vec<u8> = self
            .conn
            .query_row(
                "SELECT bytes FROM book_covers WHERE book_id=?1",
                [book],
                |r| r.get(0),
            )
            .optional()?
            .ok_or(StoreError::NotFound)?;
        std::fs::write(path, bytes)?;
        Ok(())
    }
    pub fn remove_book_cover(&mut self, book: &str) -> Result<()> {
        active_book(&self.conn, book)?;
        self.conn
            .execute("DELETE FROM book_covers WHERE book_id=?1", [book])?;
        Ok(())
    }
    pub fn book_chapters(&self, book: &str, after: &str) -> Result<Vec<Document>> {
        active_book(&self.conn, book)?;
        Ok(self.conn.prepare("SELECT c.id,c.project_id,'chapter',c.title,substr(c.body,1,160),c.revision FROM chapters c LEFT JOIN volumes v ON v.id=c.volume_id WHERE c.book_id=?1 AND c.trashed=0 AND (v.id IS NULL OR v.trashed=0) AND (?2='' OR (c.position,c.id)>(SELECT position,id FROM chapters WHERE id=?2 AND book_id=?1)) ORDER BY c.position,c.id LIMIT 100")?.query_map(params![book,after],document_row)?.collect::<rusqlite::Result<_>>()?)
    }
    pub fn create_book_chapter(&mut self, book: &str, title: &str) -> Result<Document> {
        let item = self.create_writing_item(book, "chapter", title, "")?;
        self.document(&item.id)
    }
}
