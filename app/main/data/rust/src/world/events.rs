use super::*;
pub(super) fn read_event(conn: &Connection, id: &str) -> Result<WorldEvent> {
    let mut event=conn.query_row("SELECT v.entity_id,v.world_id,v.continuity_id,e.title,v.date_label,v.precision,v.chronology,coalesce(v.place_id,''),coalesce(v.source_id,'') FROM world_events v JOIN entries e ON e.id=v.entity_id WHERE v.entity_id=?1",[id],|r|Ok(WorldEvent{entity_id:r.get(0)?,world_id:r.get(1)?,continuity_id:r.get(2)?,title:r.get(3)?,date_label:r.get(4)?,precision:r.get(5)?,chronology:r.get(6)?,place_id:r.get(7)?,source_id:r.get(8)?,participants:Vec::new(),predecessors:Vec::new()})).optional()?.ok_or(StoreError::NotFound)?;
    event.participants = conn
        .prepare("SELECT entity_id FROM event_participants WHERE event_id=?1 ORDER BY entity_id")?
        .query_map([id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    event.predecessors = conn
        .prepare("SELECT before_id FROM event_order WHERE after_id=?1 ORDER BY before_id")?
        .query_map([id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(event)
}
pub(super) fn write_event(tx: &Transaction<'_>, event: &WorldEvent) -> Result<()> {
    if !validate_event(event) {
        return Err(StoreError::Invalid);
    }
    let entity = read_entity(tx, &event.entity_id)?;
    if entity.kind != "event"
        || entity.trashed
        || entity.world_id != event.world_id
        || entity.continuity_id != event.continuity_id
    {
        return Err(StoreError::Invalid);
    }
    optional_link(tx, &event.place_id, &entity.world_id, &entity.continuity_id)?;
    if !event.place_id.is_empty() && read_entity(tx, &event.place_id)?.kind != "place" {
        return Err(StoreError::Invalid);
    }
    optional_link(
        tx,
        &event.source_id,
        &entity.world_id,
        &entity.continuity_id,
    )?;
    tx.execute("UPDATE world_events SET date_label=?1,precision=?2,chronology=?3,place_id=?4,source_id=?5 WHERE entity_id=?6",params![event.date_label,event.precision,event.chronology,optional_id(&event.place_id),optional_id(&event.source_id),entity.id])?;
    tx.execute(
        "DELETE FROM event_participants WHERE event_id=?1",
        [&entity.id],
    )?;
    for participant in &event.participants {
        check_link(tx, participant, &entity.world_id, &entity.continuity_id)?;
        tx.execute(
            "INSERT OR IGNORE INTO event_participants VALUES(?1,?2)",
            params![entity.id, participant],
        )?;
    }
    tx.execute("DELETE FROM event_order WHERE after_id=?1", [&entity.id])?;
    for predecessor in &event.predecessors {
        let before = read_event(tx, predecessor)?;
        if before.world_id != entity.world_id || before.continuity_id != entity.continuity_id {
            return Err(StoreError::Invalid);
        }
        check_link(tx, predecessor, &entity.world_id, &entity.continuity_id)?;
        let cycle:bool=tx.query_row("WITH RECURSIVE reachable(id) AS (SELECT after_id FROM event_order WHERE before_id=?1 UNION SELECT o.after_id FROM event_order o JOIN reachable r ON o.before_id=r.id) SELECT EXISTS(SELECT 1 FROM reachable WHERE id=?2)",params![entity.id,predecessor],|r|r.get(0))?;
        if predecessor == &entity.id || cycle {
            return Err(StoreError::Cycle);
        }
        tx.execute(
            "INSERT OR IGNORE INTO event_order VALUES(?1,?2)",
            params![predecessor, entity.id],
        )?;
    }
    Ok(())
}
impl Store {
    pub fn world_event(&self, id: &str) -> Result<WorldEvent> {
        read_event(&self.conn, id)
    }
    pub fn save_world_event(&mut self, event: WorldEvent, revision: i64) -> Result<WorldEvent> {
        let mut entity = self.entity(&event.entity_id)?;
        if entity.revision != revision {
            return Err(StoreError::Conflict);
        }
        let tx = self.conn.transaction()?;
        write_event(&tx, &event)?;
        if tx.execute(
            "UPDATE entries SET revision=revision+1 WHERE id=?1 AND revision=?2",
            params![entity.id, revision],
        )? != 1
        {
            return Err(StoreError::Conflict);
        }
        entity.revision += 1;
        snapshot(&tx, &entity)?;
        tx.commit()?;
        self.world_event(&entity.id)
    }
    pub fn timeline(&self, world: &str, author: bool, after: &str) -> Result<Vec<WorldEvent>> {
        let ids:Vec<String>=self.conn.prepare("SELECT v.entity_id FROM world_events v JOIN entries e ON e.id=v.entity_id WHERE v.world_id=?1 AND e.trashed=0 AND (?2 OR (e.canon_status='approved' AND e.author_secret=0)) AND (?3='' OR (v.chronology IS NULL,coalesce(v.chronology,0),v.entity_id)>(SELECT chronology IS NULL,coalesce(chronology,0),entity_id FROM world_events WHERE entity_id=?3 AND world_id=?1)) ORDER BY v.chronology IS NULL,coalesce(v.chronology,0),v.entity_id LIMIT 50")?.query_map(params![world,author,after],|r|r.get(0))?.collect::<rusqlite::Result<_>>()?;
        let mut result = Vec::new();
        for id in ids {
            let mut event = read_event(&self.conn, &id)?;
            if !author {
                let public = |id: &str| -> Result<bool> {
                    if id.is_empty() {
                        return Ok(true);
                    }
                    let e = read_entity(&self.conn, id)?;
                    Ok(!e.trashed && !e.author_secret && e.canon_status == "approved")
                };
                if !public(&event.place_id)? {
                    event.place_id.clear();
                }
                if !public(&event.source_id)? {
                    event.source_id.clear();
                }
                event.participants = event
                    .participants
                    .into_iter()
                    .filter_map(|id| match public(&id) {
                        Ok(true) => Some(Ok(id)),
                        Ok(false) => None,
                        Err(e) => Some(Err(e)),
                    })
                    .collect::<Result<_>>()?;
                event.predecessors = event
                    .predecessors
                    .into_iter()
                    .filter_map(|id| match public(&id) {
                        Ok(true) => Some(Ok(id)),
                        Ok(false) => None,
                        Err(e) => Some(Err(e)),
                    })
                    .collect::<Result<_>>()?;
            }
            result.push(event);
        }
        Ok(result)
    }
}
