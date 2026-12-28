//! Typed Kotlin-facing world contracts. Domain validation stays in Rust.
use super::*;
use lingchuang_world as domain;
macro_rules! mirror {
    ($name:ident,$source:path,{$($field:ident:$ty:ty),* $(,)?})=>{
        #[derive(Clone,uniffi::Record)] pub struct $name {$(pub $field:$ty),*}
        impl From<$source> for $name {fn from(value:$source)->Self {Self{$($field:value.$field),*}}}
        impl From<$name> for $source {fn from(value:$name)->Self {Self{$($field:value.$field),*}}}
    };
}
mirror!(BookItem,domain::Book,{id:String,project_id:String,title:String,world_id:String,continuity_id:String});
mirror!(WorldEntity,domain::Entity,{id:String,world_id:String,continuity_id:String,kind:String,title:String,body:String,summary:String,aliases:Vec<String>,tags:Vec<String>,fields_json:String,template_version:i64,revision:i64,canon_status:String,fact_kind:String,author_secret:bool,trashed:bool});
mirror!(RelationTypeItem,domain::RelationType,{id:String,world_id:String,label:String,inverse_label:String,directed:bool});
mirror!(RelationItem,domain::Relation,{id:String,world_id:String,continuity_id:String,from_id:String,to_id:String,type_id:String,from_title:String,to_title:String,label:String,inverse_label:String,directed:bool,source_id:String,note:String});
mirror!(EventItem,domain::WorldEvent,{entity_id:String,world_id:String,continuity_id:String,title:String,date_label:String,precision:String,chronology:Option<i64>,place_id:String,source_id:String,participants:Vec<String>,predecessors:Vec<String>});
mirror!(EntityRevision,domain::Revision,{revision:i64,saved_ms:i64,title:String});
#[derive(Clone, uniffi::Record)]
pub struct TemplateItem {
    pub kind: String,
    pub label: String,
    pub version: i64,
    pub fields_json: String,
}

