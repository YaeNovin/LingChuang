use super::*;
#[derive(Clone, uniffi::Record)]
pub struct BranchItem {
    pub id: String,
    pub preview: String,
    pub status: String,
    pub generation_id: String,
    pub seq: i64,
    pub active: bool,
}
impl From<db::Branch> for BranchItem {
    fn from(v: db::Branch) -> Self {
        Self {
            id: v.id,
            preview: v.preview,
            status: v.status,
            generation_id: v.generation_id,
            seq: v.seq,
            active: v.active,
        }
    }
}
#[uniffi::export]
impl AppClient {
    pub fn conversation_branches(&self, id: String, before: i64) -> Result<Vec<BranchItem>> {
        Ok(self
            .store
            .lock()
            .map_err(error)?
            .branches(&id, before)
            .map_err(error)?
            .into_iter()
            .map(Into::into)
            .collect())
    }
    pub fn select_conversation_branch(&self, conversation: String, leaf: String) -> Result<()> {
        self.store
            .lock()
            .map_err(error)?
            .select_branch(&conversation, &leaf)
            .map_err(error)
    }
    pub fn edit_chat(
        &self,
        conversation: String,
        message: String,
        prompt: String,
        key: String,
    ) -> Result<String> {
        self.chat
            .start_edited(conversation, message, prompt, key)
            .map_err(error)
    }
}
