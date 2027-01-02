//! Bounded world views over the existing SQLite truth. No second database.
use crate::*;
use lingchuang_world::atlas::{Assertion, Calendar, Issue, Span, Viewport};
use serde_json::{Value, json};
mod api;
mod branches;
mod checks;
mod maps;
mod references;
mod time;
pub use api::Request;
#[cfg(test)]
mod tests;
const PAGE: usize = 50;
fn encode<T: Serialize>(v: &T) -> Result<String> {
    serde_json::to_string(v).map_err(|_| StoreError::Invalid)
}
fn decode<T: for<'de> Deserialize<'de>>(raw: &str) -> Result<T> {
    serde_json::from_str(raw).map_err(|_| StoreError::Invalid)
}
fn branch(conn: &Connection, world: &str, id: &str) -> Result<bool> {
    conn.query_row(
        "SELECT frozen FROM world_branches WHERE id=?1 AND world_id=?2",
        params![id, world],
        |r| r.get(0),
    )
    .optional()?
    .ok_or(StoreError::NotFound)
}
fn entity(conn: &Connection, world: &str, b: &str, id: &str, author: bool) -> Result<Entity> {
    let e: Entity = if branch(conn, world, b)? {
        decode(
            &conn
                .query_row(
                    "SELECT json FROM branch_entries WHERE branch_id=?1 AND entity_id=?2",
                    params![b, id],
                    |r| r.get::<_, String>(0),
                )
                .optional()?
                .ok_or(StoreError::NotFound)?,
        )?
    } else {
        crate::world::read_entity(conn, id)?
    };
    if e.world_id != world
        || (!branch(conn, world, b)? && e.continuity_id != b)
        || e.trashed
        || (!author && (e.author_secret || e.canon_status != "approved"))
    {
        return Err(StoreError::NotFound);
    }
    Ok(e)
}
fn visible_sql(frozen: bool, alias: &str, id: &str) -> String {
    if frozen {
        format!(
            "EXISTS(SELECT 1 FROM branch_entries {alias} WHERE {alias}.branch_id=:branch AND {alias}.entity_id={id} AND json_extract({alias}.json,'$.trashed')=0 AND (:author OR (json_extract({alias}.json,'$.canon_status')='approved' AND json_extract({alias}.json,'$.author_secret')=0)))"
        )
    } else {
        format!(
            "EXISTS(SELECT 1 FROM entries {alias} WHERE {alias}.continuity_id=:branch AND {alias}.id={id} AND {alias}.trashed=0 AND (:author OR ({alias}.canon_status='approved' AND {alias}.author_secret=0)))"
        )
    }
}
// List and graph reads never load entity bodies or fields.
fn entity_summary(
    conn: &Connection,
    world: &str,
    b: &str,
    id: &str,
    author: bool,
) -> Result<(String, String, i64)> {
    let frozen = branch(conn, world, b)?;
    let sql = if frozen {
        "SELECT json_extract(json,'$.title'),json_extract(json,'$.kind'),json_extract(json,'$.revision') FROM branch_entries WHERE branch_id=?1 AND entity_id=?2 AND json_extract(json,'$.trashed')=0 AND (?3 OR(json_extract(json,'$.canon_status')='approved' AND json_extract(json,'$.author_secret')=0))"
    } else {
        "SELECT title,kind,revision FROM entries WHERE continuity_id=?1 AND id=?2 AND trashed=0 AND (?3 OR(canon_status='approved' AND author_secret=0))"
    };
    conn.query_row(sql, params![b, id, author], |r| {
        Ok((r.get(0)?, r.get(1)?, r.get(2)?))
    })
    .optional()?
    .ok_or(StoreError::NotFound)
}
fn check_span(conn: &Connection, world: &str, span: &Span) -> Result<()> {
    if !span.valid() {
        return Err(StoreError::Invalid);
    }
    if !span.calendar_id.is_empty() {
        let c = calendar(conn, world, &span.calendar_id)?;
        if span.end.is_some_and(|e| c.date(e - 1).is_none()) {
            return Err(StoreError::Invalid);
        }
    }
    Ok(())
}
fn calendar(conn: &Connection, world: &str, id: &str) -> Result<Calendar> {
    decode(
        &conn
            .query_row(
                "SELECT json FROM world_calendars WHERE id=?1 AND world_id=?2",
                params![id, world],
                |r| r.get::<_, String>(0),
            )
            .optional()?
            .ok_or(StoreError::NotFound)?,
    )
}
fn span_label(conn: &Connection, world: &str, s: &Span) -> Result<String> {
    if s.precision == "unknown" {
        return Ok("时间未知".into());
    }
    let c = calendar(conn, world, &s.calendar_id)?;
    let start = c
        .date(s.start.ok_or(StoreError::Invalid)?)
        .ok_or(StoreError::Invalid)?;
    let end = c
        .date(s.end.ok_or(StoreError::Invalid)? - 1)
        .ok_or(StoreError::Invalid)?;
    Ok(format!(
        "{} · {} {}-{}-{} 至 {}-{}-{}{}",
        c.title,
        c.era,
        start.year,
        start.month,
        start.day,
        end.year,
        end.month,
        end.day,
        if s.precision == "approximate" {
            "（约略）"
        } else {
            ""
        }
    ))
}
fn span_dates(
    conn: &Connection,
    world: &str,
    s: &Span,
) -> Result<(
    Option<lingchuang_world::atlas::Date>,
    Option<lingchuang_world::atlas::Date>,
)> {
    if s.precision == "unknown" {
        return Ok((None, None));
    }
    let c = calendar(conn, world, &s.calendar_id)?;
    Ok((
        s.start.and_then(|d| c.date(d)),
        s.end.and_then(|d| c.date(d - 1)),
    ))
}
impl Store {
    pub fn atlas_entities(&self, world: &str, b: &str, author: bool, after: &str) -> Result<Value> {
        let frozen = branch(&self.conn, world, b)?;
        let sql = if frozen {
            "SELECT entity_id,json_extract(json,'$.title'),json_extract(json,'$.kind'),json_extract(json,'$.revision') FROM branch_entries WHERE branch_id=?1 AND entity_id>?2 AND json_extract(json,'$.trashed')=0 AND (?3 OR(json_extract(json,'$.canon_status')='approved' AND json_extract(json,'$.author_secret')=0)) ORDER BY entity_id LIMIT 51"
        } else {
            "SELECT id,title,kind,revision FROM entries WHERE continuity_id=?1 AND id>?2 AND trashed=0 AND (?3 OR(canon_status='approved' AND author_secret=0)) ORDER BY id LIMIT 51"
        };
        let mut rows=self.conn.prepare(sql)?.query_map(params![b,after,author],|r|Ok(json!({"id":r.get::<_,String>(0)?,"title":r.get::<_,String>(1)?,"kind":r.get::<_,String>(2)?,"revision":r.get::<_,i64>(3)?})))?.collect::<rusqlite::Result<Vec<_>>>()?;
        let more = rows.len() > PAGE;
        rows.truncate(PAGE);
        Ok(
            json!({"next":rows.last().and_then(|v|v["id"].as_str()).unwrap_or(""),"items":rows,"has_more":more}),
        )
    }
    pub fn atlas_overview(&self, world: &str) -> Result<Value> {
        if !self.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM worlds WHERE id=?1)",
            [world],
            |r| r.get::<_, bool>(0),
        )? {
            return Err(StoreError::NotFound);
        }
        let calendars = self
            .conn
            .prepare("SELECT json FROM world_calendars WHERE world_id=?1 ORDER BY id LIMIT 32")?
            .query_map([world], |r| r.get::<_, String>(0))?
            .map(|r| decode::<Value>(&r?))
            .collect::<Result<Vec<_>>>()?;
        let branches=self.conn.prepare("SELECT id,title,coalesce(parent_id,''),frozen,created_ms FROM world_branches WHERE world_id=?1 ORDER BY frozen,id LIMIT 17")?.query_map([world],|r|Ok(json!({"id":r.get::<_,String>(0)?,"title":r.get::<_,String>(1)?,"parent_id":r.get::<_,String>(2)?,"frozen":r.get::<_,bool>(3)?,"created_ms":r.get::<_,i64>(4)?})))?.collect::<rusqlite::Result<Vec<_>>>()?;
        let maps=self.conn.prepare("SELECT id,title,width,height,revision FROM world_maps WHERE world_id=?1 ORDER BY id LIMIT 32")?.query_map([world],|r|Ok(json!({"id":r.get::<_,String>(0)?,"title":r.get::<_,String>(1)?,"width":r.get::<_,i64>(2)?,"height":r.get::<_,i64>(3)?,"revision":r.get::<_,i64>(4)?})))?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(json!({"calendars":calendars,"branches":branches,"maps":maps}))
    }
    pub fn atlas_entity(&self, world: &str, b: &str, id: &str, author: bool) -> Result<Value> {
        let e = entity(&self.conn, world, b, id, author)?;
        let prefix = |s: &str, max: usize| {
            lingchuang_context::snapshot_prefix(&s.as_bytes()[..s.len().min(max)], s.len())
                .map_err(|_| StoreError::Invalid)
        };
        // Preserve complete graphemes, including when a byte-budget ends inside UTF-8.
        Ok(
            json!({"id":e.id,"title":e.title,"kind":e.kind,"summary":prefix(&e.summary,2048)?,"body":prefix(&e.body,8192)?,"revision":e.revision,"fact_kind":e.fact_kind,"canon_status":e.canon_status,"author_secret":e.author_secret,"frozen":branch(&self.conn,world,b)?}),
        )
    }
}
pub(crate) fn validate_restored(conn: &Connection) -> Result<()> {
    for row in conn
        .prepare("SELECT id,world_id,json FROM world_calendars")?
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?
    {
        let (id, world, raw) = row?;
        let c: Calendar = decode(&raw)?;
        if c.id != id || c.world_id != world || !c.valid() {
            return Err(StoreError::WrongDatabase);
        }
    }
    let bad:bool=conn.query_row("SELECT EXISTS(SELECT 1 FROM world_branches b LEFT JOIN continuities c ON c.id=b.id LEFT JOIN world_branches p ON p.id=b.parent_id WHERE (b.frozen=0 AND (b.parent_id IS NOT NULL OR c.id IS NULL OR c.world_id<>b.world_id)) OR (b.frozen=1 AND(b.parent_id IS NULL OR p.world_id<>b.world_id)) UNION ALL SELECT 1 FROM world_branches GROUP BY world_id HAVING count(*)>17 UNION ALL SELECT 1 FROM world_calendars GROUP BY world_id HAVING count(*)>32 UNION ALL SELECT 1 FROM map_layers WHERE length(CAST(title AS BLOB))>1024 UNION ALL SELECT 1 FROM map_markers p JOIN map_layers l ON l.id=p.layer_id JOIN world_maps m ON m.id=p.map_id JOIN entries e ON e.id=p.entity_id WHERE l.map_id<>p.map_id OR m.world_id<>e.world_id OR p.x IS NULL OR p.y IS NULL OR p.x<0 OR p.x>1 OR p.y<0 OR p.y>1)",[],|r|r.get(0))?;
    if bad {
        return Err(StoreError::WrongDatabase);
    }
    for row in conn
        .prepare("SELECT id,world_id,parent_id FROM world_branches")?
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<String>>(2)?,
            ))
        })?
    {
        let (id, world, mut p) = row?;
        let mut seen = std::collections::HashSet::from([id]);
        while let Some(parent) = p {
            if !seen.insert(parent.clone()) || seen.len() > 17 {
                return Err(StoreError::WrongDatabase);
            }
            branch(conn, &world, &parent)?;
            p = conn.query_row(
                "SELECT parent_id FROM world_branches WHERE id=?1",
                [parent],
                |r| r.get(0),
            )?;
        }
    }
    for row in conn.prepare("SELECT b.world_id,s.branch_id,s.entity_id,s.json FROM branch_entries s JOIN world_branches b ON b.id=s.branch_id")?.query_map([],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,String>(3)?)))?{
        let(w,b,id,raw)=row?;let e:Entity=decode(&raw)?;let original_world:String=conn.query_row("SELECT world_id FROM entries WHERE id=?1",[&id],|r|r.get(0))?;if !branch(conn,&w,&b)?||e.id!=id||e.world_id!=w||original_world!=w||e.trashed||!lingchuang_world::validate_entity(&e){return Err(StoreError::WrongDatabase)}
    }
    time::validate(conn)?;
    maps::validate(conn)?;
    branches::validate(conn)?;
    Ok(())
}
