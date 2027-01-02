//! Read-only L01/L03 projection and scoped reference services.
use super::*;
#[uniffi::export]
pub fn reading_projection(source: String, footnotes_enabled: bool) -> Result<String> {
    let projection =
        lingchuang_text::markdown::project(&source, footnotes_enabled).map_err(error)?;
    serde_json::to_string(&projection).map_err(error)
}
#[uniffi::export]
pub fn validate_internal_reference(uri: String) -> bool {
    lingchuang_world::reference::Target::parse(&uri).is_some()
}

#[uniffi::export]
pub fn validate_reading_return(
    anchor_json: String,
    route_token: u64,
    source_id: String,
    revision: i64,
    source: String,
) -> bool {
    if anchor_json.len() > 4096 || source.len() > lingchuang_text::markdown::MAX_SOURCE_BYTES {
        return false;
    }
    serde_json::from_str::<lingchuang_world::reference::ReturnAnchor>(&anchor_json)
        .is_ok_and(|anchor| anchor.valid_for(route_token, &source_id, revision, &source))
}

#[uniffi::export]
impl AppClient {
    pub fn resolve_reading_reference(&self, uri: String, author: bool) -> Result<String> {
        let target = lingchuang_world::reference::Target::parse(&uri)
            .ok_or_else(|| error("内部引用格式无效"))?;
        let store = self.store.lock().map_err(error)?;
        match store.atlas_entity(
            &target.world_id,
            &target.continuity_id,
            &target.entity_id,
            author,
        ) {
            Ok(entity) => Ok(
                serde_json::json!({"status":"available","target":target,"entity":entity})
                    .to_string(),
            ),
            Err(db::StoreError::NotFound) => Ok("{\"status\":\"unavailable\"}".into()),
            Err(e) => Err(error(e)),
        }
    }
    pub fn reading_name_candidates(
        &self,
        world: String,
        continuity: String,
        query: String,
        author: bool,
        after: String,
    ) -> Result<String> {
        self.store
            .lock()
            .map_err(error)?
            .reference_candidates(&world, &continuity, &query, author, &after)
            .map(|v| v.to_string())
            .map_err(error)
    }
}
