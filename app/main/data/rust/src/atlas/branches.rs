use super::*;
impl Store {
    /// Fork is one SQLite transaction. Snapshots are immutable; temporal assertions are branch-local.
    pub fn atlas_fork(&mut self, world: &str, parent: &str, title: &str) -> Result<String> {
        valid_title(title)?;
        let frozen = branch(&self.conn, world, parent)?;
        let count: i64 = self.conn.query_row(
            "SELECT count(*) FROM world_branches WHERE world_id=?1",
            [world],
            |r| r.get(0),
        )?;
        if count >= 17 {
            return Err(StoreError::Invalid);
        }
        let (n, bytes): (i64, i64) = if frozen {
            self.conn.query_row("SELECT count(*),coalesce(sum(length(CAST(json AS BLOB))),0) FROM branch_entries WHERE branch_id=?1",[parent],|r|Ok((r.get(0)?,r.get(1)?)))?
        } else {
            self.conn.query_row("SELECT count(*),coalesce(sum(length(CAST(r.snapshot_json AS BLOB))),0) FROM entries e JOIN entity_revisions r ON r.entity_id=e.id AND r.revision=e.revision WHERE e.world_id=?1 AND e.continuity_id=?2 AND e.trashed=0",params![world,parent],|r|Ok((r.get(0)?,r.get(1)?)))?
        };
        if n > 25000 || bytes > 64 * 1024 * 1024 {
            return Err(StoreError::Invalid);
        }
        let relations: i64 = self.conn.query_row(
            if frozen {
                "SELECT count(*) FROM branch_relations WHERE branch_id=?1"
            } else {
                "SELECT count(*) FROM relations WHERE continuity_id=?1"
            },
            [parent],
            |r| r.get(0),
        )?;
        if relations > 50000 {
            return Err(StoreError::Invalid);
        }
        let id = id();
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO world_branches VALUES(?1,?2,?3,?4,1,?5)",
            params![id, world, title, parent, now_ms()],
        )?;
        if frozen {
            tx.execute("INSERT INTO branch_entries SELECT ?1,entity_id,json FROM branch_entries WHERE branch_id=?2",params![id,parent])?;
            tx.execute("INSERT INTO branch_relations SELECT ?1,relation_id,json FROM branch_relations WHERE branch_id=?2",params![id,parent])?;
        } else {
            tx.execute("INSERT INTO branch_entries SELECT ?1,e.id,r.snapshot_json FROM entries e JOIN entity_revisions r ON r.entity_id=e.id AND r.revision=e.revision WHERE e.world_id=?2 AND e.continuity_id=?3 AND e.trashed=0",params![id,world,parent])?;
            let mut stmt = tx.prepare(
                "SELECT id FROM relations WHERE world_id=?1 AND continuity_id=?2 ORDER BY id",
            )?;
            for relation in stmt.query_map(params![world, parent], |r| r.get::<_, String>(0))? {
                let relation = crate::world::relations::read_relation(&tx, &relation?)?;
                tx.execute(
                    "INSERT INTO branch_relations VALUES(?1,?2,?3)",
                    params![id, relation.id, encode(&relation)?],
                )?;
            }
        }
        tx.execute("INSERT INTO world_dates SELECT ?1,event_id,calendar_id,precision,start_day,end_day,revision FROM world_dates WHERE branch_id=?2",params![id,parent])?;
        // New IDs keep mutation/receipts independent of the original branch.
        let mut stmt =
            tx.prepare("SELECT id FROM temporal_assertions WHERE branch_id=?1 ORDER BY id")?;
        for old in stmt.query_map([parent], |r| r.get::<_, String>(0))? {
            tx.execute("INSERT INTO temporal_assertions SELECT ?1,world_id,?2,subject_id,object_id,key,value,calendar_id,precision,start_day,end_day,source_id,canon_status,fact_kind,author_secret,0 FROM temporal_assertions WHERE id=?3",params![crate::id(),id,old?])?;
        }
        drop(stmt);
        check_snapshot_budget(&tx)?;
        super::time::check_budget(&tx)?;
        tx.commit()?;
        Ok(id)
    }
    #[allow(clippy::too_many_arguments)]
    pub fn atlas_graph(
        &self,
        world: &str,
        b: &str,
        center: &str,
        filter: &str,
        cal: &str,
        day: Option<i64>,
        author: bool,
    ) -> Result<Value> {
        let frozen = branch(&self.conn, world, b)?;
        entity_summary(&self.conn, world, b, center, author)?;
        if day.is_some() && cal.is_empty() {
            return Err(StoreError::Invalid);
        }
        if !cal.is_empty() {
            calendar(&self.conn, world, cal)?;
        }
        let from = visible_sql(
            frozen,
            "f",
            if frozen {
                "json_extract(r.json,'$.from_id')"
            } else {
                "r.from_id"
            },
        );
        let to = visible_sql(
            frozen,
            "t",
            if frozen {
                "json_extract(r.json,'$.to_id')"
            } else {
                "r.to_id"
            },
        );
        let source = visible_sql(
            frozen,
            "s",
            if frozen {
                "json_extract(r.json,'$.source_id')"
            } else {
                "r.source_id"
            },
        );
        let sql = if frozen {
            format!(
                "SELECT json FROM branch_relations r WHERE r.branch_id=:branch AND (json_extract(r.json,'$.from_id')=:center OR json_extract(r.json,'$.to_id')=:center) AND (:filter='' OR json_extract(r.json,'$.type_id')=:filter) AND {from} AND {to} AND (coalesce(json_extract(r.json,'$.source_id'),'')='' OR {source}) ORDER BY relation_id LIMIT 201"
            )
        } else {
            format!(
                "SELECT r.id FROM relations r WHERE r.continuity_id=:branch AND (r.from_id=:center OR r.to_id=:center) AND (:filter='' OR r.type_id=:filter) AND {from} AND {to} AND (r.source_id IS NULL OR {source}) ORDER BY r.id LIMIT 201"
            )
        };
        let rows=self.conn.prepare(&sql)?.query_map(rusqlite::named_params!{":branch":b,":center":center,":filter":filter,":author":author},|r|r.get::<_,String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
        let mut edges = Vec::new();
        let mut ids = std::collections::BTreeSet::from([center.to_owned()]);
        let mut truncated = rows.len() > 200;
        // Untimed base relations are not claimed to be valid in a historical interval.
        if day.is_none() {
            for raw in rows.into_iter().take(200) {
                let r: Relation = if frozen {
                    decode(&raw)?
                } else {
                    crate::world::relations::read_relation(&self.conn, &raw)?
                };
                let next = if r.from_id == center {
                    &r.to_id
                } else {
                    &r.from_id
                };
                if ids.len() >= 101 && !ids.contains(next) {
                    truncated = true;
                    continue;
                }
                ids.insert(next.clone());
                edges.push(json!({"id":r.id,"from":r.from_id,"to":r.to_id,"label":r.label,"directed":r.directed,"source_id":r.source_id,"timed":false}));
            }
        }
        if filter.is_empty() {
            let links = self.atlas_timed_links(world, b, center, cal, day, author)?;
            truncated |= links.len() > 200;
            for a in links.into_iter().take(200) {
                if !a.object_id.is_empty() {
                    let other = if a.subject_id == center {
                        &a.object_id
                    } else {
                        &a.subject_id
                    };
                    if edges.len() >= 200 || ids.len() >= 101 && !ids.contains(other) {
                        truncated = true;
                        continue;
                    }
                    ids.insert(other.clone());
                    edges.push(json!({"id":a.id,"from":a.subject_id,"to":a.object_id,"label":a.key,"directed":true,"source_id":a.source_id,"timed":true}));
                }
            }
        }
        edges.truncate(200);
        let mut nodes = Vec::new();
        let count = ids.len().saturating_sub(1).max(1);
        let mut index = 0;
        for id in ids {
            let (title, kind, revision) = entity_summary(&self.conn, world, b, &id, author)?;
            let (x, y) = if id == center {
                (0.5, 0.5)
            } else {
                let theta = std::f64::consts::TAU * index as f64 / count as f64;
                index += 1;
                (0.5 + 0.40 * theta.cos(), 0.5 + 0.40 * theta.sin())
            };
            nodes.push(json!({"id":id,"title":title,"kind":kind,"revision":revision,"x":x,"y":y}));
        }
        Ok(
            json!({"nodes":nodes,"edges":edges,"truncated":truncated,"layout":"radial-v1","historical_filter":day.is_some()}),
        )
    }
}
pub(super) fn validate(conn: &Connection) -> Result<()> {
    check_snapshot_budget(conn)?;
    for row in conn.prepare("SELECT b.world_id,r.branch_id,r.relation_id,r.json FROM branch_relations r JOIN world_branches b ON b.id=r.branch_id")?.query_map([],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,String>(3)?)))?{
        let(w,b,id,raw)=row?;let r:Relation=decode(&raw)?;if r.id!=id||r.world_id!=w||!branch(conn,&w,&b)?||r.label.len()>1024{return Err(StoreError::WrongDatabase)}
        let valid:bool=conn.query_row("SELECT EXISTS(SELECT 1 FROM relation_types t JOIN continuities c ON c.world_id=t.world_id WHERE t.id=?1 AND t.world_id=?2 AND c.id=?3)",params![r.type_id,w,r.continuity_id],|r|r.get(0))?;
        if !valid{return Err(StoreError::WrongDatabase)}
        for id in [&r.from_id,&r.to_id,&r.source_id]{if !id.is_empty(){entity(conn,&w,&b,id,true)?;}}
    }
    Ok(())
}
fn check_snapshot_budget(conn: &Connection) -> Result<()> {
    let bad:bool=conn.query_row("WITH sizes AS(SELECT branch_id,length(CAST(json AS BLOB)) AS n,1 AS e,0 AS r FROM branch_entries UNION ALL SELECT branch_id,length(CAST(json AS BLOB)),0,1 FROM branch_relations) SELECT EXISTS(SELECT 1 FROM sizes GROUP BY branch_id HAVING sum(n)>67108864 OR sum(e)>25000 OR sum(r)>50000 UNION ALL SELECT sum(n) FROM sizes HAVING sum(n)>134217728)",[],|r|r.get(0))?;
    if bad {
        return Err(StoreError::Invalid);
    }
    Ok(())
}
