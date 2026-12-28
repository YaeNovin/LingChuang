//! Deterministic local world-search correctness and cost probe; no device claims.
use lingchuang_store::Store;
use rusqlite::{Connection, params};
use serde_json::json;
use std::{collections::BTreeSet, time::Instant};
fn elapsed(start: Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1000.0
}
fn main() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("world.db");
    let mut store = Store::open(&path).unwrap();
    let world = store.create_world("基准世界").unwrap();
    let other = store.create_world("隔离世界").unwrap();
    let mut expected = Vec::new();
    let started = Instant::now();
    for n in 0..1000 {
        let scope = if n < 950 { &world.id } else { &other.id };
        let mut entity = store
            .create_entity(scope, "person", &format!("角色{n:04}"))
            .unwrap();
        entity.body = format!("长安城𠮷 {}", "世界资料与正文。".repeat(40));
        entity.summary = "星海行旅".into();
        entity.aliases = vec![format!("别名{n:04}"), "café".into()];
        entity.canon_status = if n % 7 == 0 { "draft" } else { "approved" }.into();
        entity.author_secret = n % 11 == 0;
        let entity = store.save_entity(entity).unwrap();
        if scope == &world.id && entity.canon_status == "approved" && !entity.author_secret {
            expected.push(entity);
        }
    }
    let write_ms = elapsed(started);
    let mut latencies = serde_json::Map::new();
    let mut correct = 0;
    for (query, mode) in [
        ("长", "full"),
        ("长安", "full"),
        ("长安城", "full"),
        ("𠮷", "full"),
        ("café", "exact"),
        ("别名", "name"),
        ("角色0013", "exact"),
    ] {
        let expected_ids: BTreeSet<_> = expected
            .iter()
            .filter(|e| {
                let names = std::iter::once(&e.title)
                    .chain(e.aliases.iter())
                    .map(|s| lingchuang_text::nfc(s))
                    .collect::<Vec<_>>();
                match mode {
                    "exact" => names.iter().any(|s| s == query),
                    "name" => names.iter().any(|s| s.contains(query)),
                    _ => e.body.contains(query),
                }
            })
            .map(|e| e.id.clone())
            .collect();
        let mut actual = BTreeSet::new();
        let mut after = String::new();
        loop {
            let page = store
                .world_search(&world.id, query, mode, false, &after)
                .unwrap();
            if page.is_empty() {
                break;
            }
            after = page.last().unwrap().id.clone();
            actual.extend(page.into_iter().map(|e| e.id));
        }
        assert_eq!(actual, expected_ids, "{mode} {query}");
        correct += 1;
        let mut times = Vec::new();
        for _ in 0..30 {
            let now = Instant::now();
            let _ = store
                .world_search(&world.id, query, mode, false, "")
                .unwrap();
            times.push(elapsed(now));
        }
        times.sort_by(f64::total_cmp);
        latencies.insert(
            format!("{mode}:{query}"),
            json!({"p50_ms":times[15],"p95_ms":times[28],"matches":actual.len()}),
        );
    }
    let before = Instant::now();
    let rebuilt = store.rebuild_search().unwrap();
    let rebuild_ms = elapsed(before);
    let connection = Connection::open(&path).unwrap();
    let mut plans = serde_json::Map::new();
    for (name, sql, key) in [
        (
            "exact_name",
            "EXPLAIN QUERY PLAN SELECT entity_id FROM entity_names WHERE world_id=?1 AND name_norm=?2",
            "角色0013",
        ),
        (
            "short_gram",
            "EXPLAIN QUERY PLAN SELECT d.object_id FROM short_grams g JOIN search_documents d ON d.id=g.doc_rowid WHERE g.gram=?2 AND d.scope_id=?1 AND d.kind='entity'",
            "长安",
        ),
        (
            "trigram",
            "EXPLAIN QUERY PLAN SELECT d.object_id FROM search_fts JOIN search_documents d ON d.id=search_fts.rowid WHERE search_fts MATCH ?2 AND d.scope_id=?1 AND d.kind='entity'",
            "\"长安城\"",
        ),
    ] {
        let rows = connection
            .prepare(sql)
            .unwrap()
            .query_map(params![world.id, key], |r| r.get::<_, String>(3))
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap();
        plans.insert(name.into(), json!(rows));
    }
    connection
        .execute_batch("PRAGMA wal_checkpoint(TRUNCATE)")
        .unwrap();
    let output = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "build/reports/world-performance.json".into());
    if let Some(parent) = std::path::Path::new(&output).parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    let report = json!({"platform":"Windows host, not phone","entities":1000,"worlds":2,"page_size":50,"correctness_cases":correct,"correctness":"all expected IDs equal all paged results; drafts/secrets/other world excluded","write_with_revisions_ms":write_ms,"rebuild_entities":rebuilt,"rebuild_ms":rebuild_ms,"database_bytes":std::fs::metadata(&path).unwrap().len(),"latencies":latencies,"query_plans":plans});
    std::fs::write(&output, serde_json::to_vec_pretty(&report).unwrap()).unwrap();
    println!("World correctness and performance report: {output}");
}
