use super::*;
use std::io::{Read, Write};
/// Inspect dimensions without allocating pixels. Android still validates actual decoding.
fn dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") && bytes.get(12..16) == Some(b"IHDR") {
        return Some((
            u32::from_be_bytes(bytes.get(16..20)?.try_into().ok()?),
            u32::from_be_bytes(bytes.get(20..24)?.try_into().ok()?),
        ));
    }
    if !bytes.starts_with(b"\xff\xd8\xff") {
        return None;
    }
    let mut p = 2;
    while p + 4 <= bytes.len() {
        if bytes[p] != 255 {
            return None;
        }
        let marker = bytes[p + 1];
        p += 2;
        if marker == 255 {
            p -= 1;
            continue;
        }
        if marker == 0xd9 || marker == 0xda {
            break;
        }
        if (0xd0..=0xd8).contains(&marker) {
            continue;
        }
        let len = u16::from_be_bytes(bytes.get(p..p + 2)?.try_into().ok()?) as usize;
        if len < 2 || p.checked_add(len)? > bytes.len() {
            return None;
        }
        if matches!(marker,0xc0..=0xc3|0xc5..=0xc7|0xc9..=0xcb|0xcd..=0xcf) {
            return Some((
                u16::from_be_bytes(bytes.get(p + 5..p + 7)?.try_into().ok()?) as u32,
                u16::from_be_bytes(bytes.get(p + 3..p + 5)?.try_into().ok()?) as u32,
            ));
        }
        p += len;
    }
    None
}
impl Store {
    pub fn atlas_import_map(&mut self, world: &str, title: &str, path: &Path) -> Result<String> {
        valid_title(title)?;
        let mut bytes = Vec::new();
        std::fs::File::open(path)?
            .take(32 * 1024 * 1024 + 1)
            .read_to_end(&mut bytes)?;
        let (w, h) = dimensions(&bytes).ok_or(StoreError::Invalid)?;
        if bytes.len() > 32 * 1024 * 1024 || !(1..=32768).contains(&w) || !(1..=32768).contains(&h)
        {
            return Err(StoreError::Invalid);
        }
        let tx = self.conn.transaction()?;
        let total: i64 = tx.query_row(
            "SELECT coalesce(sum(length(bytes)),0) FROM world_maps",
            [],
            |r| r.get(0),
        )?;
        let count: i64 = tx.query_row(
            "SELECT count(*) FROM world_maps WHERE world_id=?1",
            [world],
            |r| r.get(0),
        )?;
        if total + bytes.len() as i64 > 128 * 1024 * 1024 || count >= 32 {
            return Err(StoreError::Invalid);
        }
        let id = id();
        tx.execute(
            "INSERT INTO world_maps VALUES(?1,?2,?3,?4,?5,?6,?7,0)",
            params![id, world, title, w, h, bytes, encode(&Viewport::default())?],
        )?;
        tx.execute(
            "INSERT INTO map_layers VALUES(?1,?2,'默认标记',1)",
            params![crate::id(), id],
        )?;
        tx.commit()?;
        Ok(id)
    }
    pub fn atlas_export_map(&self, world: &str, id: &str, path: &Path) -> Result<()> {
        let bytes: Vec<u8> = self
            .conn
            .query_row(
                "SELECT bytes FROM world_maps WHERE id=?1 AND world_id=?2",
                params![id, world],
                |r| r.get(0),
            )
            .optional()?
            .ok_or(StoreError::NotFound)?;
        let mut f = std::fs::File::create(path)?;
        f.write_all(&bytes)?;
        f.sync_all()?;
        Ok(())
    }
    pub fn atlas_map(
        &self,
        world: &str,
        b: &str,
        map: &str,
        author: bool,
        after: &str,
    ) -> Result<Value> {
        let frozen = branch(&self.conn, world, b)?;
        let mut meta:Value=self.conn.query_row("SELECT title,width,height,viewport_json,revision FROM world_maps WHERE id=?1 AND world_id=?2",params![map,world],|r|Ok(json!({"id":map,"title":r.get::<_,String>(0)?,"width":r.get::<_,i64>(1)?,"height":r.get::<_,i64>(2)?,"viewport":r.get::<_,String>(3)?,"revision":r.get::<_,i64>(4)?}))).optional()?.ok_or(StoreError::NotFound)?;
        meta["viewport"] = decode(meta["viewport"].as_str().ok_or(StoreError::Invalid)?)?;
        let layers=self.conn.prepare("SELECT id,title,visible FROM map_layers WHERE map_id=?1 ORDER BY id LIMIT 16")?.query_map([map],|r|Ok(json!({"id":r.get::<_,String>(0)?,"title":r.get::<_,String>(1)?,"visible":r.get::<_,bool>(2)?})))?.collect::<rusqlite::Result<Vec<_>>>()?;
        let vis = visible_sql(frozen, "e", "p.entity_id");
        let sql = format!(
            "SELECT p.id,p.entity_id,p.x,p.y,p.layer_id FROM map_markers p JOIN map_layers l ON l.id=p.layer_id WHERE p.map_id=:map AND p.id>:after AND l.visible=1 AND {vis} ORDER BY p.id LIMIT 201"
        );
        let mut markers=self.conn.prepare(&sql)?.query_map(rusqlite::named_params!{":map":map,":after":after,":branch":b,":author":author},|r|Ok(json!({"id":r.get::<_,String>(0)?,"entity_id":r.get::<_,String>(1)?,"x":r.get::<_,f64>(2)?,"y":r.get::<_,f64>(3)?,"layer_id":r.get::<_,String>(4)?})))?.collect::<rusqlite::Result<Vec<_>>>()?;
        let more = markers.len() > 200;
        markers.truncate(200);
        for marker in &mut markers {
            let (title, _, _) = entity_summary(
                &self.conn,
                world,
                b,
                marker["entity_id"].as_str().ok_or(StoreError::Invalid)?,
                author,
            )?;
            marker["title"] = json!(title);
        }
        meta["layers"] = json!(layers);
        meta["has_more"] = json!(more);
        meta["next"] = json!(markers.last().and_then(|m| m["id"].as_str()).unwrap_or(""));
        meta["markers"] = json!(markers);
        Ok(meta)
    }
    pub fn atlas_layer(
        &mut self,
        world: &str,
        map: &str,
        layer: &str,
        title: &str,
        show: bool,
    ) -> Result<String> {
        valid_title(title)?;
        let tx = self.conn.transaction()?;
        let valid: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM world_maps WHERE id=?1 AND world_id=?2)",
            params![map, world],
            |r| r.get(0),
        )?;
        if !valid {
            return Err(StoreError::NotFound);
        }
        let id = if layer.is_empty() {
            let n: i64 = tx.query_row(
                "SELECT count(*) FROM map_layers WHERE map_id=?1",
                [map],
                |r| r.get(0),
            )?;
            if n >= 16 {
                return Err(StoreError::Invalid);
            }
            crate::id()
        } else {
            layer.to_string()
        };
        if layer.is_empty() {
            tx.execute(
                "INSERT INTO map_layers VALUES(?1,?2,?3,?4)",
                params![id, map, title, show],
            )?;
        } else if tx.execute(
            "UPDATE map_layers SET title=?1,visible=?2 WHERE id=?3 AND map_id=?4",
            params![title, show, id, map],
        )? != 1
        {
            return Err(StoreError::NotFound);
        }
        tx.commit()?;
        Ok(id)
    }
    #[allow(clippy::too_many_arguments)]
    pub fn atlas_marker(
        &mut self,
        world: &str,
        b: &str,
        map: &str,
        layer: &str,
        entity_id: &str,
        x: f64,
        y: f64,
    ) -> Result<String> {
        if !x.is_finite()
            || !y.is_finite()
            || !(0.0..=1.0).contains(&x)
            || !(0.0..=1.0).contains(&y)
        {
            return Err(StoreError::Invalid);
        }
        entity(&self.conn, world, b, entity_id, true)?;
        let valid:bool=self.conn.query_row("SELECT EXISTS(SELECT 1 FROM map_layers l JOIN world_maps m ON m.id=l.map_id WHERE l.id=?1 AND m.id=?2 AND m.world_id=?3)",params![layer,map,world],|r|r.get(0))?;
        if !valid {
            return Err(StoreError::Invalid);
        }
        let n: i64 = self.conn.query_row(
            "SELECT count(*) FROM map_markers WHERE map_id=?1",
            [map],
            |r| r.get(0),
        )?;
        if n >= 2000 {
            return Err(StoreError::Invalid);
        }
        let id = id();
        self.conn.execute(
            "INSERT INTO map_markers VALUES(?1,?2,?3,?4,?5,?6)",
            params![id, map, layer, entity_id, x, y],
        )?;
        Ok(id)
    }
    pub fn atlas_viewport(
        &mut self,
        world: &str,
        map: &str,
        revision: i64,
        v: Viewport,
    ) -> Result<()> {
        if !v.valid() {
            return Err(StoreError::Invalid);
        }
        if self.conn.execute("UPDATE world_maps SET viewport_json=?1,revision=revision+1 WHERE id=?2 AND world_id=?3 AND revision=?4",params![encode(&v)?,map,world,revision])?!=1{return Err(StoreError::Conflict)}
        Ok(())
    }
}
pub(super) fn validate(conn: &Connection) -> Result<()> {
    let exceeded:bool=conn.query_row("SELECT EXISTS(SELECT 1 FROM world_maps GROUP BY world_id HAVING count(*)>32 UNION ALL SELECT 1 FROM map_layers GROUP BY map_id HAVING count(*)>16 UNION ALL SELECT 1 FROM map_markers GROUP BY map_id HAVING count(*)>2000)",[],|r|r.get(0))?;
    if exceeded {
        return Err(StoreError::WrongDatabase);
    }
    let(total,bad):(i64,bool)=conn.query_row("SELECT coalesce(sum(length(bytes)),0),coalesce(max(width<1 OR height<1 OR length(bytes)>33554432),0) FROM world_maps",[],|r|Ok((r.get(0)?,r.get(1)?)))?;
    if total > 128 * 1024 * 1024 || bad {
        return Err(StoreError::WrongDatabase);
    }
    for row in conn
        .prepare("SELECT bytes,width,height,viewport_json FROM world_maps")?
        .query_map([], |r| {
            Ok((
                r.get::<_, Vec<u8>>(0)?,
                r.get::<_, u32>(1)?,
                r.get::<_, u32>(2)?,
                r.get::<_, String>(3)?,
            ))
        })?
    {
        let (bytes, w, h, v) = row?;
        if dimensions(&bytes) != Some((w, h)) || !decode::<Viewport>(&v)?.valid() {
            return Err(StoreError::WrongDatabase);
        }
    }
    Ok(())
}
