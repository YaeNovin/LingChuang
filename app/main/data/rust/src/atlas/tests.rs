use super::*;
fn setup() -> (Store, String, String, Entity, Entity) {
    let mut s = Store::open(Path::new(":memory:")).unwrap();
    let w = s.create_world("测试世界").unwrap();
    let b = format!("continuity:{}", w.id);
    let a = s.create_entity(&w.id, "person", "角色𠮷").unwrap();
    let a = s
        .save_entity(Entity {
            canon_status: "approved".into(),
            ..a
        })
        .unwrap();
    let e = s.create_entity(&w.id, "event", "事件").unwrap();
    let e = s
        .save_entity(Entity {
            canon_status: "approved".into(),
            ..e
        })
        .unwrap();
    (s, w.id, b, a, e)
}
fn cal(s: &mut Store, w: &str) -> Calendar {
    s.atlas_create_calendar(
        w,
        Calendar {
            id: "".into(),
            world_id: "".into(),
            title: "星历".into(),
            era: "星元".into(),
            months: vec![30; 12],
            leap_every: 4,
            leap_month: 12,
            epoch_day: Some(0),
        },
    )
    .unwrap()
}
fn assertion(a: &Entity, c: &Calendar, value: &str) -> Assertion {
    Assertion {
        id: "".into(),
        subject_id: a.id.clone(),
        object_id: "".into(),
        key: "职务".into(),
        value: value.into(),
        span: Span {
            calendar_id: c.id.clone(),
            precision: "exact".into(),
            start: Some(0),
            end: Some(10),
        },
        source_id: "".into(),
        canon_status: "approved".into(),
        fact_kind: "fact".into(),
        author_secret: false,
        revision: 0,
    }
}
#[test]
fn calendars_ranges_dates_history_and_branches_survive_backup() {
    let (mut s, w, b, a, e) = setup();
    let c = cal(&mut s, &w);
    let saved = s
        .atlas_save_assertion(&w, &b, assertion(&a, &c, "学者"))
        .unwrap();
    s.atlas_save_date(&w, &b, &e.id, -1, saved.span.clone())
        .unwrap();
    assert_eq!(
        s.atlas_timeline(&w, &b, &c.id, Some(1), Some(2), false, false, "")
            .unwrap()["items"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert!(
        s.atlas_save_date(&w, &b, &e.id, -1, saved.span.clone())
            .is_err()
    );
    let fork = s.atlas_fork(&w, &b, "平行线").unwrap();
    let mut changed = saved.clone();
    changed.value = "国王".into();
    s.atlas_save_assertion(&w, &b, changed).unwrap();
    assert_eq!(
        s.atlas_assertions(&w, &fork, &a.id, &c.id, Some(1), false, "")
            .unwrap()[0]
            .value,
        "学者"
    );
    let mut copy = s
        .atlas_assertions(&w, &fork, &a.id, &c.id, Some(1), false, "")
        .unwrap()
        .remove(0);
    copy.value = "流亡者".into();
    s.atlas_save_assertion(&w, &fork, copy).unwrap();
    assert_eq!(
        s.atlas_assertions(&w, &b, &a.id, &c.id, Some(1), false, "")
            .unwrap()[0]
            .value,
        "国王"
    );
    s.save_entity(Entity {
        title: "已改名".into(),
        ..a.clone()
    })
    .unwrap();
    assert_eq!(
        s.atlas_entity(&w, &fork, &a.id, false).unwrap()["title"],
        "角色𠮷"
    );
    let path = tempfile::NamedTempFile::new().unwrap();
    s.backup(path.path()).unwrap();
    s.restore(path.path()).unwrap();
    assert_eq!(
        s.atlas_entity(&w, &fork, &a.id, false).unwrap()["title"],
        "角色𠮷"
    );
}
#[test]
fn scope_visibility_graph_and_checks_are_bounded() {
    let (mut s, w, b, a, e) = setup();
    let c = cal(&mut s, &w);
    let other = s.create_world("别的世界").unwrap();
    assert!(s.atlas_entity(&other.id, &b, &a.id, true).is_err());
    let hidden = s.create_entity(&w, "person", "秘密").unwrap();
    s.create_relation(&a.id, &hidden.id, &format!("{w}:related"), "", "")
        .unwrap();
    s.create_relation(&a.id, &e.id, &format!("{w}:related"), "", "")
        .unwrap();
    let graph = s.atlas_graph(&w, &b, &a.id, "", "", None, false).unwrap();
    assert_eq!(graph["nodes"].as_array().unwrap().len(), 2);
    assert!(!encode(&graph).unwrap().contains("秘密"));
    let mut x = assertion(&a, &c, "学者");
    s.atlas_save_assertion(&w, &b, x.clone()).unwrap();
    x.value = "国王".into();
    s.atlas_save_assertion(&w, &b, x).unwrap();
    let checks = s.atlas_checks(&w, &b, false, "").unwrap();
    assert!(encode(&checks).unwrap().contains("overlapping_values"));
    let historical = s
        .atlas_graph(&w, &b, &a.id, "", &c.id, Some(5), false)
        .unwrap();
    assert!(historical["edges"].as_array().unwrap().is_empty());
    let mut x = assertion(&a, &c, "隐藏关系");
    x.object_id = hidden.id.clone();
    s.atlas_save_assertion(&w, &b, x).unwrap();
    assert_eq!(
        s.atlas_assertions(&w, &b, &a.id, "", None, false, "")
            .unwrap()
            .len(),
        2
    );
    assert!(s.trash_entity(&a.id, a.revision, true).is_err());
    assert!(s.atlas_command(r#"{"op":"sql","world":"x"}"#).is_err());
}
#[test]
fn map_metadata_layers_markers_viewport_and_restore_are_checked() {
    let (mut s, w, b, a, _) = setup();
    let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    bytes.extend(8192u32.to_be_bytes());
    bytes.extend(8192u32.to_be_bytes());
    bytes.extend([8, 2, 0, 0, 0]);
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(file.path(), &bytes).unwrap();
    let map = s.atlas_import_map(&w, "大地图", file.path()).unwrap();
    let info = s.atlas_map(&w, &b, &map, false, "").unwrap();
    let layer = info["layers"][0]["id"].as_str().unwrap();
    s.atlas_marker(&w, &b, &map, layer, &a.id, 0.25, 0.75)
        .unwrap();
    let view = Viewport {
        x: 0.25,
        y: 0.75,
        zoom: 4.0,
        rotation: 90,
    };
    s.atlas_viewport(&w, &map, 0, view).unwrap();
    assert!(s.atlas_viewport(&w, &map, 0, view).is_err());
    assert!(
        s.atlas_marker(&w, &b, &map, layer, &a.id, f64::NAN, 0.5)
            .is_err()
    );
    assert_eq!(
        s.atlas_map(&w, &b, &map, false, "").unwrap()["markers"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    s.atlas_layer(&w, &map, layer, "默认标记", false).unwrap();
    assert!(
        s.atlas_map(&w, &b, &map, false, "").unwrap()["markers"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    let export = tempfile::NamedTempFile::new().unwrap();
    s.atlas_export_map(&w, &map, export.path()).unwrap();
    assert_eq!(std::fs::read(export.path()).unwrap(), bytes);
    let backup = tempfile::NamedTempFile::new().unwrap();
    s.backup(backup.path()).unwrap();
    s.restore(backup.path()).unwrap();
    assert_eq!(
        s.atlas_map(&w, &b, &map, false, "").unwrap()["viewport"]["rotation"],
        90
    );
}

#[test]
fn timeline_pages_keep_calendar_groups_visibility_and_original_dates() {
    let (mut s, w, b, _, first) = setup();
    let c = cal(&mut s, &w);
    for i in 0..62 {
        let e = if i == 0 {
            first.clone()
        } else {
            s.create_entity(&w, "event", &format!("事件{i}")).unwrap()
        };
        let e = s
            .save_entity(Entity {
                canon_status: "approved".into(),
                author_secret: i < 5,
                ..e
            })
            .unwrap();
        s.atlas_save_date(
            &w,
            &b,
            &e.id,
            -1,
            Span {
                calendar_id: c.id.clone(),
                precision: "exact".into(),
                start: Some(i),
                end: Some(i + 1),
            },
        )
        .unwrap();
    }
    let page = s
        .atlas_timeline(&w, &b, &c.id, None, None, true, false, "")
        .unwrap();
    assert_eq!(page["items"].as_array().unwrap().len(), 50);
    assert_eq!(page["items"][0]["start_date"]["day"], 6);
    let next = s
        .atlas_timeline(
            &w,
            &b,
            &c.id,
            None,
            None,
            true,
            false,
            page["next"].as_str().unwrap(),
        )
        .unwrap();
    assert_eq!(next["items"].as_array().unwrap().len(), 7);
    assert_eq!(next["has_more"], false);
    assert!(
        s.atlas_timeline(&w, &b, "", Some(0), Some(1), true, false, "")
            .is_err()
    );
    let unknown = s.create_entity(&w, "event", "未知时间").unwrap();
    s.atlas_save_date(
        &w,
        &b,
        &unknown.id,
        -1,
        Span {
            calendar_id: "".into(),
            precision: "unknown".into(),
            start: None,
            end: None,
        },
    )
    .unwrap();
    let all = s
        .atlas_timeline(&w, &b, "", None, None, true, true, "")
        .unwrap();
    assert_eq!(all["items"][0]["date_label"], "时间未知");
    assert!(all["items"][0]["start_date"].is_null());
}

#[test]
fn late_conflicts_and_incoming_temporal_edges_are_not_lost() {
    let (mut s, w, b, a, e) = setup();
    let c = cal(&mut s, &w);
    for _ in 0..60 {
        s.atlas_save_assertion(&w, &b, assertion(&a, &c, "同值"))
            .unwrap();
    }
    s.conn.execute("UPDATE temporal_assertions SET value='异值' WHERE id=(SELECT max(id) FROM temporal_assertions)",[]).unwrap();
    let checks = s.atlas_checks(&w, &b, false, "").unwrap();
    assert!(
        checks["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v["rule"] == "overlapping_values")
    );
    let mut link = assertion(&a, &c, "效忠");
    link.object_id = e.id.clone();
    s.atlas_save_assertion(&w, &b, link).unwrap();
    let graph = s
        .atlas_graph(&w, &b, &e.id, "", &c.id, Some(5), false)
        .unwrap();
    assert_eq!(graph["edges"].as_array().unwrap().len(), 1);
    assert_eq!(graph["nodes"].as_array().unwrap().len(), 2);
    let graph = s
        .atlas_graph(&w, &b, &e.id, "", &c.id, Some(10), false)
        .unwrap();
    assert!(graph["edges"].as_array().unwrap().is_empty());
}

#[test]
fn large_neighborhood_and_unicode_preview_obey_budgets() {
    let (mut s, w, b, a, _) = setup();
    for i in 0..110 {
        let e = s.create_entity(&w, "person", &format!("邻居{i}")).unwrap();
        let e = s
            .save_entity(Entity {
                canon_status: "approved".into(),
                ..e
            })
            .unwrap();
        s.create_relation(&a.id, &e.id, &format!("{w}:related"), "", "")
            .unwrap();
    }
    let graph = s.atlas_graph(&w, &b, &a.id, "", "", None, false).unwrap();
    assert_eq!(graph["nodes"].as_array().unwrap().len(), 101);
    assert_eq!(graph["truncated"], true);
    let body = format!("{}👨‍👩‍👧‍👦尾", "字".repeat(2729));
    s.save_entity(Entity { body, ..a.clone() }).unwrap();
    let preview = s.atlas_entity(&w, &b, &a.id, false).unwrap();
    let text = preview["body"].as_str().unwrap();
    assert_eq!(text, "字".repeat(2729));
}

#[test]
fn v4_upgrade_and_corrupt_atlas_restore_preserve_live_data() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("old.db");
    let mut conn = Connection::open(&path).unwrap();
    conn.execute_batch(include_str!("../schema.sql")).unwrap();
    conn.execute_batch(include_str!("../migration-2.sql"))
        .unwrap();
    conn.execute_batch(include_str!("../migration-3.sql"))
        .unwrap();
    let tx = conn.transaction().unwrap();
    crate::world::initialize_migrated(&tx).unwrap();
    tx.commit().unwrap();
    conn.execute_batch(include_str!("../migration-4.sql"))
        .unwrap();
    conn.pragma_update(None, "application_id", APPLICATION_ID)
        .unwrap();
    conn.pragma_update(None, "user_version", 4).unwrap();
    // Use the v4 store format with actual world/entity data, then reopen through migration.
    let mut old = Store { conn };
    let w = old.create_world("迁移前保留").unwrap();
    let entity = old.create_entity(&w.id, "person", "完整资料").unwrap();
    drop(old);
    let mut store = Store::open(&path).unwrap();
    let b = format!("continuity:{}", w.id);
    assert_eq!(store.atlas_overview(&w.id).unwrap()["branches"][0]["id"], b);

    let backup = dir.path().join("bad.db");
    store.backup(&backup).unwrap();
    let bad = Connection::open(&backup).unwrap();
    bad.execute(
        "UPDATE world_branches SET frozen=1 WHERE world_id=?1",
        [&w.id],
    )
    .unwrap();
    drop(bad);
    assert!(store.restore(&backup).is_err());
    assert_eq!(store.entity(&entity.id).unwrap().title, "完整资料");
    store.conn.pragma_update(None, "user_version", 999).unwrap();
    drop(store);
    assert!(Store::open(&path).is_err());
}
