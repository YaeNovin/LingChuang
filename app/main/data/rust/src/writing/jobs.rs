use super::*;
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WritingJob {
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
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WritingResult {
    pub job: WritingJob,
    pub suggestion: String,
    pub status: String,
    pub error: String,
    pub original: String,
    pub original_selection: String,
}
fn row(r: &rusqlite::Row<'_>) -> rusqlite::Result<WritingJob> {
    Ok(WritingJob {
        id: r.get(0)?,
        document_id: r.get(1)?,
        base_revision: r.get(2)?,
        mode: r.get(3)?,
        start_utf16: r.get(4)?,
        end_utf16: r.get(5)?,
        conversation_id: r.get(6)?,
        generation_id: r.get(7)?,
        context_id: r.get(8)?,
        prompt: r.get(9)?,
        state: r.get(10)?,
        applied_revision: r.get(11)?,
    })
}
pub(crate) fn check_context(conn: &Connection, document: &str, context: &str) -> Result<()> {
    if context.is_empty() {
        return Ok(());
    }
    let (book_world,world):(Option<String>,String)=conn.query_row("SELECT b.world_id,x.world_id FROM chapters c JOIN books b ON b.id=c.book_id JOIN context_bundles x ON x.id=?2 WHERE c.id=?1",params![document,context],|r|Ok((r.get(0)?,r.get(1)?))).optional()?.ok_or(StoreError::NotFound)?;
    if book_world.is_some_and(|s| s != world) {
        return Err(StoreError::ContextScope);
    }
    Ok(())
}
impl Store {
    pub fn prepare_writing_job(
        &mut self,
        document: &str,
        revision: i64,
        mode: &str,
        start: i64,
        end: i64,
        context: &str,
    ) -> Result<WritingJob> {
        let d = self.document(document)?;
        if d.kind != "chapter" || d.revision != revision || start < 0 || end < start {
            return Err(StoreError::Conflict);
        }
        check_context(&self.conn, document, context)?;
        let mut prompt = lingchuang_writing::prompt(&d.body, mode, start as usize, end as usize)
            .map_err(|_| StoreError::Invalid)?;
        if mode == "world_proposal" {
            if context.is_empty() {
                return Err(StoreError::Invalid);
            }
            let bundle = self.context_bundle(context)?;
            let types = self.relation_types(&bundle.world_id)?;
            let catalog = serde_json::to_string(&types.into_iter().take(64).collect::<Vec<_>>())
                .map_err(|_| StoreError::Invalid)?;
            prompt.push_str(&format!("\n目标 world_id：{}\n可用关系类型：{}\nJSON 契约：{{\"schema_version\":1,\"world_id\":\"{}\",\"operations\":[...]}}\n可选操作：create_entity(key 必须为 new:开头的临时键,kind,title,body,summary,aliases,tags,fields_json)；update_entity(id,base_revision,title,body,summary,aliases,tags,fields_json)；link(from,to,type_id,source_id,note)。所有字段名区分大小写。引用已有实体时使用快照中的 ID 与修订号；from/to/fields_json 可以引用同批 new: 临时键。仅提出草案，不声称已应用。",bundle.world_id,catalog,bundle.world_id));
        }
        let job = id();
        let conversation = id();
        let tx = self.conn.transaction()?;
        tx.execute("INSERT INTO conversations(id,title,kind,context_id,world_scope) VALUES(?1,'写作建议','writing',?2,(SELECT world_id FROM context_bundles WHERE id=?2))",params![conversation,if context.is_empty(){None}else{Some(context)}])?;
        tx.execute(
            "INSERT OR IGNORE INTO writing_bases VALUES(?1,?2,?3)",
            params![document, revision, d.body],
        )?;
        let a = lingchuang_text::utf16_to_utf8(&d.body, start as usize)
            .map_err(|_| StoreError::Invalid)?;
        let b = lingchuang_text::utf16_to_utf8(&d.body, end as usize)
            .map_err(|_| StoreError::Invalid)?;
        let original = if matches!(mode, "rewrite" | "world_proposal") {
            &d.body[a..b]
        } else {
            ""
        };
        tx.execute("INSERT INTO writing_jobs(id,document_id,base_revision,base_body,start_utf16,end_utf16,mode,conversation_id,context_id,prompt,original_selection) VALUES(?1,?2,?3,'',?4,?5,?6,?7,?8,?9,?10)",params![job,document,revision,start,end,mode,conversation,if context.is_empty(){None}else{Some(context)},prompt,original])?;
        tx.commit()?;
        self.writing_job(&job)
    }
    pub fn writing_job(&self, job: &str) -> Result<WritingJob> {
        self.conn.query_row("SELECT id,document_id,base_revision,mode,start_utf16,end_utf16,conversation_id,coalesce(generation_id,''),coalesce(context_id,''),prompt,state,applied_revision FROM writing_jobs WHERE id=?1",[job],row).optional()?.ok_or(StoreError::NotFound)
    }
    pub fn claim_writing_job(&mut self, job: &str) -> Result<WritingJob> {
        let before = self.writing_job(job)?;
        let doc = self.document(&before.document_id)?;
        if before.state != "prepared" || before.base_revision != doc.revision {
            return Err(StoreError::Conflict);
        }
        check_context(&self.conn, &doc.id, &before.context_id)?;
        if self.conn.execute(
            "UPDATE writing_jobs SET state='starting' WHERE id=?1 AND state='prepared'",
            [job],
        )? != 1
        {
            return Err(StoreError::Conflict);
        }
        self.writing_job(job)
    }
    pub fn bind_writing_generation(&mut self, job: &str, generation: Option<&str>) -> Result<()> {
        self.conn.execute(
            "UPDATE writing_jobs SET generation_id=?1,state=?2 WHERE id=?3 AND state='starting'",
            params![
                generation,
                if generation.is_some() {
                    "generated"
                } else {
                    "prepared"
                },
                job
            ],
        )?;
        Ok(())
    }
    pub fn writing_result(&self, job: &str) -> Result<WritingResult> {
        let job = self.writing_job(job)?;
        let (status, suggestion, error) = if job.generation_id.is_empty() {
            (job.state.clone(), String::new(), String::new())
        } else {
            self.conn.query_row("SELECT m.status,m.body,m.error FROM generations g JOIN messages m ON m.id=g.message_id WHERE g.id=?1",[&job.generation_id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?
        };
        let (original,original_selection)=self.conn.query_row("SELECT coalesce(b.body,''),j.original_selection FROM writing_jobs j LEFT JOIN writing_bases b ON b.document_id=j.document_id AND b.revision=j.base_revision WHERE j.id=?1",[&job.id],|r|Ok((r.get(0)?,r.get(1)?)))?;
        Ok(WritingResult {
            job,
            suggestion,
            status,
            error,
            original,
            original_selection,
        })
    }
    pub fn apply_writing_job(&mut self, id: &str) -> Result<Document> {
        let result = self.writing_result(id)?;
        let job = &result.job;
        if job.state != "generated" || result.status != "complete" {
            return Err(StoreError::Conflict);
        }
        let d = self.document(&job.document_id)?;
        if d.revision != job.base_revision || d.body != result.original {
            return Err(StoreError::Conflict);
        }
        check_context(&self.conn, &d.id, &job.context_id)?;
        let body = lingchuang_writing::apply_text(
            &d.body,
            &job.mode,
            job.start_utf16 as usize,
            job.end_utf16 as usize,
            &result.suggestion,
        )
        .map_err(|_| StoreError::Invalid)?;
        let tx = self.conn.transaction()?;
        let next = write_doc(&tx, &d, d.revision, &d.title, &body)?;
        tx.execute(
            "UPDATE writing_jobs SET applied_revision=?1,state='applied' WHERE id=?2",
            params![next.revision, id],
        )?;
        prune_bases(&tx, &d.id, next.revision)?;
        tx.commit()?;
        Ok(next)
    }
    pub fn undo_writing_job(&mut self, id: &str) -> Result<Document> {
        let result = self.writing_result(id)?;
        let job = &result.job;
        let d = self.document(&job.document_id)?;
        let applied = lingchuang_writing::apply_text(
            &result.original,
            &job.mode,
            job.start_utf16 as usize,
            job.end_utf16 as usize,
            &result.suggestion,
        )
        .map_err(|_| StoreError::Conflict)?;
        if job.state != "applied" || Some(d.revision) != job.applied_revision || d.body != applied {
            return Err(StoreError::Conflict);
        }
        let tx = self.conn.transaction()?;
        let next = write_doc(&tx, &d, d.revision, &d.title, &result.original)?;
        tx.execute("UPDATE writing_jobs SET state='reverted' WHERE id=?1", [id])?;
        prune_bases(&tx, &d.id, next.revision)?;
        tx.commit()?;
        Ok(next)
    }
    pub fn writing_jobs(&self, document: &str) -> Result<Vec<WritingJob>> {
        Ok(self.conn.prepare("SELECT id,document_id,base_revision,mode,start_utf16,end_utf16,conversation_id,coalesce(generation_id,''),coalesce(context_id,''),prompt,state,applied_revision FROM writing_jobs WHERE document_id=?1 ORDER BY rowid DESC LIMIT 50")?.query_map([document],row)?.collect::<rusqlite::Result<_>>()?)
    }
}

pub(crate) fn prune_bases(tx: &Transaction<'_>, document: &str, revision: i64) -> Result<()> {
    tx.execute("DELETE FROM writing_bases WHERE document_id=?1 AND revision<>?2 AND revision NOT IN (SELECT base_revision FROM writing_jobs WHERE document_id=?1 AND state='applied' AND applied_revision=?2)",params![document,revision])?;
    Ok(())
}
