use super::*;
pub(crate) fn read_relation(conn: &Connection, id: &str) -> Result<Relation> {
    conn.query_row("SELECT r.id,r.world_id,r.continuity_id,r.from_id,r.to_id,r.type_id,f.title,t.title,k.label,k.inverse_label,k.directed,coalesce(r.source_id,''),r.note FROM relations r JOIN entries f ON f.id=r.from_id JOIN entries t ON t.id=r.to_id JOIN relation_types k ON k.id=r.type_id WHERE r.id=?1",[id],|r|Ok(Relation{id:r.get(0)?,world_id:r.get(1)?,continuity_id:r.get(2)?,from_id:r.get(3)?,to_id:r.get(4)?,type_id:r.get(5)?,from_title:r.get(6)?,to_title:r.get(7)?,label:r.get(8)?,inverse_label:r.get(9)?,directed:r.get(10)?,source_id:r.get(11)?,note:r.get(12)?})).optional()?.ok_or(StoreError::NotFound)
}
impl Store {
    pub fn relation_types(&self, world: &str) -> Result<Vec<RelationType>> {
        Ok(self.conn.prepare("SELECT id,world_id,label,inverse_label,directed FROM relation_types WHERE world_id=?1 ORDER BY id LIMIT 100")?.query_map([world],|r|Ok(RelationType{id:r.get(0)?,world_id:r.get(1)?,label:r.get(2)?,inverse_label:r.get(3)?,directed:r.get(4)?}))?.collect::<rusqlite::Result<_>>()?)
    }
    pub fn create_relation_type(
        &mut self,
        world: &str,
        label: &str,
        inverse: &str,
        directed: bool,
    ) -> Result<RelationType> {
        valid_title(label)?;
        valid_title(inverse)?;
        let item = RelationType {
            id: id(),
            world_id: world.into(),
            label: label.into(),
            inverse_label: inverse.into(),
            directed,
        };
        self.conn.execute(
            "INSERT INTO relation_types VALUES(?1,?2,?3,?4,?5)",
            params![item.id, world, label, inverse, directed],
        )?;
        Ok(item)
    }
    pub fn create_relation(
        &mut self,
        from: &str,
        to: &str,
        type_id: &str,
        source: &str,
        note: &str,
    ) -> Result<String> {
        let entity = self.entity(from)?;
        check_link(&self.conn, from, &entity.world_id, &entity.continuity_id)?;
        check_link(&self.conn, to, &entity.world_id, &entity.continuity_id)?;
        optional_link(&self.conn, source, &entity.world_id, &entity.continuity_id)?;
        if note.len() > 8192 {
            return Err(StoreError::Invalid);
        }
        let relation = id();
        self.conn.execute(
            "INSERT INTO relations VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
            params![
                relation,
                entity.world_id,
                entity.continuity_id,
                from,
                to,
                type_id,
                optional_id(source),
                note
            ],
        )?;
        Ok(relation)
    }
    pub fn relations(
        &self,
        entity_id: &str,
        type_id: &str,
        author: bool,
        after: &str,
    ) -> Result<Vec<Relation>> {
        let e = self.entity(entity_id)?;
        Ok(self.conn.prepare("SELECT r.id,r.world_id,r.continuity_id,r.from_id,r.to_id,r.type_id,a.title,b.title,t.label,t.inverse_label,t.directed,coalesce(r.source_id,''),r.note FROM relations r JOIN entries a ON a.id=r.from_id JOIN entries b ON b.id=r.to_id JOIN relation_types t ON t.id=r.type_id WHERE r.world_id=?1 AND r.continuity_id=?2 AND (r.from_id=?3 OR r.to_id=?3 OR r.source_id=?3) AND (?4='' OR r.type_id=?4) AND r.id>?5 AND a.trashed=0 AND b.trashed=0 AND (?6 OR (a.canon_status='approved' AND a.author_secret=0 AND b.canon_status='approved' AND b.author_secret=0 AND (r.source_id IS NULL OR EXISTS(SELECT 1 FROM entries s WHERE s.id=r.source_id AND s.canon_status='approved' AND s.author_secret=0 AND s.trashed=0)))) ORDER BY r.id LIMIT 50")?.query_map(params![e.world_id,e.continuity_id,entity_id,type_id,after,author],|r|Ok(Relation{id:r.get(0)?,world_id:r.get(1)?,continuity_id:r.get(2)?,from_id:r.get(3)?,to_id:r.get(4)?,type_id:r.get(5)?,from_title:r.get(6)?,to_title:r.get(7)?,label:r.get(8)?,inverse_label:r.get(9)?,directed:r.get(10)?,source_id:r.get(11)?,note:r.get(12)?}))?.collect::<rusqlite::Result<_>>()?)
    }
    pub fn remove_relation(&mut self, id: &str) -> Result<()> {
        if self
            .conn
            .execute("DELETE FROM relations WHERE id=?1", [id])?
            == 1
        {
            Ok(())
        } else {
            Err(StoreError::NotFound)
        }
    }
}
