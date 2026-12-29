//! Reproducible synthetic host benchmark; OS file caches are not flushed.
use lingchuang_store::Store;
use lingchuang_world::atlas::{Assertion, Calendar, Span};
use serde_json::{Value, json};
use std::{path::Path, time::Instant};
fn sample(mut action: impl FnMut()) -> Value {
    let values: Vec<f64> = (0..30)
        .map(|_| {
            let t = Instant::now();
            action();
            t.elapsed().as_secs_f64() * 1000.
        })
        .collect();
    let mut sorted = values.clone();
    sorted.sort_by(f64::total_cmp);
    json!({"n":30,"p50_ms":sorted[14],"p95_ms":sorted[28],"first_ms":values[0]})
}
fn main() {
    let image = std::env::args()
        .nth(1)
        .expect("pass a valid 8192x8192 PNG fixture path");
    let dir = tempfile::tempdir().unwrap();
    let database = dir.path().join("bench.db");
    let mut s = Store::open(&database).unwrap();
    let w = s.create_world("基准世界").unwrap().id;
    let b = format!("continuity:{w}");
    let c = s
        .atlas_create_calendar(
            &w,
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
        .unwrap();
    let body = "世界资料𠮷e\u{301}👨‍👩‍👧‍👦\0正文。".repeat(8);
    let before = Instant::now();
    let mut people = Vec::new();
    for i in 0..1500 {
        let mut e = s
            .create_entity(
                &w,
                if i < 500 { "event" } else { "person" },
                &format!("资料{i}"),
            )
            .unwrap();
        e.body = body.clone();
        e.canon_status = "approved".into();
        let e = s.save_entity(e).unwrap();
        if i < 500 {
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
        people.push(e);
    }
    for e in people.iter().skip(1).take(250) {
        s.create_relation(&people[0].id, &e.id, &format!("{w}:related"), "", "")
            .unwrap();
    }
    for i in 0..1000 {
        s.atlas_save_assertion(
            &w,
            &b,
            Assertion {
                id: "".into(),
                subject_id: people[0].id.clone(),
                object_id: "".into(),
                key: "职位".into(),
                value: format!("任职{i}"),
                span: Span {
                    calendar_id: c.id.clone(),
                    precision: "exact".into(),
                    start: Some(i),
                    end: Some(i + 1),
                },
                source_id: people[1].id.clone(),
                canon_status: "approved".into(),
                fact_kind: "fact".into(),
                author_secret: false,
                revision: 0,
            },
        )
        .unwrap();
    }
    let corpus_ms = before.elapsed().as_secs_f64() * 1000.;
    let timeline = sample(|| {
        assert_eq!(
            s.atlas_timeline(&w, &b, &c.id, None, None, false, false, "")
                .unwrap()["items"]
                .as_array()
                .unwrap()
                .len(),
            50
        );
    });
    let history = sample(|| {
        assert_eq!(
            s.atlas_assertions(&w, &b, &people[0].id, &c.id, Some(501), false, "")
                .unwrap()
                .len(),
            1
        );
    });
    let graph = sample(|| {
        let g = s
            .atlas_graph(&w, &b, &people[0].id, "", "", None, false)
            .unwrap();
        assert_eq!(g["nodes"].as_array().unwrap().len(), 101);
        assert_eq!(g["truncated"], true);
    });
    let checks = sample(|| {
        s.atlas_checks(&w, &b, false, "").unwrap();
    });
    let before = Instant::now();
    let branch = s.atlas_fork(&w, &b, "基准分叉").unwrap();
    let fork_ms = before.elapsed().as_secs_f64() * 1000.;
    let frozen_graph = sample(|| {
        s.atlas_graph(&w, &branch, &people[0].id, "", "", None, false)
            .unwrap();
    });
    let before = Instant::now();
    let mut next = String::new();
    let mut count = 0;
    loop {
        let page = s
            .atlas_timeline(&w, &b, &c.id, None, None, false, false, &next)
            .unwrap();
        count += page["items"].as_array().unwrap().len();
        if page["has_more"] == false {
            break;
        }
        next = page["next"].as_str().unwrap().into();
    }
    assert_eq!(count, 500);
    let pages_ms = before.elapsed().as_secs_f64() * 1000.;
    let before = Instant::now();
    let map = s
        .atlas_import_map(&w, "8192地图", Path::new(&image))
        .unwrap();
    let import_ms = before.elapsed().as_secs_f64() * 1000.;
    let before = Instant::now();
    let rebuilt = s.rebuild_search().unwrap();
    let index_ms = before.elapsed().as_secs_f64() * 1000.;
    let backup = dir.path().join("backup.db");
    let before = Instant::now();
    s.backup(&backup).unwrap();
    let backup_ms = before.elapsed().as_secs_f64() * 1000.;
    let before = Instant::now();
    s.restore(&backup).unwrap();
    let restore_ms = before.elapsed().as_secs_f64() * 1000.;
    let bytes = std::fs::metadata(&backup).unwrap().len();
    drop(s);
    let reopen = sample(|| {
        let s = Store::open(&database).unwrap();
        s.atlas_timeline(&w, &b, &c.id, None, None, false, false, "")
            .unwrap();
    });
    let s = Store::open(&database).unwrap();
    assert_eq!(s.atlas_map(&w, &b, &map, false, "").unwrap()["width"], 8192);
    println!("{}",serde_json::to_string_pretty(&json!({"scope":"release host SQLite; 30 samples each; reopen is new connection plus query, OS caches remain warm; no Android image decode or device latency","corpus":{"entities":1500,"events":500,"assertions":1000,"base_relations":250,"body_utf8_bytes_each":body.len(),"map_pixels":[8192,8192],"map_file_bytes":std::fs::metadata(&image).unwrap().len()},"corpus_build_ms":corpus_ms,"timeline_page_50":timeline,"history_point":history,"graph_101_nodes":graph,"frozen_graph_101_nodes":frozen_graph,"consistency_page_50":checks,"new_connection_and_first_timeline":reopen,"fork_ms":fork_ms,"iterate_500_events_ms":pages_ms,"map_import_storage_only_ms":import_ms,"rebuild_search_ms":index_ms,"rebuilt_documents":rebuilt,"backup_ms":backup_ms,"restore_validation_ms":restore_ms,"backup_bytes":bytes})).unwrap());
}
