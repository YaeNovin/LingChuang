use super::*;
fn memory() -> Store {
    Store::open(Path::new(":memory:")).unwrap()
}
#[test]
fn v1_migration_and_asset_backup_restore_are_consistent() {
    let dir = tempfile::tempdir().unwrap();
    let old = dir.path().join("v1.db");
    let conn = Connection::open(&old).unwrap();
    conn.execute_batch(include_str!("schema.sql")).unwrap();
    conn.pragma_update(None, "application_id", APPLICATION_ID)
        .unwrap();
    conn.pragma_update(None, "user_version", 1).unwrap();
    conn.execute("INSERT INTO projects VALUES('old','迁移前')", [])
        .unwrap();
    conn.execute(
        "INSERT INTO chapters(id,project_id,title,body) VALUES('chapter','old','第一章','原始𠮷é')",
        [],
    )
    .unwrap();
    let tx = conn.unchecked_transaction().unwrap();
    index_document(&tx, "chapter", "chapter", "old", "第一章", "原始𠮷é").unwrap();
    tx.commit().unwrap();
    drop(conn);
    let mut s = Store::open(&old).unwrap();
    assert_eq!(s.document("chapter").unwrap().body, "原始𠮷é");
    assert_eq!(
        s.conn
            .pragma_query_value::<i64, _>(None, "user_version", |r| r.get(0))
            .unwrap(),
        migration::VERSION
    );
    let file = dir.path().join("note.txt");
    std::fs::write(&file, "资料𠮷\0é").unwrap();
    let asset = s
        .import_asset("chapter", "资料.txt", "text/plain", &file)
        .unwrap();
    assert!(
        s.import_asset("missing", "资料.txt", "text/plain", &file)
            .is_err()
    );
    assert!(
        s.import_asset("chapter", "../escape", "text/plain", &file)
            .is_err()
    );
    let backup = dir.path().join("backup.db");
    s.backup(&backup).unwrap();
    s.remove_asset(&asset.id).unwrap();
    s.save_document("chapter", 0, "第一章", "后来修改").unwrap();
    s.restore(&backup).unwrap();
    assert_eq!(s.document("chapter").unwrap().body, "原始𠮷é");
    assert_eq!(s.assets("chapter").unwrap().len(), 1);
    let out = dir.path().join("out.txt");
    s.export_asset(&asset.id, &out).unwrap();
    assert_eq!(std::fs::read(out).unwrap(), std::fs::read(file).unwrap());
    assert!(s.backup(&old).is_err());
    assert!(s.restore(&old).is_err());
    let huge = dir.path().join("huge.txt");
    std::fs::write(&huge, vec![b'x'; MAX_ASSET_BYTES + 1]).unwrap();
    assert!(
        s.import_asset("chapter", "huge.txt", "text/plain", &huge)
            .is_err()
    );
    assert_eq!(s.assets("chapter").unwrap().len(), 1);
}
#[test]
fn failed_index_write_rolls_back_body_revision_and_index() {
    let mut s = memory();
    let project = s.create_project("事务").unwrap();
    let doc = s.documents("chapter", &project.id).unwrap().remove(0);
    s.conn.execute_batch("CREATE TRIGGER injected_failure BEFORE INSERT ON short_grams WHEN new.gram='坏' BEGIN SELECT RAISE(ABORT,'fixture failure'); END;").unwrap();
    assert!(s.save_document(&doc.id, 0, &doc.title, "坏数据").is_err());
    let unchanged = s.document(&doc.id).unwrap();
    assert_eq!(unchanged.revision, 0);
    assert!(unchanged.body.is_empty());
    assert!(s.search("坏", "chapter", &project.id).unwrap().is_empty());
}
#[test]
fn paged_messages_and_previews_are_bounded_and_retries_do_not_duplicate_user() {
    let mut s = memory();
    let project = s.create_project("分页").unwrap();
    let doc = s.documents("chapter", &project.id).unwrap().remove(0);
    s.save_document(&doc.id, 0, &doc.title, &"𠮷".repeat(3000))
        .unwrap();
    assert_eq!(
        s.documents("chapter", &project.id).unwrap()[0]
            .body
            .chars()
            .count(),
        160
    );
    assert_eq!(s.document(&doc.id).unwrap().body.chars().count(), 3000);
    let c = s.create_conversation().unwrap();
    let p = Provider {
        base_url: "https://provider.example/v1".into(),
        model: "fixture".into(),
        ..Provider::default()
    };
    for i in 0..70 {
        let run = format!("run-{i}");
        let turn = s.prepare_turn(&c.id, Some("询问"), &run, &p).unwrap();
        s.save_reply(&turn.message_id, "已完成", "complete", "")
            .unwrap();
    }
    let newest = s.message_page(&c.id, 0, 40).unwrap();
    assert_eq!(newest.len(), 40);
    let older = s.message_page(&c.id, newest[0].0, 40).unwrap();
    assert_eq!(older.len(), 40);
    assert!(older.last().unwrap().0 < newest[0].0);
    let retry = s.prepare_turn(&c.id, None, "retry", &p).unwrap();
    assert_eq!(retry.request.last().unwrap().0, "user");
    assert!(retry.request.len() <= 64);
    s.save_attempt(&retry.message_id, "新回复", "complete", "", 10, 20)
        .unwrap();
    assert_eq!(s.attempt("retry").unwrap().retry_of, "run-69");
    let users: i64 = s
        .conn
        .query_row("SELECT count(*) FROM messages WHERE role='user'", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(users, 70);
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
