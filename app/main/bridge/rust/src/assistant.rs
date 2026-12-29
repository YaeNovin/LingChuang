use super::*;
#[derive(Clone, uniffi::Record)]
pub struct WritingJobInfo {
    pub id: String,
    pub document_id: String,
    pub base_revision: i64,
    pub mode: String,
    pub start_utf16: i64,
    pub end_utf16: i64,
    pub conversation_id: String,
    pub generation_id: String,
    pub context_id: String,
    pub prompt: String,
    pub state: String,
    pub applied_revision: Option<i64>,
}
impl From<db::WritingJob> for WritingJobInfo {
    fn from(v: db::WritingJob) -> Self {
        Self {
            id: v.id,
            document_id: v.document_id,
            base_revision: v.base_revision,
            mode: v.mode,
            start_utf16: v.start_utf16,
            end_utf16: v.end_utf16,
            conversation_id: v.conversation_id,
            generation_id: v.generation_id,
            context_id: v.context_id,
            prompt: v.prompt,
            state: v.state,
            applied_revision: v.applied_revision,
        }
    }
}
#[derive(Clone, uniffi::Record)]
pub struct WritingResultInfo {
    pub job: WritingJobInfo,
    pub suggestion: String,
    pub status: String,
    pub error: String,
    pub original_selection: String,
}
#[derive(Clone, uniffi::Record)]
pub struct ProposalChangeInfo {
    pub object_id: String,
    pub kind: String,
    pub before_json: Option<String>,
    pub after_json: String,
}
#[derive(Clone, uniffi::Record)]
pub struct ProposalInfo {
    pub id: String,
    pub world_id: String,
    pub generation_id: String,
    pub context_id: String,
    pub canonical_json: String,
    pub changes: Vec<ProposalChangeInfo>,
    pub reverted: bool,
}
impl From<db::ProposalReceipt> for ProposalInfo {
    fn from(r: db::ProposalReceipt) -> Self {
        Self {
            id: r.id,
            world_id: r.world_id,
            generation_id: r.generation_id,
            context_id: r.context_id,
            canonical_json: r.canonical_json,
            reverted: r.reverted,
            changes: r
                .changes
                .into_iter()
                .map(|c| ProposalChangeInfo {
                    object_id: c.object_id,
                    kind: c.kind,
                    before_json: c.before_json,
                    after_json: c.after_json,
                })
                .collect(),
        }
    }
}
#[uniffi::export]
impl AppClient {
    pub fn prepare_writing_job(
        &self,
        document: String,
        revision: i64,
        mode: String,
        start: i64,
        end: i64,
        context: String,
    ) -> Result<WritingJobInfo> {
        self.store
            .lock()
            .map_err(error)?
            .prepare_writing_job(&document, revision, &mode, start, end, &context)
            .map(Into::into)
            .map_err(error)
    }
    pub fn writing_job(&self, id: String) -> Result<WritingJobInfo> {
        self.store
            .lock()
            .map_err(error)?
            .writing_job(&id)
            .map(Into::into)
            .map_err(error)
    }
    pub fn start_writing_job(&self, id: String, key: String) -> Result<String> {
        let job = self
            .store
            .lock()
            .map_err(error)?
            .claim_writing_job(&id)
            .map_err(error)?;
        match self.chat.start(job.conversation_id, Some(job.prompt), key) {
            Ok(generation) => {
                self.store
                    .lock()
                    .map_err(error)?
                    .bind_writing_generation(&id, Some(&generation))
                    .map_err(error)?;
                Ok(generation)
            }
            Err(e) => {
                self.store
                    .lock()
                    .map_err(error)?
                    .bind_writing_generation(&id, None)
                    .map_err(error)?;
                Err(error(e))
            }
        }
    }
    pub fn writing_result(&self, id: String) -> Result<WritingResultInfo> {
        let r = self
            .store
            .lock()
            .map_err(error)?
            .writing_result(&id)
            .map_err(error)?;
        let original_selection = r.original_selection;
        Ok(WritingResultInfo {
            job: r.job.into(),
            suggestion: r.suggestion,
            status: r.status,
            error: r.error,
            original_selection,
        })
    }
    pub fn writing_jobs(&self, document: String) -> Result<Vec<WritingJobInfo>> {
        Ok(self
            .store
            .lock()
            .map_err(error)?
            .writing_jobs(&document)
            .map_err(error)?
            .into_iter()
            .map(Into::into)
            .collect())
    }
    pub fn apply_writing_job(&self, id: String) -> Result<Document> {
        self.store
            .lock()
            .map_err(error)?
            .apply_writing_job(&id)
            .map(Into::into)
            .map_err(error)
    }
    pub fn undo_writing_job(&self, id: String) -> Result<Document> {
        self.store
            .lock()
            .map_err(error)?
            .undo_writing_job(&id)
            .map(Into::into)
            .map_err(error)
    }
    pub fn preview_world_proposal(&self, job: String, json: String) -> Result<ProposalInfo> {
        self.store
            .lock()
            .map_err(error)?
            .preview_world_proposal(&job, &json)
            .map(Into::into)
            .map_err(error)
    }
    pub fn apply_world_proposal(&self, job: String, json: String) -> Result<ProposalInfo> {
        self.store
            .lock()
            .map_err(error)?
            .apply_world_proposal(&job, &json)
            .map(Into::into)
            .map_err(error)
    }
    pub fn undo_world_proposal(&self, id: String) -> Result<ProposalInfo> {
        self.store
            .lock()
            .map_err(error)?
            .undo_world_proposal(&id)
            .map(Into::into)
            .map_err(error)
    }
    pub fn proposal_for_job(&self, id: String) -> Result<Option<ProposalInfo>> {
        self.store
            .lock()
            .map_err(error)?
            .proposal_for_job(&id)
            .map(|v| v.map(Into::into))
            .map_err(error)
    }
}
#[uniffi::export]
pub fn format_text(text: String) -> Result<String> {
    let out = lingchuang_writing::format_paragraphs(&text);
    if out.len() > 2_000_000 {
        return Err(error("排版结果超过章节长度限制，请缩小处理范围"));
    }
    Ok(out)
}
#[uniffi::export]
pub fn quick_names(seed: u64) -> Vec<String> {
    lingchuang_writing::names(seed)
}
#[uniffi::export]
pub fn text_chunks(text: String, max_bytes: u32) -> Vec<String> {
    lingchuang_writing::text_chunks(&text, max_bytes.clamp(256, 16000) as usize)
}
