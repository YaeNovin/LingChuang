use super::*;
#[derive(Clone, uniffi::Record)]
pub struct ContextSourceItem {
    pub id: String,
    pub world_id: String,
    pub title: String,
    pub revision: i64,
    pub text: String,
    pub draft: bool,
    pub secret: bool,
    pub fact_kind: String,
    pub truncated: bool,
}
#[derive(Clone, uniffi::Record)]
pub struct ContextInfo {
    pub id: String,
    pub world_id: String,
    pub sources: Vec<ContextSourceItem>,
    pub budget_bytes: u64,
    pub used_bytes: u64,
    pub omitted: Vec<String>,
    pub warnings: Vec<String>,
}
impl From<db::ContextBundle> for ContextInfo {
    fn from(v: db::ContextBundle) -> Self {
        Self {
            id: v.id,
            world_id: v.world_id,
            budget_bytes: v.budget_bytes as u64,
            used_bytes: v.used_bytes as u64,
            omitted: v.omitted,
            warnings: v.warnings,
            sources: v
                .sources
                .into_iter()
                .map(|s| ContextSourceItem {
                    id: s.id,
                    world_id: s.world_id,
                    title: s.title,
                    revision: s.revision,
                    text: s.text,
                    draft: s.draft,
                    secret: s.secret,
                    fact_kind: s.fact_kind,
                    truncated: s.truncated,
                })
                .collect(),
        }
    }
}
#[uniffi::export]
impl AppClient {
    pub fn build_context(
        &self,
        world: String,
        ids: Vec<String>,
        budget: u64,
        drafts: bool,
        secrets: bool,
    ) -> Result<ContextInfo> {
        self.store
            .lock()
            .map_err(error)?
            .build_context(
                &world,
                &ids,
                usize::try_from(budget).map_err(error)?,
                drafts,
                secrets,
            )
            .map(Into::into)
            .map_err(error)
    }
    pub fn context_bundle(&self, id: String) -> Result<ContextInfo> {
        self.store
            .lock()
            .map_err(error)?
            .context_bundle(&id)
            .map(Into::into)
            .map_err(error)
    }
    pub fn conversation_context(&self, id: String) -> Result<Option<ContextInfo>> {
        self.store
            .lock()
            .map_err(error)?
            .conversation_context(&id)
            .map(|x| x.map(Into::into))
            .map_err(error)
    }
    pub fn attach_context(&self, conversation: String, context: String) -> Result<()> {
        self.store
            .lock()
            .map_err(error)?
            .attach_context(&conversation, &context)
            .map_err(error)
    }
}
