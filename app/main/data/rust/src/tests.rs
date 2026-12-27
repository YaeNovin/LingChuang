use super::*;
fn memory() -> Store {
    Store::open(Path::new(":memory:")).unwrap()
}
#[test]
fn reproduces_default_tokenizer_problem_and_indexes_short_chinese() {
    let mut s = memory();
    s.conn.execute_batch("CREATE VIRTUAL TABLE baseline USING fts5(body); INSERT INTO baseline VALUES('主角走进长安城，遇见欧阳明。');").unwrap();
    let count: i64 = s
        .conn
        .query_row(
            "SELECT count(*) FROM baseline WHERE baseline MATCH '长安'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(count, 0);
    let p = s.create_project("测试").unwrap();
    let d = s.documents("chapter", &p.id).unwrap().remove(0);
    s.save_document(
        &d.id,
        0,
        &d.title,
        "主角走进长安城，遇见欧阳明。𠮷 e\u{301} 👨‍👩‍👧‍👦 100% a_b \"quote\"",
    )
    .unwrap();
    for q in [
        "长",
        "长安",
        "长安城",
        "欧阳明",
        "𠮷",
        "é",
        "👨‍👩‍👧‍👦",
        "100%",
        "a_b",
        "\"quote\"",
    ] {
        assert_eq!(s.search(q, "chapter", &p.id).unwrap().len(), 1, "{q}");
    }
    assert_eq!(
        s.search("长安", "chapter", &p.id).unwrap()[0].route,
        "short-gram-index"
    );
    assert_eq!(
        s.search("长安城", "chapter", &p.id).unwrap()[0].route,
        "fts5-trigram"
    );
    let plan: String = s
        .conn
        .query_row(
            "EXPLAIN QUERY PLAN SELECT doc_rowid FROM short_grams WHERE gram='长安'",
            [],
            |r| r.get(3),
        )
        .unwrap();
    assert!(plan.contains("PRIMARY KEY"), "{plan}");
    assert!(s.search("' OR 1=1 --", "", "").unwrap().is_empty());
}
#[test]
fn revision_scope_raw_text_and_index_update_are_atomic() {
    let mut s = memory();
    let a = s.create_project("甲").unwrap();
    let b = s.create_project("乙").unwrap();
    let d = s.documents("chapter", &a.id).unwrap().remove(0);
    let saved = s
        .save_document(&d.id, 0, &d.title, "𠮷 café e\u{301}")
        .unwrap();
    assert!(s.search("café", "chapter", &b.id).unwrap().is_empty());
    assert!(matches!(
        s.save_document(&d.id, 0, &d.title, "错误覆盖"),
        Err(StoreError::Conflict)
    ));
    assert_eq!(s.document(&d.id).unwrap().body, "𠮷 café e\u{301}");
    s.save_document(&d.id, saved.revision, &d.title, "现在是洛阳城")
        .unwrap();
    assert!(s.search("café", "", "").unwrap().is_empty());
    assert_eq!(s.search("洛阳", "", "").unwrap().len(), 1);
}
#[test]
fn backups_are_consistent_and_future_versions_never_reset() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("app.db");
    let backup = dir.path().join("backup.db");
    let mut s = Store::open(&path).unwrap();
    s.create_project("备份前").unwrap();
    s.backup(&backup).unwrap();
    s.create_project("备份后").unwrap();
    s.restore(&backup).unwrap();
    assert_eq!(s.projects().unwrap().len(), 1);
    let wrong = dir.path().join("wrong.db");
    Connection::open(&wrong).unwrap();
    assert!(s.restore(&wrong).is_err());
    assert_eq!(s.projects().unwrap().len(), 1);
    let malformed = dir.path().join("malformed.db");
    let c = Connection::open(&malformed).unwrap();
    c.pragma_update(None, "application_id", APPLICATION_ID)
        .unwrap();
    c.pragma_update(None, "user_version", 1).unwrap();
    c.execute_batch("CREATE TABLE messages(id TEXT);").unwrap();
    drop(c);
    assert!(matches!(
        s.restore(&malformed),
        Err(StoreError::WrongDatabase)
    ));
    assert_eq!(s.projects().unwrap()[0].title, "备份前");
    s.conn.pragma_update(None, "user_version", 999).unwrap();
    drop(s);
    assert!(matches!(Store::open(&path), Err(StoreError::WrongDatabase)));
    let c = Connection::open(path).unwrap();
    assert_eq!(
        c.query_row("SELECT title FROM projects", [], |r| r.get::<_, String>(0))
            .unwrap(),
        "备份前"
    );
}
#[test]
fn interrupted_streams_reopen_and_provider_schema_has_no_key() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("chat.db");
    let mut s = Store::open(&path).unwrap();
    let c = s.create_conversation().unwrap();
    let reply = s.begin_turn(&c.id, "你好𠮷", "run").unwrap();
    s.save_reply(&reply, "部分👨‍👩‍👧‍👦", "streaming", "").unwrap();
    drop(s);
    let s = Store::open(&path).unwrap();
    let m = s.messages(&c.id).unwrap();
    assert_eq!(m[1].status, "interrupted");
    assert_eq!(m[1].body, "部分👨‍👩‍👧‍👦");
    let columns: String = s
        .conn
        .query_row(
            "SELECT sql FROM sqlite_master WHERE name='provider'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(!columns.contains("key"));
}
#[test]
fn nul_and_normalized_highlights_preserve_utf16_positions() {
    let mut s = memory();
    let p = s.create_project("Unicode").unwrap();
    let d = s.documents("chapter", &p.id).unwrap().remove(0);
    s.save_document(&d.id, 0, &d.title, "𠮷 cafe\u{301} a\0b 长安城")
        .unwrap();
    let h = s.search("café", "", "").unwrap().remove(0);
    assert_eq!((h.start_utf16, h.end_utf16), (3, 8));
    assert_eq!(s.search("a\0b", "", "").unwrap()[0].route, "literal-scan");
    assert_eq!(s.search("长安城", "", "").unwrap().len(), 1);
}
