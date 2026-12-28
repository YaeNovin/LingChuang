use super::*;
/// Backups may have valid SQLite foreign keys yet cross world boundaries.
/// Validate semantic references on the staged database before replacing live data.
pub(crate) fn validate_restored(conn: &Connection) -> Result<()> {
    let incomplete:bool=conn.query_row("SELECT EXISTS(SELECT 1 FROM chapters c LEFT JOIN books b ON b.id=c.book_id WHERE b.id IS NULL OR b.project_id<>c.project_id UNION ALL SELECT 1 FROM entries e WHERE (e.kind='event')<>EXISTS(SELECT 1 FROM world_events v WHERE v.entity_id=e.id))",[],|r|r.get(0))?;
    if incomplete {
        return Err(StoreError::WrongDatabase);
    }
    let mut ids = conn.prepare("SELECT id FROM entries")?;
    for id in ids.query_map([], |r| r.get::<_, String>(0))? {
        let e = read_entity(conn, &id?)?;
        if !validate_entity(&e) {
            return Err(StoreError::WrongDatabase);
        }
        let continuity: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM continuities WHERE id=?1 AND world_id=?2)",
            params![e.continuity_id, e.world_id],
            |r| r.get(0),
        )?;
        if !continuity {
            return Err(StoreError::WrongDatabase);
        }
        let fields: serde_json::Value =
            serde_json::from_str(&e.fields_json).map_err(|_| StoreError::WrongDatabase)?;
        let template = templates()
            .into_iter()
            .find(|t| t.kind == e.kind)
            .ok_or(StoreError::WrongDatabase)?;
        for field in template
            .fields
            .into_iter()
            .filter(|f| f.value_type == "entity")
        {
            if let Some(id) = fields.get(&field.key).and_then(|v| v.as_str()) {
                check_link(conn, id, &e.world_id, &e.continuity_id)?;
            }
        }
    }
    let mut relations = conn.prepare(
        "SELECT world_id,continuity_id,from_id,to_id,coalesce(source_id,'') FROM relations",
    )?;
    for row in relations.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, String>(4)?,
        ))
    })? {
        let (world, continuity, from, to, source) = row?;
        check_link(conn, &from, &world, &continuity)?;
        check_link(conn, &to, &world, &continuity)?;
        optional_link(conn, &source, &world, &continuity)?;
    }
    for id in conn
        .prepare("SELECT entity_id FROM world_events")?
        .query_map([], |r| r.get::<_, String>(0))?
    {
        let event = events::read_event(conn, &id?)?;
        let e = read_entity(conn, &event.entity_id)?;
        if !validate_event(&event)
            || e.kind != "event"
            || e.world_id != event.world_id
            || e.continuity_id != event.continuity_id
        {
            return Err(StoreError::WrongDatabase);
        }
        optional_link(conn, &event.place_id, &e.world_id, &e.continuity_id)?;
        optional_link(conn, &event.source_id, &e.world_id, &e.continuity_id)?;
        if !event.place_id.is_empty() && read_entity(conn, &event.place_id)?.kind != "place" {
            return Err(StoreError::WrongDatabase);
        }
        for id in event.participants.iter().chain(&event.predecessors) {
            check_link(conn, id, &e.world_id, &e.continuity_id)?;
        }
    }
    // Linear topological traversal detects cycles without recursive SQL paths.
    let mut edges = std::collections::HashMap::<String, Vec<String>>::new();
    let mut degrees = std::collections::HashMap::<String, usize>::new();
    for row in conn
        .prepare("SELECT before_id,after_id FROM event_order")?
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
    {
        let (before, after) = row?;
        degrees.entry(before.clone()).or_default();
        *degrees.entry(after.clone()).or_default() += 1;
        edges.entry(before).or_default().push(after);
    }
    let mut queue: std::collections::VecDeque<String> = degrees
        .iter()
        .filter(|(_, count)| **count == 0)
        .map(|(id, _)| id.clone())
        .collect();
    let mut visited = 0;
    while let Some(id) = queue.pop_front() {
        visited += 1;
        if let Some(next) = edges.get(&id) {
            for id in next {
                let count = degrees.get_mut(id).ok_or(StoreError::WrongDatabase)?;
                *count -= 1;
                if *count == 0 {
                    queue.push_back(id.clone());
                }
            }
        }
    }
    if visited != degrees.len() {
        return Err(StoreError::Cycle);
    }
    Ok(())
}
