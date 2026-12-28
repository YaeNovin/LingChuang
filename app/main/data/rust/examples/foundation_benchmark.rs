//! Reproducible host benchmark; results do not claim phone performance.
use lingchuang_store::Store;
use std::{path::PathBuf, time::Instant};
fn millis(start: Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1000.0
}
fn main() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("benchmark.db");
    let mut store = Store::open(&path).unwrap();
    let project = store.create_project("基准语料").unwrap();
    let body = format!(
        "长安城 𠮷 cafe\u{301}\n{}",
        "世界设定与写作资料。".repeat(150)
    );
    let started = Instant::now();
    for n in 0..500 {
        let doc = store
            .create_document(&project.id, "chapter", &format!("第{n}章"))
            .unwrap();
        store
            .save_document(&doc.id, 0, &doc.title, &format!("{body} {n}"))
            .unwrap();
    }
    let indexing_ms = millis(started);
    let mut short = Vec::new();
    let mut trigram = Vec::new();
    for _ in 0..25 {
        let now = Instant::now();
        assert_eq!(
            store.search("长安", "chapter", &project.id).unwrap().len(),
            100
        );
        short.push(millis(now));
        let now = Instant::now();
        assert_eq!(
            store
                .search("长安城", "chapter", &project.id)
                .unwrap()
                .len(),
            100
        );
        trigram.push(millis(now));
    }
    short.sort_by(f64::total_cmp);
    trigram.sort_by(f64::total_cmp);
    let now = Instant::now();
    let mut after = String::new();
    let mut count = 0;
    loop {
        let page = store.document_page("chapter", &project.id, &after).unwrap();
        if page.is_empty() {
            break;
        }
        count += page.len();
        after = page.last().unwrap().id.clone();
        assert!(page.iter().all(|d| d.body.chars().count() <= 160));
    }
    let page_ms = millis(now);
    assert_eq!(count, 501);
    let note = directory.path().join("note.txt");
    std::fs::write(&note, vec![b'x'; 1024 * 1024]).unwrap();
    let owner = store.documents("chapter", &project.id).unwrap()[0]
        .id
        .clone();
    store
        .import_asset(&owner, "note.txt", "text/plain", &note)
        .unwrap();
    let now = Instant::now();
    store.backup(&directory.path().join("backup.db")).unwrap();
    let backup_ms = millis(now);
    let long = format!("𠮷e\u{301}{}", "长文内容".repeat(125000));
    let now = Instant::now();
    for _ in 0..100 {
        assert_eq!(lingchuang_text::find(&long, "𠮷", 1)[0].start_utf16, 0);
    }
    let early_find_ms = millis(now) / 100.0;
    let report = serde_json::json!({"platform":"Windows host, not phone","documents":501,"body_utf8_bytes_each":body.len(),"indexing_ms":indexing_ms,"short_search_p50_ms":short[12],"short_search_p95_ms":short[23],"trigram_search_p50_ms":trigram[12],"trigram_search_p95_ms":trigram[23],"page_all_ms":page_ms,"page_size":100,"preview_scalar_limit":160,"backup_with_1MiB_asset_ms":backup_ms,"early_find_1_5MiB_mean_ms":early_find_ms,"database_bytes":std::fs::metadata(&path).unwrap().len()});
    let output = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("build/reports/foundation-performance.json"));
    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(output, serde_json::to_vec_pretty(&report).unwrap()).unwrap();
    println!("{report}");
}
