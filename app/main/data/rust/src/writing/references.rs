use super::*;
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TextReference {
    pub id: String,
    pub entity_id: String,
    pub title: String,
    pub start_utf16: i64,
    pub end_utf16: i64,
    pub revision: i64,
}
pub(crate) fn update_refs(
    tx: &Transaction<'_>,
    old: &Document,
    new_body: &str,
    new_revision: i64,
) -> Result<()> {
    let mut prefix = 0;
    for (a, b) in old.body.chars().zip(new_body.chars()) {
        if a != b {
            break;
        }
        prefix += a.len_utf8()
    }
    let mut suffix = 0;
    for (a, b) in old.body[prefix..]
        .chars()
        .rev()
        .zip(new_body[prefix..].chars().rev())
    {
        if a != b {
            break;
        }
        suffix += a.len_utf8()
    }
    let start = old.body[..prefix].encode_utf16().count() as i64;
    let end = old.body[..old.body.len() - suffix].encode_utf16().count() as i64;
    let delta = new_body.encode_utf16().count() as i64 - old.body.encode_utf16().count() as i64;
    let refs:Vec<(String,i64,i64)>=tx.prepare("SELECT id,start_utf16,end_utf16 FROM text_entity_refs WHERE document_id=?1 AND revision=?2")?.query_map(params![old.id,old.revision],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?.collect::<rusqlite::Result<_>>()?;
    for (id, s, e) in refs {
        let (next_s, next_e) = if e <= start {
            (s, e)
        } else if s >= end {
            (s + delta, e + delta)
        } else {
            tx.execute("DELETE FROM text_entity_refs WHERE id=?1", [id])?;
            continue;
        };
        if next_s < 0
            || next_e <= next_s
            || lingchuang_text::replace(new_body, next_s as usize, next_e as usize, "").is_err()
        {
            tx.execute("DELETE FROM text_entity_refs WHERE id=?1", [id])?;
            continue;
        }
        if e <= start {
            tx.execute(
                "UPDATE text_entity_refs SET revision=?1 WHERE id=?2",
                params![new_revision, id],
            )?;
        } else if s >= end {
            tx.execute("UPDATE text_entity_refs SET revision=?1,start_utf16=start_utf16+?2,end_utf16=end_utf16+?2 WHERE id=?3",params![new_revision,delta,id])?;
        } else {
            tx.execute("DELETE FROM text_entity_refs WHERE id=?1", [id])?;
        }
    }
    Ok(())
}
impl Store {
    pub fn add_text_reference(
        &mut self,
        document: &str,
        revision: i64,
        entity: &str,
        start: i64,
        end: i64,
    ) -> Result<TextReference> {
        let d = self.document(document)?;
        if d.kind != "chapter" || d.revision != revision || start < 0 || end <= start {
            return Err(StoreError::Conflict);
        }
        lingchuang_text::replace(&d.body, start as usize, end as usize, "")
            .map_err(|_| StoreError::Invalid)?;
        let valid:bool=self.conn.query_row("SELECT EXISTS(SELECT 1 FROM chapters c JOIN books b ON b.id=c.book_id JOIN entries e ON e.world_id=b.world_id AND e.continuity_id=b.continuity_id WHERE c.id=?1 AND e.id=?2 AND e.trashed=0)",params![document,entity],|r|r.get(0))?;
        if !valid {
            return Err(StoreError::Invalid);
        }
        let count: i64 = self.conn.query_row(
            "SELECT count(*) FROM text_entity_refs WHERE document_id=?1",
            [document],
            |r| r.get(0),
        )?;
        if count >= 200 {
            return Err(StoreError::Invalid);
        }
        let e = self.entity(entity)?;
        let key = id();
        self.conn.execute(
            "INSERT INTO text_entity_refs VALUES(?1,?2,?3,?4,?5,?6)",
            params![key, document, entity, start, end, revision],
        )?;
        Ok(TextReference {
            id: key,
            entity_id: entity.into(),
            title: e.title,
            start_utf16: start,
            end_utf16: end,
            revision,
        })
    }
    pub fn text_references(&self, document: &str) -> Result<Vec<TextReference>> {
        let d = self.document(document)?;
        Ok(self.conn.prepare("SELECT r.id,r.entity_id,e.title,r.start_utf16,r.end_utf16,r.revision FROM text_entity_refs r JOIN entries e ON e.id=r.entity_id WHERE r.document_id=?1 AND r.revision=?2 ORDER BY r.start_utf16 LIMIT 200")?.query_map(params![document,d.revision],|r|Ok(TextReference{id:r.get(0)?,entity_id:r.get(1)?,title:r.get(2)?,start_utf16:r.get(3)?,end_utf16:r.get(4)?,revision:r.get(5)?}))?.collect::<rusqlite::Result<_>>()?)
    }
    pub fn remove_text_reference(&mut self, id: &str) -> Result<()> {
        self.conn
            .execute("DELETE FROM text_entity_refs WHERE id=?1", [id])?;
        Ok(())
    }
}
