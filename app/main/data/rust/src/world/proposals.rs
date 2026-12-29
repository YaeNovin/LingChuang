use super::*;
use lingchuang_writing::{ProposalOperation, parse_proposal};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProposalChange {
    pub object_id: String,
    pub kind: String,
    pub before_json: Option<String>,
    pub after_json: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProposalReceipt {
    pub id: String,
    pub world_id: String,
    pub generation_id: String,
    pub context_id: String,
    pub canonical_json: String,
    pub changes: Vec<ProposalChange>,
    pub reverted: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct LinkState {
    id: String,
    world_id: String,
    continuity_id: String,
    from_id: String,
    to_id: String,
    type_id: String,
    source_id: Option<String>,
    note: String,
}
fn read_link(conn: &Connection, id: &str) -> Result<LinkState> {
    conn.query_row("SELECT id,world_id,continuity_id,from_id,to_id,type_id,source_id,note FROM relations WHERE id=?1",[id],|r|Ok(LinkState{id:r.get(0)?,world_id:r.get(1)?,continuity_id:r.get(2)?,from_id:r.get(3)?,to_id:r.get(4)?,type_id:r.get(5)?,source_id:r.get(6)?,note:r.get(7)?})).optional()?.ok_or(StoreError::NotFound)
}
fn serialized<T: Serialize>(v: &T) -> Result<String> {
    serde_json::to_string(v).map_err(|_| StoreError::InvalidProposal)
}
fn write_entry(tx: &Transaction<'_>, e: &Entity, expected: i64) -> Result<()> {
    if !validate_entity(e) {
        return Err(StoreError::InvalidProposal);
    }
    if tx.execute("UPDATE entries SET title=?1,body=?2,summary=?3,aliases_json=?4,tags_json=?5,fields_json=?6,canon_status=?7,fact_kind=?8,author_secret=?9,trashed=?10,revision=?11 WHERE id=?12 AND revision=?13",params![e.title,e.body,e.summary,serialized(&e.aliases)?,serialized(&e.tags)?,e.fields_json,e.canon_status,e.fact_kind,e.author_secret,e.trashed,e.revision,e.id,expected])?!=1{return Err(StoreError::Conflict)}
    index_entity(tx, e)?;
    snapshot(tx, e)?;
    Ok(())
}
fn resolve(
    value: &str,
    ids: &HashMap<String, String>,
    selected: &HashSet<String>,
) -> Result<String> {
    if let Some(id) = ids.get(value) {
        Ok(id.clone())
    } else if selected.contains(value) {
        Ok(value.into())
    } else {
        Err(StoreError::InvalidProposal)
    }
}
fn field_ids(
    kind: &str,
    raw: &str,
    ids: &HashMap<String, String>,
    selected: &HashSet<String>,
) -> Result<String> {
    let mut value: Value = serde_json::from_str(raw).map_err(|_| StoreError::InvalidProposal)?;
    for field in templates()
        .into_iter()
        .find(|t| t.kind == kind)
        .ok_or(StoreError::InvalidProposal)?
        .fields
        .into_iter()
        .filter(|f| f.value_type == "entity")
    {
        if let Some(target) = value.get(&field.key).and_then(Value::as_str) {
            let id = resolve(target, ids, selected)?;
            value[&field.key] = Value::String(id);
        }
    }
    serialized(&value)
}
impl Store {
    pub fn preview_world_proposal(&mut self, job: &str, raw: &str) -> Result<ProposalReceipt> {
        self.process_world_proposal(job, raw, false)
    }
    pub fn apply_world_proposal(&mut self, job: &str, raw: &str) -> Result<ProposalReceipt> {
        self.process_world_proposal(job, raw, true)
    }
    fn process_world_proposal(
        &mut self,
        job_id: &str,
        raw: &str,
        apply: bool,
    ) -> Result<ProposalReceipt> {
        let result = self.writing_result(job_id)?;
        let job = &result.job;
        if job.mode != "world_proposal"
            || job.state != "generated"
            || result.status != "complete"
            || job.context_id.is_empty()
        {
            return Err(StoreError::Conflict);
        }
        let origin = self.document(&job.document_id)?;
        if origin.revision != job.base_revision || origin.body != result.original {
            return Err(StoreError::Conflict);
        }
        crate::writing::check_context(&self.conn, &job.document_id, &job.context_id)?;
        let proposal = parse_proposal(if raw.is_empty() {
            &result.suggestion
        } else {
            raw
        })
        .map_err(|_| StoreError::InvalidProposal)?;
        let context = self.context_bundle(&job.context_id)?;
        if context.world_id != proposal.world_id {
            return Err(StoreError::InvalidProposal);
        }
        for source in &context.sources {
            let current = self.entity(&source.id)?;
            if current.revision != source.revision
                || current.world_id != context.world_id
                || current.trashed
            {
                return Err(StoreError::Conflict);
            }
        }
        let includes_secret = context.sources.iter().any(|s| s.secret);
        let selected: HashSet<String> = context.sources.iter().map(|s| s.id.clone()).collect();
        let revisions: HashMap<String, i64> = context
            .sources
            .iter()
            .map(|s| (s.id.clone(), s.revision))
            .collect();
        let mut ids = HashMap::new();
        let mut updated = HashSet::new();
        for op in &proposal.operations {
            match op {
                ProposalOperation::CreateEntity { key, .. } => {
                    if !key.starts_with("new:")
                        || key.len() > 64
                        || ids.insert(key.clone(), id()).is_some()
                    {
                        return Err(StoreError::InvalidProposal);
                    }
                }
                ProposalOperation::UpdateEntity {
                    id, base_revision, ..
                } if revisions.get(id) != Some(base_revision) || !updated.insert(id.clone()) => {
                    return Err(StoreError::InvalidProposal);
                }
                _ => {}
            }
        }
        let batch = id();
        let continuity = format!("continuity:{}", proposal.world_id);
        let tx = self.conn.transaction()?;
        // Allocate all new identities before validating links between operations.
        for op in &proposal.operations {
            if let ProposalOperation::CreateEntity {
                key, kind, title, ..
            } = op
            {
                valid_title(title)?;
                let kind = canonical_kind(kind);
                if !templates().iter().any(|t| t.kind == kind) {
                    return Err(StoreError::InvalidProposal);
                }
                tx.execute("INSERT INTO entries(id,world_id,continuity_id,kind,title,canon_status) VALUES(?1,?2,?3,?4,?5,'draft')",params![ids[key],proposal.world_id,continuity,kind,title])?;
                if kind == "event" {
                    tx.execute("INSERT INTO world_events(entity_id,world_id,continuity_id) VALUES(?1,?2,?3)",params![ids[key],proposal.world_id,continuity])?;
                }
            }
        }
        let mut changes = vec![];
        for op in &proposal.operations {
            match op {
                ProposalOperation::CreateEntity {
                    key,
                    kind,
                    title,
                    body,
                    summary,
                    aliases,
                    tags,
                    fields_json,
                } => {
                    let mut e = read_entity(&tx, &ids[key])?;
                    e.title = title.clone();
                    e.body = body.clone();
                    e.summary = summary.clone();
                    e.aliases = aliases.clone();
                    e.tags = tags.clone();
                    e.fields_json = field_ids(canonical_kind(kind), fields_json, &ids, &selected)?;
                    e.author_secret = includes_secret;
                    write_entry(&tx, &e, 0)?;
                    changes.push(ProposalChange {
                        object_id: e.id.clone(),
                        kind: "entity".into(),
                        before_json: None,
                        after_json: serialized(&e)?,
                    });
                }
                ProposalOperation::UpdateEntity {
                    id,
                    base_revision,
                    title,
                    body,
                    summary,
                    aliases,
                    tags,
                    fields_json,
                } => {
                    let mut e = read_entity(&tx, id)?;
                    if e.world_id != proposal.world_id || e.revision != *base_revision || e.trashed
                    {
                        return Err(StoreError::Conflict);
                    }
                    let before = serialized(&e)?;
                    e.title = title.clone();
                    e.body = body.clone();
                    e.summary = summary.clone();
                    e.aliases = aliases.clone();
                    e.tags = tags.clone();
                    e.fields_json = field_ids(&e.kind, fields_json, &ids, &selected)?;
                    e.canon_status = "draft".into();
                    e.author_secret |= includes_secret;
                    e.revision += 1;
                    write_entry(&tx, &e, *base_revision)?;
                    changes.push(ProposalChange {
                        object_id: e.id.clone(),
                        kind: "entity".into(),
                        before_json: Some(before),
                        after_json: serialized(&e)?,
                    });
                }
                _ => {}
            }
        }
        for op in &proposal.operations {
            if let ProposalOperation::Link {
                from,
                to,
                type_id,
                source_id,
                note,
            } = op
            {
                let from = resolve(from, &ids, &selected)?;
                let to = resolve(to, &ids, &selected)?;
                let source = if source_id.is_empty() {
                    None
                } else {
                    Some(resolve(source_id, &ids, &selected)?)
                };
                check_link(&tx, &from, &proposal.world_id, &continuity)?;
                check_link(&tx, &to, &proposal.world_id, &continuity)?;
                if let Some(s) = &source {
                    check_link(&tx, s, &proposal.world_id, &continuity)?
                }
                if note.len() > 8192 {
                    return Err(StoreError::InvalidProposal);
                }
                let relation = id();
                tx.execute(
                    "INSERT INTO relations VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
                    params![
                        relation,
                        proposal.world_id,
                        continuity,
                        from,
                        to,
                        type_id,
                        source,
                        note
                    ],
                )?;
                let link = read_link(&tx, &relation)?;
                changes.push(ProposalChange {
                    object_id: relation,
                    kind: "relation".into(),
                    before_json: None,
                    after_json: serialized(&link)?,
                });
            }
        }
        let canonical = serialized(&proposal)?;
        tx.execute(
            "INSERT INTO proposal_batches VALUES(?1,?2,?3,?4,?5,?6,0)",
            params![
                batch,
                proposal.world_id,
                job.generation_id,
                job.context_id,
                canonical,
                now_ms()
            ],
        )?;
        for c in &changes {
            tx.execute(
                "INSERT INTO proposal_changes VALUES(?1,?2,?3,?4,?5)",
                params![batch, c.object_id, c.kind, c.before_json, c.after_json],
            )?;
        }
        let receipt = ProposalReceipt {
            id: batch,
            world_id: proposal.world_id,
            generation_id: job.generation_id.clone(),
            context_id: job.context_id.clone(),
            canonical_json: canonical,
            changes,
            reverted: false,
        };
        if apply {
            if tx.execute(
                "UPDATE writing_jobs SET state='applied' WHERE id=?1 AND state='generated'",
                [job_id],
            )? != 1
            {
                return Err(StoreError::Conflict);
            }
            tx.commit()?;
        } else {
            tx.rollback()?;
        }
        Ok(receipt)
    }
    pub fn proposal_receipt(&self, batch: &str) -> Result<ProposalReceipt> {
        let mut r=self.conn.query_row("SELECT id,world_id,generation_id,context_id,changes_json,reverted FROM proposal_batches WHERE id=?1",[batch],|r|Ok(ProposalReceipt{id:r.get(0)?,world_id:r.get(1)?,generation_id:r.get(2)?,context_id:r.get(3)?,canonical_json:r.get(4)?,changes:vec![],reverted:r.get(5)?})).optional()?.ok_or(StoreError::NotFound)?;
        r.changes=self.conn.prepare("SELECT object_id,kind,before_json,after_json FROM proposal_changes WHERE batch_id=?1 ORDER BY rowid")?.query_map([batch],|r|Ok(ProposalChange{object_id:r.get(0)?,kind:r.get(1)?,before_json:r.get(2)?,after_json:r.get(3)?}))?.collect::<rusqlite::Result<_>>()?;
        Ok(r)
    }
    pub fn undo_world_proposal(&mut self, batch: &str) -> Result<ProposalReceipt> {
        let r = self.proposal_receipt(batch)?;
        if r.reverted {
            return Err(StoreError::Conflict);
        }
        let tx = self.conn.transaction()?;
        for c in &r.changes {
            if c.kind == "entity" {
                let e = read_entity(&tx, &c.object_id)?;
                if serialized(&e)? != c.after_json {
                    return Err(StoreError::Conflict);
                }
            } else {
                let link = read_link(&tx, &c.object_id)?;
                if serialized(&link)? != c.after_json {
                    return Err(StoreError::Conflict);
                }
            }
        }
        for c in r.changes.iter().filter(|c| c.kind == "relation") {
            tx.execute("DELETE FROM relations WHERE id=?1", [&c.object_id])?;
        }
        for c in r
            .changes
            .iter()
            .filter(|c| c.kind == "entity" && c.before_json.is_some())
        {
            let after = read_entity(&tx, &c.object_id)?;
            let mut before: Entity = serde_json::from_str(c.before_json.as_ref().unwrap())
                .map_err(|_| StoreError::InvalidProposal)?;
            before.revision = after.revision + 1;
            write_entry(&tx, &before, after.revision)?;
        }
        let created: Vec<&ProposalChange> = r
            .changes
            .iter()
            .filter(|c| c.kind == "entity" && c.before_json.is_none())
            .collect();
        for c in &created {
            tx.execute(
                "DELETE FROM entity_field_refs WHERE owner_id=?1",
                [&c.object_id],
            )?;
        }
        for c in &created {
            let referenced:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM relations WHERE from_id=?1 OR to_id=?1 OR source_id=?1 UNION ALL SELECT 1 FROM entity_field_refs WHERE target_id=?1 UNION ALL SELECT 1 FROM event_participants WHERE entity_id=?1 UNION ALL SELECT 1 FROM world_events WHERE place_id=?1 OR source_id=?1 UNION ALL SELECT 1 FROM event_order WHERE before_id=?1 OR after_id=?1 UNION ALL SELECT 1 FROM text_entity_refs WHERE entity_id=?1 UNION ALL SELECT 1 FROM assets WHERE owner_id=?1)",[&c.object_id],|r|r.get(0))?;
            if referenced {
                return Err(StoreError::Referenced);
            }
            tx.execute(
                "DELETE FROM search_documents WHERE object_id=?1",
                [&c.object_id],
            )?;
            tx.execute("DELETE FROM entries WHERE id=?1", [&c.object_id])?;
        }
        tx.execute(
            "UPDATE proposal_batches SET reverted=1 WHERE id=?1",
            [batch],
        )?;
        tx.execute(
            "UPDATE writing_jobs SET state='reverted' WHERE generation_id=?1",
            [&r.generation_id],
        )?;
        tx.commit()?;
        self.proposal_receipt(batch)
    }
    pub fn proposal_for_job(&self, job: &str) -> Result<Option<ProposalReceipt>> {
        let batch:Option<String>=self.conn.query_row("SELECT b.id FROM proposal_batches b JOIN writing_jobs j ON j.generation_id=b.generation_id WHERE j.id=?1 ORDER BY b.rowid DESC LIMIT 1",[job],|r|r.get(0)).optional()?;
        batch.map(|b| self.proposal_receipt(&b)).transpose()
    }
}
