use super::*;
use lingchuang_text::nfc;
use lingchuang_world::{canonical_kind, templates, validate_entity, validate_event};
mod entities;
mod proposals;
pub use proposals::{ProposalChange, ProposalReceipt};
mod events;
pub(crate) mod relations;
mod search;
mod validation;
pub(super) use validation::validate_restored;
#[cfg(test)]
mod tests;

const COLUMNS: &str = "id,world_id,continuity_id,kind,title,body,summary,aliases_json,tags_json,fields_json,template_version,revision,canon_status,fact_kind,author_secret,trashed";
fn entity_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Entity> {
    let json = |index| -> rusqlite::Result<Vec<String>> {
        let raw: String = r.get(index)?;
        serde_json::from_str(&raw).map_err(|e| {
            rusqlite::Error::FromSqlConversionFailure(
                index,
                rusqlite::types::Type::Text,
                Box::new(e),
            )
        })
    };
    Ok(Entity {
        id: r.get(0)?,
        world_id: r.get(1)?,
        continuity_id: r.get(2)?,
        kind: r.get(3)?,
        title: r.get(4)?,
        body: r.get(5)?,
        summary: r.get(6)?,
        aliases: json(7)?,
        tags: json(8)?,
        fields_json: r.get(9)?,
        template_version: r.get(10)?,
        revision: r.get(11)?,
        canon_status: r.get(12)?,
        fact_kind: r.get(13)?,
        author_secret: r.get(14)?,
        trashed: r.get(15)?,
    })
}
pub(crate) fn read_entity(conn: &Connection, id: &str) -> Result<Entity> {
    conn.query_row(
        &format!("SELECT {COLUMNS} FROM entries WHERE id=?1"),
        [id],
        entity_row,
    )
    .optional()?
    .ok_or(StoreError::NotFound)
}
fn preview_columns() -> String {
    COLUMNS
        .replace(",body,", ",substr(body,1,160),")
        .replace(",fields_json,", ",'{}',")
}
fn check_link(conn: &Connection, id: &str, world: &str, continuity: &str) -> Result<()> {
    let exists:bool=conn.query_row("SELECT EXISTS(SELECT 1 FROM entries WHERE id=?1 AND world_id=?2 AND continuity_id=?3 AND trashed=0)",params![id,world,continuity],|r|r.get(0))?;
    if exists {
        Ok(())
    } else {
        Err(StoreError::Invalid)
    }
}
fn optional_link(conn: &Connection, id: &str, world: &str, continuity: &str) -> Result<()> {
    if id.is_empty() {
        Ok(())
    } else {
        check_link(conn, id, world, continuity)
    }
}
pub(crate) fn optional_id(id: &str) -> Option<&str> {
    if id.is_empty() { None } else { Some(id) }
}
fn snapshot(tx: &Transaction<'_>, e: &Entity) -> Result<()> {
    let mut value = serde_json::to_value(e).map_err(|_| StoreError::Invalid)?;
    if e.kind == "event" {
        value["event"] = serde_json::to_value(events::read_event(tx, &e.id)?)
            .map_err(|_| StoreError::Invalid)?;
    }
    tx.execute(
        "INSERT INTO entity_revisions VALUES(?1,?2,?3,?4)",
        params![
            e.id,
            e.revision,
            now_ms(),
            serde_json::to_string(&value).map_err(|_| StoreError::Invalid)?
        ],
    )?;
    Ok(())
}
fn index_entity(tx: &Transaction<'_>, e: &Entity) -> Result<()> {
    let extra = format!(
        "{}\n{}\n{}\n{}",
        e.summary,
        e.aliases.join("\n"),
        e.tags.join("\n"),
        e.fields_json
    );
    super::search::index_document_with_extra(
        tx,
        &e.id,
        "entity",
        &e.world_id,
        &e.title,
        &e.body,
        &extra,
    )?;
    tx.execute("DELETE FROM entity_names WHERE entity_id=?1", [&e.id])?;
    for name in std::iter::once(&e.title).chain(e.aliases.iter()) {
        tx.execute(
            "INSERT OR IGNORE INTO entity_names VALUES(?1,?2,?3,?4)",
            params![e.id, e.world_id, name, nfc(name)],
        )?;
    }
    tx.execute("DELETE FROM entity_field_refs WHERE owner_id=?1", [&e.id])?;
    let fields: serde_json::Value =
        serde_json::from_str(&e.fields_json).map_err(|_| StoreError::Invalid)?;
    if let Some(template) = templates().into_iter().find(|t| t.kind == e.kind) {
        for field in template
            .fields
            .into_iter()
            .filter(|f| f.value_type == "entity")
        {
            if let Some(target) = fields.get(&field.key).and_then(|v| v.as_str()) {
                check_link(tx, target, &e.world_id, &e.continuity_id)?;
                tx.execute(
                    "INSERT INTO entity_field_refs VALUES(?1,?2,?3)",
                    params![e.id, field.key, target],
                )?;
            }
        }
    }
    Ok(())
}
pub(super) fn initialize_world(tx: &Transaction<'_>, world: &str) -> Result<()> {
    tx.execute(
        "INSERT OR IGNORE INTO continuities VALUES(?1,?2,'主线')",
        params![format!("continuity:{world}"), world],
    )?;
    // Older migration stages have not created the atlas tables yet.
    if tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name='world_branches')",
        [],
        |r| r.get::<_, bool>(0),
    )? {
        tx.execute(
            "INSERT OR IGNORE INTO world_branches VALUES(?1,?2,'主线',NULL,0,?3)",
            params![format!("continuity:{world}"), world, now_ms()],
        )?;
    }
    for (code, label, inverse, directed) in [
        ("related", "关联", "关联", false),
        ("member", "隶属", "成员", true),
    ] {
        tx.execute(
            "INSERT OR IGNORE INTO relation_types VALUES(?1,?2,?3,?4,?5)",
            params![format!("{world}:{code}"), world, label, inverse, directed],
        )?;
    }
    Ok(())
}
pub(super) fn initialize_migrated(tx: &Transaction<'_>) -> Result<()> {
    let worlds: Vec<String> = tx
        .prepare("SELECT id FROM worlds")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for world in worlds {
        initialize_world(tx, &world)?;
    }
    let ids: Vec<String> = tx
        .prepare("SELECT id FROM entries ORDER BY rowid")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for id in ids {
        let mut e = read_entity(tx, &id)?;
        let kind = canonical_kind(&e.kind).to_string();
        if templates().iter().any(|t| t.kind == kind) {
            e.kind = kind;
        } else {
            e.summary = format!("原分类：{}", e.kind);
            e.kind = "note".into();
        }
        tx.execute(
            "UPDATE entries SET kind=?1,summary=?2 WHERE id=?3",
            params![e.kind, e.summary, e.id],
        )?;
        if e.kind == "event" {
            tx.execute(
                "INSERT INTO world_events(entity_id,world_id,continuity_id) VALUES(?1,?2,?3)",
                params![e.id, e.world_id, e.continuity_id],
            )?;
        }
        index_entity(tx, &e)?;
        snapshot(tx, &e)?;
    }
    Ok(())
}
