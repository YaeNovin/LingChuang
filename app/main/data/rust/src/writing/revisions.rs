use super::*;
impl Store {
    pub fn document_revisions(&self, document: &str) -> Result<Vec<Revision>> {
        self.document(document)?;
        Ok(self.conn.prepare("SELECT revision,created_ms,substr(title,1,160) FROM document_revisions WHERE document_id=?1 ORDER BY revision DESC LIMIT 32")?.query_map([document],|r|Ok(Revision{revision:r.get(0)?,saved_ms:r.get(1)?,title:r.get(2)?}))?.collect::<rusqlite::Result<_>>()?)
    }
    pub fn restore_document_revision(
        &mut self,
        document: &str,
        base: i64,
        revision: i64,
    ) -> Result<Document> {
        let (title, body): (String, String) = self
            .conn
            .query_row(
                "SELECT title,body FROM document_revisions WHERE document_id=?1 AND revision=?2",
                params![document, revision],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
            .ok_or(StoreError::NotFound)?;
        self.save_document(document, base, &title, &body)
    }
}
