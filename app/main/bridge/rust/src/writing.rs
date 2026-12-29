use super::world::EntityRevision;
use super::*;
#[derive(Clone, uniffi::Record)]
pub struct BookDetails {
    pub id: String,
    pub title: String,
    pub synopsis: String,
    pub description: String,
    pub revision: i64,
    pub has_cover: bool,
}
impl From<db::BookDetails> for BookDetails {
    fn from(v: db::BookDetails) -> Self {
        Self {
            id: v.id,
            title: v.title,
            synopsis: v.synopsis,
            description: v.description,
            revision: v.revision,
            has_cover: v.has_cover,
        }
    }
}
#[derive(Clone, uniffi::Record)]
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
impl From<db::WritingItem> for WritingItem {
    fn from(v: db::WritingItem) -> Self {
        Self {
            id: v.id,
            book_id: v.book_id,
            kind: v.kind,
            title: v.title,
            preview: v.preview,
            volume_id: v.volume_id,
            position: v.position,
            revision: v.revision,
            trashed: v.trashed,
        }
    }
}
#[derive(Clone, uniffi::Record)]
pub struct TextReference {
    pub id: String,
    pub entity_id: String,
    pub title: String,
    pub start_utf16: i64,
    pub end_utf16: i64,
    pub revision: i64,
}
impl From<db::TextReference> for TextReference {
    fn from(v: db::TextReference) -> Self {
        Self {
            id: v.id,
            entity_id: v.entity_id,
            title: v.title,
            start_utf16: v.start_utf16,
            end_utf16: v.end_utf16,
            revision: v.revision,
        }
    }
}
#[uniffi::export]
impl AppClient {
    pub fn document_book(&self, id: String) -> Result<Option<super::world::BookItem>> {
        self.store
            .lock()
            .map_err(error)?
            .document_book(&id)
            .map(|b| b.map(Into::into))
            .map_err(error)
    }

    pub fn book(&self, id: String) -> Result<super::world::BookItem> {
        self.store
            .lock()
            .map_err(error)?
            .book(&id)
            .map(Into::into)
            .map_err(error)
    }

    pub fn scope_page(&self, kind: String, trash: bool, after: String) -> Result<Vec<NamedItem>> {
        Ok(self
            .store
            .lock()
            .map_err(error)?
            .scope_page(&kind, trash, &after)
            .map_err(error)?
            .into_iter()
            .map(Into::into)
            .collect())
    }
    pub fn rename_project(&self, id: String, title: String) -> Result<()> {
        self.store
            .lock()
            .map_err(error)?
            .rename_project(&id, &title)
            .map_err(error)
    }

    pub fn book_page(&self, project: String, after: String) -> Result<Vec<super::world::BookItem>> {
        Ok(self
            .store
            .lock()
            .map_err(error)?
            .book_page(&project, &after)
            .map_err(error)?
            .into_iter()
            .map(Into::into)
            .collect())
    }
    pub fn book_trash_page(&self, project: String, after: String) -> Result<Vec<WritingItem>> {
        Ok(self
            .store
            .lock()
            .map_err(error)?
            .book_trash_page(&project, &after)
            .map_err(error)?
            .into_iter()
            .map(Into::into)
            .collect())
    }

    pub fn book_details(&self, book: String) -> Result<BookDetails> {
        self.store
            .lock()
            .map_err(error)?
            .book_details(&book)
            .map(Into::into)
            .map_err(error)
    }
    pub fn save_book_details(
        &self,
        book: String,
        revision: i64,
        title: String,
        synopsis: String,
        description: String,
    ) -> Result<BookDetails> {
        self.store
            .lock()
            .map_err(error)?
            .save_book_details(&book, revision, &title, &synopsis, &description)
            .map(Into::into)
            .map_err(error)
    }
    pub fn set_book_cover(&self, book: String, path: String) -> Result<()> {
        self.store
            .lock()
            .map_err(error)?
            .set_book_cover(&book, Path::new(&path))
            .map_err(error)
    }
    pub fn export_book_cover(&self, book: String, path: String) -> Result<()> {
        self.store
            .lock()
            .map_err(error)?
            .export_book_cover(&book, Path::new(&path))
            .map_err(error)
    }
    pub fn remove_book_cover(&self, book: String) -> Result<()> {
        self.store
            .lock()
            .map_err(error)?
            .remove_book_cover(&book)
            .map_err(error)
    }
    pub fn writing_page(
        &self,
        book: String,
        kind: String,
        trash: bool,
        after: String,
    ) -> Result<Vec<WritingItem>> {
        Ok(self
            .store
            .lock()
            .map_err(error)?
            .writing_page(&book, &kind, trash, &after)
            .map_err(error)?
            .into_iter()
            .map(Into::into)
            .collect())
    }
    pub fn create_writing_item(
        &self,
        book: String,
        kind: String,
        title: String,
        volume: String,
    ) -> Result<WritingItem> {
        self.store
            .lock()
            .map_err(error)?
            .create_writing_item(&book, &kind, &title, &volume)
            .map(Into::into)
            .map_err(error)
    }
    pub fn trash_writing(&self, kind: String, id: String, trash: bool) -> Result<()> {
        self.store
            .lock()
            .map_err(error)?
            .trash_writing(&kind, &id, trash)
            .map_err(error)
    }
    pub fn writing_trash(&self, project: String) -> Result<Vec<WritingItem>> {
        Ok(self
            .store
            .lock()
            .map_err(error)?
            .writing_trash(&project)
            .map_err(error)?
            .into_iter()
            .map(Into::into)
            .collect())
    }
    pub fn move_writing(&self, kind: String, id: String, up: bool) -> Result<()> {
        self.store
            .lock()
            .map_err(error)?
            .move_writing(&kind, &id, up)
            .map_err(error)
    }
    pub fn rename_volume(&self, id: String, revision: i64, title: String) -> Result<()> {
        self.store
            .lock()
            .map_err(error)?
            .rename_volume(&id, revision, &title)
            .map_err(error)
    }
    pub fn assign_volume(
        &self,
        chapter: String,
        revision: i64,
        volume: String,
    ) -> Result<Document> {
        self.store
            .lock()
            .map_err(error)?
            .assign_volume(&chapter, revision, &volume)
            .map(Into::into)
            .map_err(error)
    }
    pub fn document_revisions(&self, id: String) -> Result<Vec<EntityRevision>> {
        Ok(self
            .store
            .lock()
            .map_err(error)?
            .document_revisions(&id)
            .map_err(error)?
            .into_iter()
            .map(Into::into)
            .collect())
    }
    pub fn restore_document_revision(
        &self,
        id: String,
        base: i64,
        revision: i64,
    ) -> Result<Document> {
        self.store
            .lock()
            .map_err(error)?
            .restore_document_revision(&id, base, revision)
            .map(Into::into)
            .map_err(error)
    }
    pub fn text_references(&self, id: String) -> Result<Vec<TextReference>> {
        Ok(self
            .store
            .lock()
            .map_err(error)?
            .text_references(&id)
            .map_err(error)?
            .into_iter()
            .map(Into::into)
            .collect())
    }
    pub fn add_text_reference(
        &self,
        id: String,
        revision: i64,
        entity: String,
        start: i64,
        end: i64,
    ) -> Result<TextReference> {
        self.store
            .lock()
            .map_err(error)?
            .add_text_reference(&id, revision, &entity, start, end)
            .map(Into::into)
            .map_err(error)
    }
    pub fn remove_text_reference(&self, id: String) -> Result<()> {
        self.store
            .lock()
            .map_err(error)?
            .remove_text_reference(&id)
            .map_err(error)
    }
}
