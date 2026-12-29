//! Reproducible host-only writing benchmark. No network or model service.
use lingchuang_store::Store;
use serde_json::json;
use std::time::Instant;
fn sample(mut f: impl FnMut()) -> serde_json::Value {
    let mut values = Vec::new();
    for _ in 0..30 {
        let t = Instant::now();
        f();
        values.push(t.elapsed().as_secs_f64() * 1000.0)
    }
    values.sort_by(f64::total_cmp);
    json!({"samples":30,"p50_ms":values[15],"p95_ms":values[28]})
}
fn main() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("writing.db");
    let mut s = Store::open(&path).unwrap();
    let p = s.create_project("固定宿主作品").unwrap();
    let book = s.books(&p.id).unwrap().remove(0);
    let raw = "中文𠮷 e\u{301} 👨‍👩‍👧‍👦\0原文与世界资料。\n".repeat(32);
    let initial = s.book_chapters(&book.id, "").unwrap().remove(0);
    s.save_document(&initial.id, initial.revision, &initial.title, &raw)
        .unwrap();
    let start = Instant::now();
    for i in 0..300 {
        let item = s
            .create_writing_item(
                &book.id,
                if i % 2 == 0 { "chapter" } else { "note" },
                &format!("条目{i}"),
                "",
            )
            .unwrap();
        s.save_document(&item.id, 0, &item.title, &raw).unwrap();
    }
    let write = start.elapsed().as_secs_f64() * 1000.0;
    let chapter = s.book_chapters(&book.id, "").unwrap().remove(0);
    let chapters = sample(|| {
        assert_eq!(
            s.writing_page(&book.id, "chapter", false, "")
                .unwrap()
                .len(),
            100
        )
    });
    let notes = sample(|| {
        assert_eq!(
            s.writing_page(&book.id, "note", false, "").unwrap().len(),
            100
        )
    });
    let snapshots = sample(|| {
        s.prepare_writing_job(&chapter.id, chapter.revision, "rewrite", 0, 2, "")
            .unwrap();
    });
    let world = s.create_world("基准世界").unwrap();
    let mut entity = s.create_entity(&world.id, "person", "基准角色").unwrap();
    entity.body = raw.repeat(16);
    entity.canon_status = "approved".into();
    let entity = s.save_entity(entity).unwrap();
    let contexts = sample(|| {
        let b = s
            .build_context(
                &world.id,
                std::slice::from_ref(&entity.id),
                4096,
                false,
                false,
            )
            .unwrap();
        assert!(b.used_bytes <= 4096 && b.sources[0].truncated);
    });
    let before = Instant::now();
    let mut count = 0usize;
    for kind in ["chapter", "note"] {
        let mut after = String::new();
        loop {
            let page = s.writing_page(&book.id, kind, false, &after).unwrap();
            if page.is_empty() {
                break;
            }
            after = page.last().unwrap().id.clone();
            count += page.len();
        }
    }
    let page_ms = before.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(count, 301);
    let backup = dir.path().join("backup.db");
    let start = Instant::now();
    s.backup(&backup).unwrap();
    let backup_ms = start.elapsed().as_secs_f64() * 1000.0;
    let bytes = std::fs::metadata(&backup).unwrap().len();
    println!("{}",serde_json::to_string_pretty(&json!({"environment":{"os":std::env::consts::OS,"arch":std::env::consts::ARCH,"scope":"host warm SQLite queries; synthetic corpus; not Android latency"},"corpus":{"created_items":300,"all_chapters_and_notes":count,"body_utf8_bytes":raw.len()},"write_with_revisions_and_indexes_ms":write,"first_100_chapters":chapters,"first_100_notes":notes,"prepare_shared_revision_snapshot":snapshots,"context_4096_byte_budget":contexts,"iterate_all_301_items_ms":page_ms,"backup_ms":backup_ms,"backup_bytes":bytes})).unwrap());
}
