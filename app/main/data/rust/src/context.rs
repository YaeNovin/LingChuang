use super::*;
impl Store {
    pub fn build_context(
        &mut self,
        world: &str,
        ids: &[String],
        budget: usize,
        allow_draft: bool,
        allow_secret: bool,
    ) -> Result<ContextBundle> {
        if ids.is_empty() || ids.len() > 16 || !(1024..=64000).contains(&budget) {
            return Err(StoreError::Invalid);
        }
        let mut sources = vec![];
        for object in ids {
            let source=self.conn.query_row("SELECT id,world_id,title,revision,substr(CAST(body AS BLOB),1,?2),length(CAST(body AS BLOB)),canon_status='draft',author_secret,fact_kind,summary,aliases_json,tags_json,fields_json,kind FROM entries WHERE id=?1 AND trashed=0",params![object,(budget+4) as i64],|r|{
                let bytes:Vec<u8>=r.get(4)?;
                let body=lingchuang_context::snapshot_prefix(&bytes,r.get::<_,i64>(5)?.max(0) as usize).map_err(|e|rusqlite::Error::FromSqlConversionFailure(4,rusqlite::types::Type::Blob,Box::new(e)))?;
                let text=format!("类型：{}\n简介：{}\n别名：{}\n标签：{}\n字段：{}\n正文：\n{}",r.get::<_,String>(13)?,r.get::<_,String>(9)?,r.get::<_,String>(10)?,r.get::<_,String>(11)?,r.get::<_,String>(12)?,body);
                let original_bytes=text.len()-body.len()+r.get::<_,i64>(5)? as usize;
                Ok(ContextSource{id:r.get(0)?,world_id:r.get(1)?,title:r.get(2)?,revision:r.get(3)?,text,original_bytes,draft:r.get(6)?,secret:r.get(7)?,fact_kind:r.get(8)?,truncated:false})
            }).optional()?.ok_or(StoreError::NotFound)?;
            sources.push(source);
        }
        let bundle = ContextBundle::build(
            id(),
            world.into(),
            sources,
            budget,
            allow_draft,
            allow_secret,
        )
        .map_err(|_| StoreError::Invalid)?;
        let raw = serde_json::to_string(&bundle).map_err(|_| StoreError::Invalid)?;
        self.conn.execute(
            "INSERT INTO context_bundles VALUES(?1,?2,?3,?4)",
            params![bundle.id, world, raw, now_ms()],
        )?;
        Ok(bundle)
    }
    pub fn context_bundle(&self, id: &str) -> Result<ContextBundle> {
        let raw: String = self
            .conn
            .query_row("SELECT json FROM context_bundles WHERE id=?1", [id], |r| {
                r.get(0)
            })
            .optional()?
            .ok_or(StoreError::NotFound)?;
        let bundle: ContextBundle = serde_json::from_str(&raw).map_err(|_| StoreError::Invalid)?;
        if !bundle.valid() {
            return Err(StoreError::Invalid);
        }
        Ok(bundle)
    }
    pub fn conversation_context(&self, conversation: &str) -> Result<Option<ContextBundle>> {
        let id: Option<String> = self
            .conn
            .query_row(
                "SELECT context_id FROM conversations WHERE id=?1",
                [conversation],
                |r| r.get(0),
            )
            .optional()?
            .ok_or(StoreError::NotFound)?;
        id.map(|s| self.context_bundle(&s)).transpose()
    }
    pub fn attach_context(&mut self, conversation: &str, context: &str) -> Result<()> {
        let tx = self.conn.transaction()?;
        let active:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM messages WHERE conversation_id=?1 AND status IN ('queued','streaming'))",[conversation],|r|r.get(0))?;
        if active {
            return Err(StoreError::Conflict);
        }
        let old: Option<String> = tx
            .query_row(
                "SELECT world_scope FROM conversations WHERE id=?1",
                [conversation],
                |r| r.get(0),
            )
            .optional()?
            .ok_or(StoreError::NotFound)?;
        if context.is_empty() {
            tx.execute(
                "UPDATE conversations SET context_id=NULL WHERE id=?1",
                [conversation],
            )?;
        } else {
            let world: String = tx
                .query_row(
                    "SELECT world_id FROM context_bundles WHERE id=?1",
                    [context],
                    |r| r.get(0),
                )
                .optional()?
                .ok_or(StoreError::NotFound)?;
            if old.is_some_and(|s| s != world) {
                return Err(StoreError::ContextScope);
            }
            tx.execute(
                "UPDATE conversations SET context_id=?1,world_scope=?2 WHERE id=?3",
                params![context, world, conversation],
            )?;
        }
        tx.commit()?;
        Ok(())
    }
}