#[uniffi::export]
impl AppClient {
    pub fn world_templates(&self) -> Result<Vec<TemplateItem>> {
        domain::templates()
            .into_iter()
            .map(|t| {
                Ok(TemplateItem {
                    kind: t.kind,
                    label: t.label,
                    version: t.version,
                    fields_json: serde_json::to_string(&t.fields).map_err(error)?,
                })
            })
            .collect()
    }
    pub fn books(&self, project_id: String) -> Result<Vec<BookItem>> {
        Ok(self
            .store
            .lock()
            .map_err(error)?
            .books(&project_id)
            .map_err(error)?
            .into_iter()
            .map(Into::into)
            .collect())
    }
    pub fn create_book(&self, project_id: String, title: String) -> Result<BookItem> {
        self.store
            .lock()
            .map_err(error)?
            .create_book(&project_id, &title)
            .map(Into::into)
            .map_err(error)
    }
    pub fn bind_book(&self, book_id: String, world_id: String) -> Result<()> {
        self.store
            .lock()
            .map_err(error)?
            .bind_book(&book_id, &world_id)
            .map_err(error)
    }
    pub fn delete_book(&self, book_id: String) -> Result<()> {
        self.store
            .lock()
            .map_err(error)?
            .delete_book(&book_id)
            .map_err(error)
    }
    pub fn book_chapters(&self, book_id: String, after_id: String) -> Result<Vec<Document>> {
        Ok(self
            .store
            .lock()
            .map_err(error)?
            .book_chapters(&book_id, &after_id)
            .map_err(error)?
            .into_iter()
            .map(Into::into)
            .collect())
    }
    pub fn create_book_chapter(&self, book_id: String, title: String) -> Result<Document> {
        self.store
            .lock()
            .map_err(error)?
            .create_book_chapter(&book_id, &title)
            .map(Into::into)
            .map_err(error)
    }
    pub fn create_entity(
        &self,
        world_id: String,
        kind: String,
        title: String,
    ) -> Result<WorldEntity> {
        self.store
            .lock()
            .map_err(error)?
            .create_entity(&world_id, &kind, &title)
            .map(Into::into)
            .map_err(error)
    }
    pub fn entity(&self, id: String) -> Result<WorldEntity> {
        self.store
            .lock()
            .map_err(error)?
            .entity(&id)
            .map(Into::into)
            .map_err(error)
    }
    pub fn save_entity(&self, entity: WorldEntity) -> Result<WorldEntity> {
        self.store
            .lock()
            .map_err(error)?
            .save_entity(entity.into())
            .map(Into::into)
            .map_err(error)
    }
    pub fn entity_page(
        &self,
        world_id: String,
        author_mode: bool,
        trash: bool,
        after_id: String,
    ) -> Result<Vec<WorldEntity>> {
        Ok(self
            .store
            .lock()
            .map_err(error)?
            .entity_page(&world_id, author_mode, trash, &after_id)
            .map_err(error)?
            .into_iter()
            .map(Into::into)
            .collect())
    }
    pub fn world_search(
        &self,
        world_id: String,
        query: String,
        mode: String,
        author_mode: bool,
        after_id: String,
    ) -> Result<Vec<WorldEntity>> {
        Ok(self
            .store
            .lock()
            .map_err(error)?
            .world_search(&world_id, &query, &mode, author_mode, &after_id)
            .map_err(error)?
            .into_iter()
            .map(Into::into)
            .collect())
    }
    pub fn trash_entity(&self, id: String, revision: i64, trash: bool) -> Result<WorldEntity> {
        self.store
            .lock()
            .map_err(error)?
            .trash_entity(&id, revision, trash)
            .map(Into::into)
            .map_err(error)
    }
    pub fn entity_revisions(
        &self,
        id: String,
        before_revision: i64,
    ) -> Result<Vec<EntityRevision>> {
        Ok(self
            .store
            .lock()
            .map_err(error)?
            .entity_revisions(&id, before_revision)
            .map_err(error)?
            .into_iter()
            .map(Into::into)
            .collect())
    }
    pub fn restore_entity_revision(
        &self,
        id: String,
        base_revision: i64,
        revision: i64,
    ) -> Result<WorldEntity> {
        self.store
            .lock()
            .map_err(error)?
            .restore_entity_revision(&id, base_revision, revision)
            .map(Into::into)
            .map_err(error)
    }
    pub fn relation_types(&self, world_id: String) -> Result<Vec<RelationTypeItem>> {
        Ok(self
            .store
            .lock()
            .map_err(error)?
            .relation_types(&world_id)
            .map_err(error)?
            .into_iter()
            .map(Into::into)
            .collect())
    }
    pub fn create_relation_type(
        &self,
        world_id: String,
        label: String,
        inverse_label: String,
        directed: bool,
    ) -> Result<RelationTypeItem> {
        self.store
            .lock()
            .map_err(error)?
            .create_relation_type(&world_id, &label, &inverse_label, directed)
            .map(Into::into)
            .map_err(error)
    }
    pub fn create_relation(
        &self,
        from_id: String,
        to_id: String,
        type_id: String,
        source_id: String,
        note: String,
    ) -> Result<String> {
        self.store
            .lock()
            .map_err(error)?
            .create_relation(&from_id, &to_id, &type_id, &source_id, &note)
            .map_err(error)
    }
    pub fn relations(
        &self,
        entity_id: String,
        type_id: String,
        author_mode: bool,
        after_id: String,
    ) -> Result<Vec<RelationItem>> {
        Ok(self
            .store
            .lock()
            .map_err(error)?
            .relations(&entity_id, &type_id, author_mode, &after_id)
            .map_err(error)?
            .into_iter()
            .map(Into::into)
            .collect())
    }
    pub fn remove_relation(&self, id: String) -> Result<()> {
        self.store
            .lock()
            .map_err(error)?
            .remove_relation(&id)
            .map_err(error)
    }
    pub fn backlinks(
        &self,
        entity_id: String,
        author_mode: bool,
        after_id: String,
    ) -> Result<Vec<WorldEntity>> {
        Ok(self
            .store
            .lock()
            .map_err(error)?
            .backlinks(&entity_id, author_mode, &after_id)
            .map_err(error)?
            .into_iter()
            .map(Into::into)
            .collect())
    }
    pub fn world_event(&self, entity_id: String) -> Result<EventItem> {
        self.store
            .lock()
            .map_err(error)?
            .world_event(&entity_id)
            .map(Into::into)
            .map_err(error)
    }
    pub fn save_world_event(&self, event: EventItem, revision: i64) -> Result<EventItem> {
        self.store
            .lock()
            .map_err(error)?
            .save_world_event(event.into(), revision)
            .map(Into::into)
            .map_err(error)
    }
    pub fn timeline(
        &self,
        world_id: String,
        author_mode: bool,
        after_id: String,
    ) -> Result<Vec<EventItem>> {
        Ok(self
            .store
            .lock()
            .map_err(error)?
            .timeline(&world_id, author_mode, &after_id)
            .map_err(error)?
            .into_iter()
            .map(Into::into)
            .collect())
    }
    pub fn rebuild_search(&self) -> Result<i64> {
        self.store
            .lock()
            .map_err(error)?
            .rebuild_search()
            .map_err(error)
    }
}
