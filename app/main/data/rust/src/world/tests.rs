use super::*;
#[test]
fn restored_cross_world_references_and_event_cycles_never_replace_live_data() {
    let mut s = store();
    let w = s.create_world("本世界").unwrap();
    let x = s.create_world("其他世界").unwrap();
    let a = approved(&mut s, &w.id, "person", "本地人物");
    let b = approved(&mut s, &w.id, "person", "本地人物二");
    let c = approved(&mut s, &x.id, "person", "其他世界人物");
    let t = s.relation_types(&w.id).unwrap().remove(0);
    let relation = s.create_relation(&a.id, &b.id, &t.id, "", "").unwrap();
    let first = approved(&mut s, &w.id, "event", "事件一");
    let second = approved(&mut s, &w.id, "event", "事件二");
    let mut event = s.world_event(&second.id).unwrap();
    event.predecessors = vec![first.id.clone()];
    s.save_world_event(event, second.revision).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let foreign = dir.path().join("foreign.db");
    s.backup(&foreign).unwrap();
    let source = Connection::open(&foreign).unwrap();
    source
        .execute(
            "UPDATE relations SET to_id=?1 WHERE id=?2",
            params![c.id, relation],
        )
        .unwrap();
    drop(source);
    assert!(s.restore(&foreign).is_err());
    assert_eq!(s.relations(&a.id, "", false, "").unwrap()[0].to_id, b.id);
    let cyclic = dir.path().join("cyclic.db");
    s.backup(&cyclic).unwrap();
    let source = Connection::open(&cyclic).unwrap();
    source
        .execute(
            "INSERT INTO event_order VALUES(?1,?2)",
            params![second.id, first.id],
        )
        .unwrap();
    drop(source);
    assert!(matches!(s.restore(&cyclic), Err(StoreError::Cycle)));
    assert_eq!(s.entity(&a.id).unwrap().title, "本地人物");
}
#[test]
fn visibility_precedes_limits_and_name_queries_do_not_match_body_only() {
    let mut s = store();
    let w = s.create_world("过滤").unwrap();
    for n in 0..110 {
        let mut e = s
            .create_entity(&w.id, "note", &format!("长安城私有{n}"))
            .unwrap();
        e.author_secret = true;
        s.save_entity(e).unwrap();
    }
    let mut public = approved(&mut s, &w.id, "note", "公开条目");
    public.body = "长安城正文".into();
    let public = s.save_entity(public).unwrap();
    assert_eq!(
        s.world_search(&w.id, "长安城", "full", false, "").unwrap()[0].id,
        public.id
    );
    assert!(
        s.world_search(&w.id, "长安城", "name", false, "")
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        s.world_search(&w.id, "长安城", "name", true, "")
            .unwrap()
            .len(),
        50
    );
    assert_eq!(s.search("长安城", "entity", &w.id).unwrap().len(), 1);
}
fn store() -> Store {
    Store::open(Path::new(":memory:")).unwrap()
}
fn approved(s: &mut Store, world: &str, kind: &str, title: &str) -> Entity {
    let mut e = s.create_entity(world, kind, title).unwrap();
    e.canon_status = "approved".into();
    s.save_entity(e).unwrap()
}
#[test]
fn v2_upgrade_and_shared_world_book_deletion_preserve_data() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("v2.db");
    let c = Connection::open(&path).unwrap();
    c.execute_batch(include_str!("../schema.sql")).unwrap();
    c.execute_batch(include_str!("../migration-2.sql")).unwrap();
    c.pragma_update(None, "application_id", APPLICATION_ID)
        .unwrap();
    c.pragma_update(None, "user_version", 2).unwrap();
    c.execute("INSERT INTO projects VALUES('old','旧项目')", [])
        .unwrap();
    c.execute("INSERT INTO worlds VALUES('world','世界')", [])
        .unwrap();
    c.execute(
        "INSERT INTO chapters(id,project_id,title,body) VALUES('chapter','old','旧章节','正文𠮷')",
        [],
    )
    .unwrap();
    c.execute(
        "INSERT INTO entries VALUES('entity','world','人物','同名','原文é',7)",
        [],
    )
    .unwrap();
    let tx = c.unchecked_transaction().unwrap();
    index_document(&tx, "entity", "entity", "world", "同名", "原文é").unwrap();
    index_document(&tx, "chapter", "chapter", "old", "旧章节", "正文𠮷").unwrap();
    tx.commit().unwrap();
    c.execute(
        "INSERT INTO assets VALUES('asset','entity','note.txt','text/plain',X'616263')",
        [],
    )
    .unwrap();
    drop(c);
    let mut s = Store::open(&path).unwrap();
    let first = s.books("old").unwrap().remove(0);
    let second = s.create_book("old", "第二本").unwrap();
    s.bind_book(&first.id, "world").unwrap();
    s.bind_book(&second.id, "world").unwrap();
    assert_eq!(s.books("old").unwrap()[0].continuity_id, "continuity:world");
    assert_eq!(s.book_chapters(&first.id, "").unwrap().len(), 1);
    assert_eq!(s.entity("entity").unwrap().revision, 7);
    assert_eq!(s.entity("entity").unwrap().kind, "person");
    s.delete_book(&first.id).unwrap();
    assert!(s.document("chapter").is_err());
    assert_eq!(s.worlds().unwrap().len(), 1);
    assert_eq!(s.entity("entity").unwrap().body, "原文é");
    assert_eq!(s.assets("entity").unwrap().len(), 1);
    assert_eq!(s.books("old").unwrap().len(), 1);
    assert!(s.bind_book(&second.id, "absent").is_err());
    s.delete_book(&second.id).unwrap();
    assert!(
        s.create_document("old", "chapter", "没有书籍不能创建孤立章节")
            .is_err()
    );
    let replacement = s.create_book("old", "重新开始").unwrap();
    s.create_book_chapter(&replacement.id, "新章节").unwrap();
    assert_eq!(s.book_chapters(&replacement.id, "").unwrap().len(), 1);
    drop(s);
    assert!(Store::open(&path).is_ok());
}
#[test]
fn typed_fields_identity_revisions_trash_and_backlinks() {
    let mut s = store();
    let w = s.create_world("世界").unwrap();
    let other = s.create_world("另一个").unwrap();
    let a = approved(&mut s, &w.id, "person", "同名");
    let b = approved(&mut s, &w.id, "organization", "同名");
    let foreign = approved(&mut s, &other.id, "organization", "同名");
    assert_ne!(a.id, b.id);
    assert_eq!(
        s.world_search(&w.id, "同名", "exact", false, "")
            .unwrap()
            .len(),
        2
    );
    let mut edited = a.clone();
    edited.fields_json = r#"{"age":"不是数字"}"#.into();
    assert!(s.save_entity(edited.clone()).is_err());
    edited.fields_json = format!(r#"{{"affiliation":"{}"}}"#, foreign.id);
    assert!(s.save_entity(edited.clone()).is_err());
    edited.fields_json = format!(r#"{{"affiliation":"{}","age":27,"alive":true}}"#, b.id);
    edited.aliases = vec!["别名𠮷".into(), "café".into()];
    edited.tags = vec!["主角".into()];
    edited.title = "改名后".into();
    let saved = s.save_entity(edited).unwrap();
    assert_eq!(saved.id, a.id);
    assert!(s.save_entity(a.clone()).is_err());
    assert_eq!(
        s.world_search(&w.id, "café", "exact", false, "").unwrap()[0].id,
        a.id
    );
    assert_eq!(s.backlinks(&b.id, false, "").unwrap()[0].id, a.id);
    assert!(matches!(
        s.trash_entity(&b.id, b.revision, true),
        Err(StoreError::Referenced)
    ));
    let restored = s
        .restore_entity_revision(&a.id, saved.revision, a.revision)
        .unwrap();
    assert_eq!(restored.title, "同名");
    assert!(s.backlinks(&b.id, false, "").unwrap().is_empty());
    let trashed = s.trash_entity(&a.id, restored.revision, true).unwrap();
    assert!(s.document(&a.id).is_err());
    assert_eq!(s.entity_page(&w.id, true, true, "").unwrap().len(), 1);
    assert!(
        s.world_search(&w.id, "同名", "exact", true, "")
            .unwrap()
            .iter()
            .all(|e| e.id != a.id)
    );
    let recovered = s.trash_entity(&a.id, trashed.revision, false).unwrap();
    assert_eq!(recovered.id, a.id);
    assert!(recovered.revision > trashed.revision);
    assert!(s.entity_revisions(&a.id, -1).unwrap().len() >= 5);
    let mut invalid = recovered;
    invalid.template_version = 99;
    assert!(s.save_entity(invalid).is_err());
}
#[test]
fn relation_scope_sources_direction_and_bounded_pages() {
    let mut s = store();
    let w = s.create_world("甲").unwrap();
    let x = s.create_world("乙").unwrap();
    let a = approved(&mut s, &w.id, "person", "甲角色");
    let b = approved(&mut s, &w.id, "organization", "组织");
    let c = approved(&mut s, &x.id, "person", "跨世界");
    let source = approved(&mut s, &w.id, "note", "资料来源");
    let kind = s.create_relation_type(&w.id, "效忠", "臣属", true).unwrap();
    assert!(s.create_relation(&a.id, &c.id, &kind.id, "", "").is_err());
    assert!(
        s.create_relation(&a.id, "missing", &kind.id, "", "")
            .is_err()
    );
    for _ in 0..55 {
        s.create_relation(&a.id, &b.id, &kind.id, &source.id, "作者记录")
            .unwrap();
    }
    let first = s.relations(&b.id, &kind.id, false, "").unwrap();
    assert_eq!(first.len(), 50);
    assert_eq!(first[0].inverse_label, "臣属");
    assert_eq!(
        s.relations(&b.id, &kind.id, false, &first.last().unwrap().id)
            .unwrap()
            .len(),
        5
    );
    assert!(matches!(
        s.trash_entity(&source.id, source.revision, true),
        Err(StoreError::Referenced)
    ));
    let mut hidden = source;
    hidden.author_secret = true;
    s.save_entity(hidden).unwrap();
    assert!(s.relations(&b.id, &kind.id, false, "").unwrap().is_empty());
    assert_eq!(s.relations(&b.id, &kind.id, true, "").unwrap().len(), 50);
    s.remove_relation(&first[0].id).unwrap();
    assert!(
        s.relations(&a.id, "", true, "")
            .unwrap()
            .iter()
            .all(|r| r.id != first[0].id)
    );
}
#[test]
fn event_uncertainty_links_cycle_rollback_timeline_and_revision_restore() {
    let mut s = store();
    let w = s.create_world("历史").unwrap();
    let a = approved(&mut s, &w.id, "event", "建城");
    let b = approved(&mut s, &w.id, "event", "迁都");
    let place = approved(&mut s, &w.id, "place", "长安");
    let actor = approved(&mut s, &w.id, "person", "人物");
    assert_eq!(s.world_event(&a.id).unwrap().precision, "unknown");
    assert_eq!(s.world_event(&a.id).unwrap().chronology, None);
    let mut detail = s.world_event(&a.id).unwrap();
    detail.precision = "approximate".into();
    detail.date_label = "约在星历三百年".into();
    detail.chronology = Some(300);
    detail.place_id = place.id.clone();
    detail.participants = vec![actor.id.clone()];
    detail.source_id = actor.id.clone();
    s.save_world_event(detail.clone(), a.revision).unwrap();
    let a_revision = s.entity(&a.id).unwrap().revision;
    let mut later = s.world_event(&b.id).unwrap();
    later.predecessors = vec![a.id.clone()];
    s.save_world_event(later, b.revision).unwrap();
    assert_eq!(s.timeline(&w.id, false, "").unwrap()[0].entity_id, a.id);
    assert_eq!(s.backlinks(&actor.id, false, "").unwrap()[0].id, a.id);
    detail.predecessors = vec![b.id.clone()];
    detail.date_label = "不能提交".into();
    assert!(matches!(
        s.save_world_event(detail, a_revision),
        Err(StoreError::Cycle)
    ));
    assert_eq!(s.world_event(&a.id).unwrap().date_label, "约在星历三百年");
    assert_eq!(s.entity(&a.id).unwrap().revision, a_revision);
    s.restore_entity_revision(&a.id, a_revision, a.revision)
        .unwrap();
    assert_eq!(s.world_event(&a.id).unwrap().precision, "unknown");
    assert!(s.world_event(&a.id).unwrap().participants.is_empty());
    let mut hidden = s.entity(&actor.id).unwrap();
    hidden.author_secret = true;
    s.save_entity(hidden).unwrap();
    let mut data = s.world_event(&b.id).unwrap();
    data.participants = vec![actor.id];
    s.save_world_event(data, s.entity(&b.id).unwrap().revision)
        .unwrap();
    assert!(
        s.timeline(&w.id, false, "")
            .unwrap()
            .iter()
            .all(|e| e.participants.is_empty())
    );
}
#[test]
fn chinese_alias_search_visibility_rebuild_assets_and_backup() {
    let mut s = store();
    let w = s.create_world("测试").unwrap();
    let other = s.create_world("隔离").unwrap();
    let mut e = approved(&mut s, &w.id, "person", "名字");
    e.aliases = vec!["长安城𠮷".into(), "é".into()];
    e.summary = "简介星海".into();
    e.tags = vec!["王族".into()];
    e.body = "原始正文𠮷\0é".into();
    e.fact_kind = "rumor".into();
    let e = s.save_entity(e).unwrap();
    approved(&mut s, &other.id, "person", "长安城𠮷");
    for query in ["长", "长安", "长安城", "𠮷", "é", "星海", "王族"] {
        let found = s.world_search(&w.id, query, "full", false, "").unwrap();
        assert_eq!(found.len(), 1, "{query}");
        assert_eq!(found[0].id, e.id);
    }
    assert_eq!(e.canon_status, "approved");
    assert_eq!(e.fact_kind, "rumor");
    let mut secret = s.create_entity(&w.id, "note", "长安城秘密").unwrap();
    secret.author_secret = true;
    s.save_entity(secret).unwrap();
    assert_eq!(
        s.world_search(&w.id, "长安城", "full", false, "")
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        s.world_search(&w.id, "长安城", "full", true, "")
            .unwrap()
            .len(),
        2
    );
    assert!(s.search("秘密", "entity", &w.id).unwrap().is_empty());
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("asset.txt");
    std::fs::write(&file, "附件𠮷").unwrap();
    let asset = s
        .import_asset(&e.id, "附件.txt", "text/plain", &file)
        .unwrap();
    let registry: i64 = s
        .conn
        .query_row(
            "SELECT id FROM search_documents WHERE object_id=?1",
            [&e.id],
            |r| r.get(0),
        )
        .unwrap();
    let before = s.world_search(&w.id, "长安", "full", false, "").unwrap();
    s.rebuild_search().unwrap();
    let after = s.world_search(&w.id, "长安", "full", false, "").unwrap();
    assert_eq!(before[0].id, after[0].id);
    assert_eq!(s.assets(&e.id).unwrap()[0].id, asset.id);
    assert_eq!(
        registry,
        s.conn
            .query_row::<i64, _, _>(
                "SELECT id FROM search_documents WHERE object_id=?1",
                [&e.id],
                |r| r.get(0)
            )
            .unwrap()
    );
    let plan=s.conn.prepare("EXPLAIN QUERY PLAN SELECT entity_id FROM entity_names WHERE world_id=?1 AND name_norm=?2").unwrap().query_map([&w.id,"长安城𠮷"],|r|r.get::<_,String>(3)).unwrap().collect::<rusqlite::Result<Vec<_>>>().unwrap().join(" ");
    assert!(plan.contains("entity_names_lookup"));
    let backup = dir.path().join("backup.db");
    s.backup(&backup).unwrap();
    s.remove_asset(&asset.id).unwrap();
    s.restore(&backup).unwrap();
    assert_eq!(s.assets(&e.id).unwrap().len(), 1);
    assert_eq!(s.entity(&e.id).unwrap().body, "原始正文𠮷\0é");
}
