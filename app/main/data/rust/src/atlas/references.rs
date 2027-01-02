use super::*;
use lingchuang_world::reference::Target;

impl Store {
    /// Live names use the existing NFC index. Frozen branches scan at most 50 projected
    /// names per call; next advances even when that page has no exact matches.
    pub fn reference_candidates(
        &self,
        world: &str,
        b: &str,
        query: &str,
        author: bool,
        after: &str,
    ) -> Result<Value> {
        if query.is_empty() || query.chars().count() > 256 || after.len() > 128 {
            return Err(StoreError::Invalid);
        }
        let frozen = branch(&self.conn, world, b)?;
        let sql = if frozen {
            "SELECT entity_id,json_extract(json,'$.title'),json_extract(json,'$.aliases'),json_extract(json,'$.kind') FROM branch_entries WHERE branch_id=?1 AND entity_id>?2 AND json_extract(json,'$.trashed')=0 AND (?3 OR(json_extract(json,'$.canon_status')='approved' AND json_extract(json,'$.author_secret')=0)) ORDER BY entity_id LIMIT 51"
        } else {
            "SELECT id,title,aliases_json,kind FROM entries WHERE continuity_id=?1 AND id>?2 AND trashed=0 AND (?3 OR(canon_status='approved' AND author_secret=0)) AND id IN (SELECT entity_id FROM entity_names WHERE world_id=?4 AND name_norm=?5) ORDER BY id LIMIT 51"
        };
        let needle = lingchuang_text::nfc(query);
        let mut stmt = self.conn.prepare(sql)?;
        let mut rows = if frozen {
            stmt.query(params![b, after, author])?
        } else {
            stmt.query(params![b, after, author, world, needle])?
        };
        let mut values = Vec::new();
        let mut next = String::new();
        let mut count = 0;
        let mut more = false;
        while let Some(row) = rows.next()? {
            if count == PAGE {
                more = true;
                break;
            }
            count += 1;
            let id: String = row.get(0)?;
            let title: String = row.get(1)?;
            let aliases: Vec<String> = decode(&row.get::<_, String>(2)?)?;
            next = id.clone();
            if std::iter::once(&title)
                .chain(&aliases)
                .any(|s| lingchuang_text::nfc(s) == needle)
            {
                let target = Target {
                    world_id: world.into(),
                    continuity_id: b.into(),
                    entity_id: id,
                };
                values.push(json!({"target":target,"uri":target.uri().ok_or(StoreError::Invalid)?,"title":title,"kind":row.get::<_,String>(3)?}));
            }
        }
        Ok(json!({"items":values,"next":next,"has_more":more,"requires_selection":true}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frozen_empty_match_pages_still_advance_and_live_names_remain_bounded() {
        let mut s = Store::open(Path::new(":memory:")).unwrap();
        let w = s.create_world("分页").unwrap();
        let b = format!("continuity:{}", w.id);
        let plan=s.conn.prepare("EXPLAIN QUERY PLAN SELECT id FROM entries WHERE continuity_id=?1 AND id>?2 AND trashed=0 AND (?3 OR(canon_status='approved' AND author_secret=0)) AND id IN (SELECT entity_id FROM entity_names WHERE world_id=?4 AND name_norm=?5) ORDER BY id LIMIT 51").unwrap().query_map(params![b,"",false,w.id,"同名"],|r|r.get::<_,String>(3)).unwrap().collect::<rusqlite::Result<Vec<_>>>().unwrap().join(" ");
        assert!(plan.contains("entity_names_lookup"), "{plan}");
        for _ in 0..54 {
            let e = s.create_entity(&w.id, "note", "同名").unwrap();
            s.save_entity(Entity {
                canon_status: "approved".into(),
                ..e
            })
            .unwrap();
        }
        let page = s
            .reference_candidates(&w.id, &b, "同名", false, "")
            .unwrap();
        assert_eq!(page["items"].as_array().unwrap().len(), 50);
        assert_eq!(page["has_more"], true);
        let next = s
            .reference_candidates(&w.id, &b, "同名", false, page["next"].as_str().unwrap())
            .unwrap();
        assert_eq!(next["items"].as_array().unwrap().len(), 4);
        assert_eq!(next["has_more"], false);
        let fork = s.atlas_fork(&w.id, &b, "快照").unwrap();
        let page = s
            .reference_candidates(&w.id, &fork, "无此名称", false, "")
            .unwrap();
        assert!(page["items"].as_array().unwrap().is_empty());
        assert_eq!(page["has_more"], true);
        assert!(!page["next"].as_str().unwrap().is_empty());
        let next = s
            .reference_candidates(
                &w.id,
                &fork,
                "无此名称",
                false,
                page["next"].as_str().unwrap(),
            )
            .unwrap();
        assert!(next["items"].as_array().unwrap().is_empty());
        assert_eq!(next["has_more"], false);
    }
    #[test]
    fn candidate_pages_and_resolver_keep_snapshots_visibility_and_stable_ids() {
        let mut s = Store::open(Path::new(":memory:")).unwrap();
        let w = s.create_world("世界").unwrap();
        let b = format!("continuity:{}", w.id);
        let a = s.create_entity(&w.id, "person", "同名").unwrap();
        let a = s
            .save_entity(Entity {
                canon_status: "approved".into(),
                aliases: vec!["cafe\u{301}".into()],
                ..a
            })
            .unwrap();
        let other = s.create_entity(&w.id, "place", "同名").unwrap();
        s.save_entity(Entity {
            canon_status: "approved".into(),
            ..other
        })
        .unwrap();
        s.create_entity(&w.id, "note", "同名").unwrap();
        assert_eq!(
            s.reference_candidates(&w.id, &b, "同名", false, "")
                .unwrap()["items"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        assert_eq!(
            s.reference_candidates(&w.id, &b, "café", false, "")
                .unwrap()["items"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        let fork = s.atlas_fork(&w.id, &b, "快照").unwrap();
        s.save_entity(Entity {
            title: "改名".into(),
            ..a.clone()
        })
        .unwrap();
        assert_eq!(
            s.atlas_entity(&w.id, &b, &a.id, false).unwrap()["title"],
            "改名"
        );
        assert_eq!(
            s.atlas_entity(&w.id, &fork, &a.id, false).unwrap()["title"],
            "同名"
        );
        assert_eq!(
            s.reference_candidates(&w.id, &fork, "café", false, "")
                .unwrap()["items"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        let foreign = s.create_world("他界").unwrap();
        assert!(s.atlas_entity(&foreign.id, &b, &a.id, true).is_err());
        let a = s.entity(&a.id).unwrap();
        s.trash_entity(&a.id, a.revision, true).unwrap();
        assert!(s.atlas_entity(&w.id, &b, &a.id, true).is_err());
        assert!(s.atlas_entity(&w.id, &fork, &a.id, false).is_ok());
    }
}
