use super::*;
impl Store {
    pub fn entity(&self, id: &str) -> Result<Entity> {
        read_entity(&self.conn, id)
    }
    pub fn create_entity(&mut self, world: &str, kind: &str, title: &str) -> Result<Entity> {
        self.create_entity_with_status(world, kind, title, "draft")
    }
    pub(crate) fn create_entity_with_status(
        &mut self,
        world: &str,
        kind: &str,
        title: &str,
        status: &str,
    ) -> Result<Entity> {
        let entity = Entity {
            id: id(),
            world_id: world.into(),
            continuity_id: format!("continuity:{world}"),
            kind: canonical_kind(kind).into(),
            title: title.into(),
            body: String::new(),
            summary: String::new(),
            aliases: Vec::new(),
            tags: Vec::new(),
            fields_json: "{}".into(),
            template_version: 1,
            revision: 0,
            canon_status: status.into(),
            fact_kind: "fact".into(),
            author_secret: false,
            trashed: false,
        };
        if !validate_entity(&entity) {
            return Err(StoreError::Invalid);
        }
        let tx = self.conn.transaction()?;
        tx.execute("INSERT INTO entries(id,world_id,continuity_id,kind,title,canon_status) VALUES(?1,?2,?3,?4,?5,?6)",params![entity.id,world,entity.continuity_id,entity.kind,title,status])?;
        if entity.kind == "event" {
            tx.execute(
                "INSERT INTO world_events(entity_id,world_id,continuity_id) VALUES(?1,?2,?3)",
                params![entity.id, world, entity.continuity_id],
            )?;
        }
        index_entity(&tx, &entity)?;
        snapshot(&tx, &entity)?;
        tx.commit()?;
        Ok(entity)
    }
    pub fn save_entity(&mut self, entity: Entity) -> Result<Entity> {
        self.save_entity_and_event(entity, None)
    }
    fn save_entity_and_event(
        &mut self,
        mut entity: Entity,
        event: Option<WorldEvent>,
    ) -> Result<Entity> {
        if !validate_entity(&entity) || entity.trashed {
            return Err(StoreError::Invalid);
        }
        let old = self.entity(&entity.id)?;
        if old.trashed
            || old.world_id != entity.world_id
            || old.continuity_id != entity.continuity_id
            || old.kind != entity.kind
        {
            return Err(StoreError::Invalid);
        }
        if old.revision != entity.revision {
            return Err(StoreError::Conflict);
        }
        let tx = self.conn.transaction()?;
        let changed=tx.execute("UPDATE entries SET title=?1,body=?2,summary=?3,aliases_json=?4,tags_json=?5,fields_json=?6,template_version=?7,canon_status=?8,fact_kind=?9,author_secret=?10,revision=revision+1 WHERE id=?11 AND revision=?12 AND trashed=0",params![entity.title,entity.body,entity.summary,serde_json::to_string(&entity.aliases).map_err(|_|StoreError::Invalid)?,serde_json::to_string(&entity.tags).map_err(|_|StoreError::Invalid)?,entity.fields_json,entity.template_version,entity.canon_status,entity.fact_kind,entity.author_secret,entity.id,entity.revision])?;
        if changed != 1 {
            return Err(StoreError::Conflict);
        }
        entity.revision += 1;
        index_entity(&tx, &entity)?;
        if let Some(event) = event {
            events::write_event(&tx, &event)?;
        }
        snapshot(&tx, &entity)?;
        tx.commit()?;
        Ok(entity)
    }
    pub fn entity_page(
        &self,
        world: &str,
        author: bool,
        trash: bool,
        after: &str,
    ) -> Result<Vec<Entity>> {
        let sql = format!(
            "SELECT {} FROM entries WHERE world_id=?1 AND trashed=?2 AND (?3 OR (canon_status='approved' AND author_secret=0)) AND rowid>coalesce((SELECT rowid FROM entries WHERE id=?4 AND world_id=?1),0) ORDER BY rowid LIMIT 50",
            preview_columns()
        );
        Ok(self
            .conn
            .prepare(&sql)?
            .query_map(params![world, trash, author, after], entity_row)?
            .collect::<rusqlite::Result<_>>()?)
    }
    pub fn trash_entity(&mut self, id: &str, revision: i64, trash: bool) -> Result<Entity> {
        let mut entity = self.entity(id)?;
        if entity.revision != revision {
            return Err(StoreError::Conflict);
        }
        if entity.trashed == trash {
            return Ok(entity);
        }
        if trash {
            let referenced:bool=self.conn.query_row("SELECT EXISTS(SELECT 1 FROM temporal_assertions a JOIN world_branches b ON b.id=a.branch_id WHERE b.frozen=0 AND(a.subject_id=?1 OR a.object_id=?1 OR a.source_id=?1) UNION ALL SELECT 1 FROM world_dates d JOIN world_branches b ON b.id=d.branch_id WHERE b.frozen=0 AND d.event_id=?1 UNION ALL SELECT 1 FROM map_markers WHERE entity_id=?1)",[id],|r|r.get(0))?;
            if referenced {
                return Err(StoreError::Referenced);
            }
            let referenced:bool=self.conn.query_row("SELECT EXISTS(SELECT 1 FROM relations WHERE from_id=?1 OR to_id=?1 OR source_id=?1 UNION ALL SELECT 1 FROM entity_field_refs WHERE target_id=?1 UNION ALL SELECT 1 FROM event_participants WHERE entity_id=?1 UNION ALL SELECT 1 FROM world_events WHERE place_id=?1 OR source_id=?1 UNION ALL SELECT 1 FROM event_order WHERE before_id=?1 OR after_id=?1 UNION ALL SELECT 1 FROM text_entity_refs WHERE entity_id=?1)",[id],|r|r.get(0))?;
            if referenced {
                return Err(StoreError::Referenced);
            }
        }
        let tx = self.conn.transaction()?;
        if tx.execute(
            "UPDATE entries SET trashed=?1,revision=revision+1 WHERE id=?2 AND revision=?3",
            params![trash, id, revision],
        )? != 1
        {
            return Err(StoreError::Conflict);
        }
        entity.trashed = trash;
        entity.revision += 1;
        snapshot(&tx, &entity)?;
        tx.commit()?;
        Ok(entity)
    }
    pub fn entity_revisions(&self, id: &str, before: i64) -> Result<Vec<Revision>> {
        Ok(self.conn.prepare("SELECT revision,saved_ms,json_extract(snapshot_json,'$.title') FROM entity_revisions WHERE entity_id=?1 AND (?2<0 OR revision<?2) ORDER BY revision DESC LIMIT 50")?.query_map(params![id,before],|r|Ok(Revision{revision:r.get(0)?,saved_ms:r.get(1)?,title:r.get(2)?}))?.collect::<rusqlite::Result<_>>()?)
    }
    pub fn restore_entity_revision(
        &mut self,
        id: &str,
        base_revision: i64,
        revision: i64,
    ) -> Result<Entity> {
        let raw: String = self
            .conn
            .query_row(
                "SELECT snapshot_json FROM entity_revisions WHERE entity_id=?1 AND revision=?2",
                params![id, revision],
                |r| r.get(0),
            )
            .optional()?
            .ok_or(StoreError::NotFound)?;
        let mut entity: Entity = serde_json::from_str(&raw).map_err(|_| StoreError::Invalid)?;
        let value: serde_json::Value =
            serde_json::from_str(&raw).map_err(|_| StoreError::Invalid)?;
        let event = value
            .get("event")
            .map(|v| serde_json::from_value(v.clone()))
            .transpose()
            .map_err(|_| StoreError::Invalid)?;
        entity.id = id.into();
        entity.revision = base_revision;
        entity.trashed = false;
        self.save_entity_and_event(entity, event)
    }
    pub fn backlinks(&self, id: &str, author: bool, after: &str) -> Result<Vec<Entity>> {
        let entity = self.entity(id)?;
        let sql = format!(
            "SELECT {} FROM entries WHERE world_id=?1 AND continuity_id=?2 AND trashed=0 AND (?3 OR (canon_status='approved' AND author_secret=0)) AND rowid>coalesce((SELECT rowid FROM entries WHERE id=?5 AND world_id=?1),0) AND id IN (SELECT owner_id FROM entity_field_refs WHERE target_id=?4 UNION SELECT event_id FROM event_participants WHERE entity_id=?4 UNION SELECT entity_id FROM world_events WHERE place_id=?4 OR source_id=?4 UNION SELECT after_id FROM event_order WHERE before_id=?4) ORDER BY rowid LIMIT 50",
            preview_columns()
        );
        Ok(self
            .conn
            .prepare(&sql)?
            .query_map(
                params![entity.world_id, entity.continuity_id, author, id, after],
                entity_row,
            )?
            .collect::<rusqlite::Result<_>>()?)
    }
}
