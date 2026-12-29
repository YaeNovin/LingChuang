use super::*;
use serde_json::json;
fn memory() -> Store {
    Store::open(Path::new(":memory:")).unwrap()
}
fn chapter(s: &mut Store) -> (Named, Book, Document) {
    let p = s.create_project("作品").unwrap();
    let b = s.books(&p.id).unwrap().remove(0);
    let d = s.book_chapters(&b.id, "").unwrap().remove(0);
    (p, b, d)
}
fn entity(s: &mut Store, world: &str, title: &str) -> Entity {
    let mut e = s.create_entity(world, "person", title).unwrap();
    e.body = "资料𠮷 e\u{301} 👨‍👩‍👧‍👦".repeat(100);
    e.canon_status = "approved".into();
    s.save_entity(e).unwrap()
}
fn complete_job(s: &mut Store, job: &WritingJob, body: &str, status: &str) -> String {
    let claim = s.claim_writing_job(&job.id).unwrap();
    let generation = id();
    let p = s.provider().unwrap();
    let turn = s
        .prepare_turn(&claim.conversation_id, Some(&claim.prompt), &generation, &p)
        .unwrap();
    s.bind_writing_generation(&job.id, Some(&generation))
        .unwrap();
    s.save_attempt(&turn.message_id, body, status, "", 17, 23)
        .unwrap();
    generation
}
#[test]
fn library_structure_order_notes_trash_covers_revisions_and_backup() {
    let mut s = memory();
    let (p, b, first) = chapter(&mut s);
    let second = s.create_book_chapter(&b.id, "第二章").unwrap();
    let ordered = s.book_chapters(&b.id, "").unwrap();
    assert_eq!(ordered[0].id, first.id);
    assert_eq!(ordered[1].id, second.id);
    s.move_writing("chapter", &second.id, true).unwrap();
    assert_eq!(s.book_chapters(&b.id, "").unwrap()[0].id, second.id);
    let v = s
        .create_writing_item(&b.id, "volume", "第一卷", "")
        .unwrap();
    let assigned = s.assign_volume(&second.id, second.revision, &v.id).unwrap();
    assert_eq!(assigned.revision, second.revision + 1);
    assert!(matches!(
        s.assign_volume(&second.id, second.revision, ""),
        Err(StoreError::Conflict)
    ));
    let other = s.create_book(&p.id, "其他书").unwrap();
    let alien = s
        .create_writing_item(&other.id, "volume", "他卷", "")
        .unwrap();
    assert!(
        s.assign_volume(&second.id, assigned.revision, &alien.id)
            .is_err()
    );
    let n = s.create_writing_item(&b.id, "note", "灵感", "").unwrap();
    let d = s.document(&n.id).unwrap();
    let body = "原文𠮷\0e\u{301}👨‍👩‍👧‍👦";
    let saved = s
        .save_document(&d.id, d.revision, "灵感便签", body)
        .unwrap();
    assert_eq!(saved.body, body);
    assert_eq!(s.search("原文", "note", &p.id).unwrap().len(), 1);
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(file.path(), "附件𠮷").unwrap();
    let a = s
        .import_asset(&d.id, "附件.txt", "text/plain", file.path())
        .unwrap();
    s.rebuild_search().unwrap();
    assert_eq!(s.search("原文", "note", &p.id).unwrap().len(), 1);
    assert_eq!(s.assets(&d.id).unwrap()[0].id, a.id);
    s.trash_writing("note", &d.id, true).unwrap();
    assert!(s.document(&d.id).is_err());
    assert!(s.search("原文", "note", &p.id).unwrap().is_empty());
    assert_eq!(s.assets(&d.id).unwrap().len(), 1);
    s.trash_writing("note", &d.id, false).unwrap();
    let d = s.document(&d.id).unwrap();
    assert_eq!(d.body, body);
    assert!(d.revision > saved.revision);
    let current = s
        .save_document(&d.id, d.revision, &d.title, "新正文")
        .unwrap();
    let restored = s
        .restore_document_revision(&d.id, current.revision, saved.revision)
        .unwrap();
    assert_eq!(restored.body, body);
    assert!(restored.revision > current.revision);
    let detail = s.book_details(&b.id).unwrap();
    let detail = s
        .save_book_details(&b.id, detail.revision, "书名", "简介", "说明")
        .unwrap();
    assert!(s.save_book_details(&b.id, 0, "冲突", "", "").is_err());
    assert_eq!(detail.revision, 1);
    let cover = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(cover.path(), [0xff, 0xd8, 0xff, 0xdb, 1, 2, 3, 0xff, 0xd9]).unwrap();
    s.set_book_cover(&b.id, cover.path()).unwrap();
    assert!(s.book_details(&b.id).unwrap().has_cover);
    s.trash_writing("volume", &v.id, true).unwrap();
    assert!(s.document(&second.id).is_err());
    s.trash_writing("volume", &v.id, false).unwrap();
    assert!(s.document(&second.id).is_ok());
    s.delete_book(&b.id).unwrap();
    assert!(s.document(&first.id).is_err());
    assert_eq!(s.writing_trash(&p.id).unwrap().len(), 1);
    assert_eq!(s.assets(&d.id).unwrap().len(), 1);
    let backup = tempfile::NamedTempFile::new().unwrap();
    s.backup(backup.path()).unwrap();
    s.trash_writing("book", &b.id, false).unwrap();
    s.restore(backup.path()).unwrap();
    assert!(s.document(&d.id).is_err());
    s.trash_writing("book", &b.id, false).unwrap();
    assert_eq!(s.document(&d.id).unwrap().body, body);
    assert!(s.book_details(&b.id).unwrap().has_cover);
    s.trash_writing("project", &p.id, true).unwrap();
    assert!(s.projects().unwrap().is_empty());
    assert!(s.document(&d.id).is_err());
    s.trash_writing("project", &p.id, false).unwrap();
    assert!(s.document(&d.id).is_ok());
}
#[test]
fn writing_pages_are_bounded_with_ordered_cursor_and_no_body_fetch() {
    let mut s = memory();
    let (_, b, _) = chapter(&mut s);
    for i in 0..103 {
        s.create_writing_item(&b.id, "note", &format!("便签{i}"), "")
            .unwrap();
    }
    let first = s.writing_page(&b.id, "note", false, "").unwrap();
    assert_eq!(first.len(), 100);
    let next = s
        .writing_page(&b.id, "note", false, &first.last().unwrap().id)
        .unwrap();
    assert_eq!(next.len(), 3);
    assert!(!first.iter().any(|a| next.iter().any(|b| a.id == b.id)));
    let plans:Vec<String>=s.conn.prepare("EXPLAIN QUERY PLAN SELECT id,title,substr(body,1,160) FROM writing_notes WHERE book_id=?1 AND kind=?2 AND trashed=0 ORDER BY position,id LIMIT 100").unwrap().query_map(params![b.id,"note"],|r|r.get(3)).unwrap().collect::<rusqlite::Result<_>>().unwrap();
    assert!(plans.iter().any(|p| p.contains("notes_book")), "{plans:?}");
}
#[test]
fn stable_text_references_move_with_unicode_and_reject_wrong_scope() {
    let mut s = memory();
    let (_, b, d) = chapter(&mut s);
    let w = s.create_world("甲").unwrap();
    let x = s.create_world("乙").unwrap();
    let e = entity(&mut s, &w.id, "名字");
    let foreign = entity(&mut s, &x.id, "异界");
    s.bind_book(&b.id, &w.id).unwrap();
    let d = s
        .save_document(&d.id, d.revision, &d.title, "a𠮷 e\u{301} 尾")
        .unwrap();
    assert!(
        s.add_text_reference(&d.id, d.revision, &e.id, 2, 3)
            .is_err()
    );
    assert!(
        s.add_text_reference(&d.id, d.revision, &foreign.id, 1, 3)
            .is_err()
    );
    let reference = s
        .add_text_reference(&d.id, d.revision, &e.id, 1, 3)
        .unwrap();
    let mut renamed = e.clone();
    renamed.title = "新名字".into();
    let renamed = s.save_entity(renamed).unwrap();
    assert_eq!(s.text_references(&d.id).unwrap()[0].title, "新名字");
    assert!(matches!(
        s.trash_entity(&e.id, renamed.revision, true),
        Err(StoreError::Referenced)
    ));
    assert!(s.bind_book(&b.id, &x.id).is_err());
    let d = s
        .save_document(&d.id, d.revision, &d.title, "前a𠮷 e\u{301} 尾")
        .unwrap();
    let refs = s.text_references(&d.id).unwrap();
    assert_eq!((refs[0].start_utf16, refs[0].end_utf16), (2, 4));
    assert_eq!(refs[0].id, reference.id);
    let d = s
        .save_document(&d.id, d.revision, &d.title, "前a好 e\u{301} 尾")
        .unwrap();
    assert!(s.text_references(&d.id).unwrap().is_empty());
    s.bind_book(&b.id, &x.id).unwrap();
    s.bind_book(&b.id, &w.id).unwrap();
    s.add_text_reference(&d.id, d.revision, &e.id, 2, 3)
        .unwrap();
    let d = s
        .save_document(&d.id, d.revision, &d.title, "前a好\u{301} e\u{301} 尾")
        .unwrap();
    assert!(s.text_references(&d.id).unwrap().is_empty());
}
#[test]
fn context_is_explicit_immutable_bounded_and_cannot_cross_world_history() {
    let mut s = memory();
    let w = s.create_world("甲").unwrap();
    let x = s.create_world("乙").unwrap();
    let mut e = entity(&mut s, &w.id, "原名");
    let foreign = entity(&mut s, &x.id, "异界");
    e.author_secret = true;
    e.fact_kind = "rumor".into();
    let e = s.save_entity(e).unwrap();
    assert!(
        s.build_context(&w.id, std::slice::from_ref(&e.id), 1024, false, false)
            .is_err()
    );
    assert!(
        s.build_context(&w.id, std::slice::from_ref(&foreign.id), 1024, true, true)
            .is_err()
    );
    let bundle = s
        .build_context(&w.id, std::slice::from_ref(&e.id), 1024, false, true)
        .unwrap();
    assert!(bundle.used_bytes <= 1024);
    assert!(bundle.sources[0].truncated);
    assert!(bundle.warnings.iter().any(|s| s.contains("作者秘密")));
    assert!(bundle.render().contains("传闻"));
    let mut edit = e.clone();
    edit.body = "修改后的新资料".into();
    s.save_entity(edit).unwrap();
    assert_eq!(
        s.context_bundle(&bundle.id).unwrap().sources[0].revision,
        e.revision
    );
    let c = s.create_conversation().unwrap();
    let p = s.provider().unwrap();
    let turn = s
        .prepare_turn(&c.id, Some("普通询问"), "plain", &p)
        .unwrap();
    assert!(turn.request.iter().all(|(_, v)| !v.contains("原名")));
    s.save_reply(&turn.message_id, "回复", "complete", "")
        .unwrap();
    s.attach_context(&c.id, &bundle.id).unwrap();
    let turn = s
        .prepare_turn(&c.id, Some("带资料"), "attached", &p)
        .unwrap();
    assert!(turn.request.iter().any(|(_, v)| v.contains("作者秘密")));
    s.save_reply(&turn.message_id, "回复", "complete", "")
        .unwrap();
    s.attach_context(&c.id, "").unwrap();
    let other = s
        .build_context(&x.id, std::slice::from_ref(&foreign.id), 1024, false, false)
        .unwrap();
    assert!(matches!(
        s.attach_context(&c.id, &other.id),
        Err(StoreError::ContextScope)
    ));
    let fresh = s.create_conversation().unwrap();
    s.attach_context(&fresh.id, &other.id).unwrap();
    let turn = s.prepare_turn(&fresh.id, Some("乙"), "b", &p).unwrap();
    assert!(turn.request.iter().all(|(_, v)| !v.contains("原名")));
}
#[test]
fn writing_suggestions_require_complete_generation_and_exact_base_and_support_undo() {
    let mut s = memory();
    let (_, _, d) = chapter(&mut s);
    let raw = "前𠮷e\u{301}👨‍👩‍👧‍👦后";
    let d = s.save_document(&d.id, 0, &d.title, raw).unwrap();
    assert!(
        s.prepare_writing_job(&d.id, d.revision, "rewrite", 2, 3, "")
            .is_err()
    );
    let job = s
        .prepare_writing_job(&d.id, d.revision, "rewrite", 1, 3, "")
        .unwrap();
    let before = s.document(&d.id).unwrap().body;
    complete_job(&mut s, &job, "替换", "complete");
    assert_eq!(s.document(&d.id).unwrap().body, before);
    let applied = s.apply_writing_job(&job.id).unwrap();
    assert_eq!(applied.body, "前替换e\u{301}👨‍👩‍👧‍👦后");
    assert!(s.apply_writing_job(&job.id).is_err());
    let restored = s.undo_writing_job(&job.id).unwrap();
    assert_eq!(restored.body, raw);
    assert!(restored.revision > applied.revision);
    let stale = s
        .prepare_writing_job(&d.id, restored.revision, "continue", 1, 1, "")
        .unwrap();
    complete_job(&mut s, &stale, "旧建议", "complete");
    let changed = s
        .save_document(&d.id, restored.revision, &d.title, "作者已修改")
        .unwrap();
    assert!(matches!(
        s.apply_writing_job(&stale.id),
        Err(StoreError::Conflict)
    ));
    assert_eq!(s.document(&d.id).unwrap().body, changed.body);
    let stopped = s
        .prepare_writing_job(&d.id, changed.revision, "continue", 0, 0, "")
        .unwrap();
    complete_job(&mut s, &stopped, "部分", "stopped");
    assert!(s.apply_writing_job(&stopped.id).is_err());
    assert_eq!(s.document(&d.id).unwrap().body, changed.body);
    let a = s
        .prepare_writing_job(&d.id, changed.revision, "complete", 0, 0, "")
        .unwrap();
    let b = s
        .prepare_writing_job(&d.id, changed.revision, "continue", 0, 0, "")
        .unwrap();
    assert_ne!(a.id, b.id);
    let bases: i64 = s
        .conn
        .query_row(
            "SELECT count(*) FROM writing_bases WHERE document_id=?1",
            [&d.id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(bases, 1);
}
fn proposal_fixture() -> (Store, Document, Entity, WritingJob, serde_json::Value) {
    let mut s = memory();
    let (_, b, d) = chapter(&mut s);
    let w = s.create_world("世界").unwrap();
    s.bind_book(&b.id, &w.id).unwrap();
    let e = entity(&mut s, &w.id, "原角色");
    let context = s
        .build_context(&w.id, std::slice::from_ref(&e.id), 8000, false, false)
        .unwrap();
    let job = s
        .prepare_writing_job(&d.id, 0, "world_proposal", 0, 0, &context.id)
        .unwrap();
    let proposal = json!({"schema_version":1,"world_id":w.id,"operations":[{"op":"create_entity","key":"new:person","kind":"person","title":"新角色","body":"草案","fields_json":"{}"},{"op":"update_entity","id":e.id,"base_revision":e.revision,"title":"改名","body":"新说明"},{"op":"link","from":e.id,"to":"new:person","type_id":format!("{}:related",w.id),"note":"关联"}]});
    complete_job(&mut s, &job, &proposal.to_string(), "complete");
    (s, d, e, job, proposal)
}
#[test]
fn world_proposals_preview_apply_and_undo_are_atomic_and_traceable() {
    let (mut s, _d, e, job, proposal) = proposal_fixture();
    let before: i64 = s
        .conn
        .query_row("SELECT count(*) FROM entries", [], |r| r.get(0))
        .unwrap();
    let preview = s.preview_world_proposal(&job.id, "").unwrap();
    assert_eq!(preview.changes.len(), 3);
    assert_eq!(s.entity(&e.id).unwrap().title, e.title);
    assert_eq!(
        s.conn
            .query_row::<i64, _, _>("SELECT count(*) FROM entries", [], |r| r.get(0))
            .unwrap(),
        before
    );
    let mut invalid = proposal.clone();
    invalid["operations"][2]["to"] = json!("new:missing");
    assert!(
        s.apply_world_proposal(&job.id, &invalid.to_string())
            .is_err()
    );
    assert_eq!(s.entity(&e.id).unwrap().title, e.title);
    assert_eq!(
        s.conn
            .query_row::<i64, _, _>("SELECT count(*) FROM entries", [], |r| r.get(0))
            .unwrap(),
        before
    );
    let receipt = s.apply_world_proposal(&job.id, "").unwrap();
    assert_eq!(
        receipt.generation_id,
        s.writing_job(&job.id).unwrap().generation_id
    );
    assert_eq!(s.entity(&e.id).unwrap().canon_status, "draft");
    assert_eq!(s.entity(&e.id).unwrap().title, "改名");
    assert!(s.apply_world_proposal(&job.id, "").is_err());
    let new_id = receipt
        .changes
        .iter()
        .find(|c| c.kind == "entity" && c.before_json.is_none())
        .unwrap()
        .object_id
        .clone();
    assert_eq!(s.entity(&new_id).unwrap().canon_status, "draft");
    assert_eq!(s.proposal_for_job(&job.id).unwrap().unwrap().id, receipt.id);
    let undone = s.undo_world_proposal(&receipt.id).unwrap();
    assert!(undone.reverted);
    assert_eq!(s.entity(&e.id).unwrap().body, e.body);
    assert!(s.entity(&new_id).is_err());
    assert_eq!(
        s.conn
            .query_row::<i64, _, _>("SELECT count(*) FROM relations", [], |r| r.get(0))
            .unwrap(),
        0
    );
    assert!(s.undo_world_proposal(&receipt.id).is_err());
}
#[test]
fn world_proposals_reject_stale_sources_and_protect_later_changes() {
    let (mut s, _, e, job, _) = proposal_fixture();
    let mut updated = e;
    updated.body = "已变更".into();
    s.save_entity(updated).unwrap();
    assert!(matches!(
        s.apply_world_proposal(&job.id, ""),
        Err(StoreError::Conflict)
    ));
    let (mut s, _, e, job, _) = proposal_fixture();
    let receipt = s.apply_world_proposal(&job.id, "").unwrap();
    let mut current = s.entity(&e.id).unwrap();
    current.body = "后续编辑".into();
    s.save_entity(current).unwrap();
    assert!(matches!(
        s.undo_world_proposal(&receipt.id),
        Err(StoreError::Conflict)
    ));
    assert_eq!(s.entity(&e.id).unwrap().body, "后续编辑");
}
#[test]
fn chat_branches_keep_old_messages_and_send_only_selected_ancestry() {
    let mut s = memory();
    let c = s.create_conversation().unwrap();
    let p = s.provider().unwrap();
    let a = s.prepare_turn(&c.id, Some("原问题"), "a", &p).unwrap();
    s.save_attempt(&a.message_id, "原回答", "complete", "", 1, 2)
        .unwrap();
    let user = s.attempt("a").unwrap().user_message_id;
    let next = s.prepare_turn(&c.id, Some("第二问"), "b", &p).unwrap();
    s.save_reply(&next.message_id, "第二答", "complete", "")
        .unwrap();
    let branch = s
        .prepare_turn_at(&c.id, Some("修改后的问题"), "c", &p, Some(&user))
        .unwrap();
    assert_eq!(branch.request, vec![("user".into(), "修改后的问题".into())]);
    s.save_attempt(&branch.message_id, "新回答", "complete", "", 3, 4)
        .unwrap();
    assert_eq!(s.messages(&c.id).unwrap().len(), 2);
    s.select_branch(&c.id, &next.message_id).unwrap();
    let continuation = s.prepare_turn(&c.id, Some("继续旧路径"), "d", &p).unwrap();
    let text = continuation
        .request
        .iter()
        .map(|(_, s)| s.as_str())
        .collect::<Vec<_>>()
        .join("|");
    assert!(text.contains("原回答") && text.contains("第二答"));
    assert!(!text.contains("修改后的问题") && !text.contains("新回答"));
    s.save_reply(&continuation.message_id, "旧路径回复", "complete", "")
        .unwrap();
    assert_eq!(s.attempt("c").unwrap().input_tokens, 3);
    assert_eq!(s.branches(&c.id, 0).unwrap().len(), 2);
    assert_eq!(
        s.conn
            .query_row::<i64, _, _>(
                "SELECT count(*) FROM messages WHERE conversation_id=?1",
                [c.id],
                |r| r.get(0)
            )
            .unwrap(),
        8
    );
}
#[test]
fn v3_migration_keeps_legacy_connection_retries_and_raw_text() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("v3.db");
    let c = Connection::open(&path).unwrap();
    c.execute_batch(include_str!("schema.sql")).unwrap();
    c.execute_batch(include_str!("migration-2.sql")).unwrap();
    c.execute_batch(include_str!("migration-3.sql")).unwrap();
    c.pragma_update(None, "application_id", APPLICATION_ID)
        .unwrap();
    c.pragma_update(None, "user_version", 3).unwrap();
    c.execute(
        "INSERT INTO provider VALUES(1,'https://old.example/v1','manual-old')",
        [],
    )
    .unwrap();
    c.execute("INSERT INTO conversations VALUES('c','旧会话')", [])
        .unwrap();
    c.execute("INSERT INTO messages(id,conversation_id,role,body,status) VALUES('u','c','user','原文𠮷é','complete')",[]).unwrap();
    c.execute("INSERT INTO messages(id,conversation_id,role,body,status) VALUES('a','c','assistant','旧回复','stopped')",[]).unwrap();
    c.execute("INSERT INTO messages(id,conversation_id,role,body,status) VALUES('retry','c','assistant','新回复','complete')",[]).unwrap();
    drop(c);
    let s = Store::open(&path).unwrap();
    assert_eq!(s.provider().unwrap().id, "legacy");
    assert_eq!(s.provider().unwrap().model, "manual-old");
    assert_eq!(s.provider_profiles().unwrap().len(), 6);
    let messages = s.messages("c").unwrap();
    assert_eq!(messages.len(), 2);
    assert_eq!(messages[0].body, "原文𠮷é");
    assert_eq!(messages[1].id, "retry");
    assert_eq!(s.branches("c", 0).unwrap().len(), 2);
    drop(s);
    assert!(Store::open(&path).is_ok());
}

#[test]
fn context_prefix_preserves_nul_and_never_cuts_an_artificial_grapheme() {
    let mut s = memory();
    let w = s.create_world("世界").unwrap();
    let mut e = entity(&mut s, &w.id, "NUL");
    e.body = "前\0后👨‍👩‍👧‍👦".repeat(2000);
    let e = s.save_entity(e).unwrap();
    let bundle = s.build_context(&w.id, &[e.id], 1024, false, false).unwrap();
    assert!(bundle.sources[0].text.contains("\0后"));
    assert!(bundle.valid());
    assert!(bundle.sources[0].truncated);
    let raw = "a\u{301}b";
    let split = lingchuang_context::snapshot_prefix(&raw.as_bytes()[..2], raw.len()).unwrap();
    assert!(split.is_empty());
}
#[test]
fn restored_cross_book_volumes_context_and_message_parents_never_replace_live_data() {
    let mut s = memory();
    let (p, _b, d) = chapter(&mut s);
    let other = s.create_book(&p.id, "其他书").unwrap();
    let volume = s
        .create_writing_item(&other.id, "volume", "外部分卷", "")
        .unwrap();
    let backup = tempfile::NamedTempFile::new().unwrap();
    s.backup(backup.path()).unwrap();
    let c = Connection::open(backup.path()).unwrap();
    c.execute(
        "UPDATE chapters SET volume_id=?1 WHERE id=?2",
        params![volume.id, d.id],
    )
    .unwrap();
    drop(c);
    assert!(s.restore(backup.path()).is_err());
    assert!(s.document(&d.id).is_ok());
    let world = s.create_world("世界").unwrap();
    let e = entity(&mut s, &world.id, "资料");
    let bundle = s
        .build_context(&world.id, &[e.id], 1024, false, false)
        .unwrap();
    s.backup(backup.path()).unwrap();
    let c = Connection::open(backup.path()).unwrap();
    let mut json: serde_json::Value = serde_json::from_str(
        &c.query_row::<String, _, _>(
            "SELECT json FROM context_bundles WHERE id=?1",
            [&bundle.id],
            |r| r.get(0),
        )
        .unwrap(),
    )
    .unwrap();
    json["world_id"] = json!("伪造世界");
    c.execute(
        "UPDATE context_bundles SET json=?1 WHERE id=?2",
        params![json.to_string(), bundle.id],
    )
    .unwrap();
    drop(c);
    assert!(s.restore(backup.path()).is_err());
    assert_eq!(s.context_bundle(&bundle.id).unwrap().world_id, world.id);
    let first = s.create_conversation().unwrap();
    let second = s.create_conversation().unwrap();
    let provider = s.provider().unwrap();
    let a = s
        .prepare_turn(&first.id, Some("甲"), "ma", &provider)
        .unwrap();
    s.save_reply(&a.message_id, "甲答", "complete", "").unwrap();
    let b = s
        .prepare_turn(&second.id, Some("乙"), "mb", &provider)
        .unwrap();
    s.save_reply(&b.message_id, "乙答", "complete", "").unwrap();
    s.backup(backup.path()).unwrap();
    let c = Connection::open(backup.path()).unwrap();
    c.execute(
        "UPDATE messages SET parent_id=?1 WHERE id=?2",
        params![a.message_id, b.message_id],
    )
    .unwrap();
    drop(c);
    assert!(s.restore(backup.path()).is_err());
    assert_eq!(s.messages(&second.id).unwrap()[0].body, "乙");
    assert!(!s.books(&p.id).unwrap().is_empty());
}
#[test]
fn proposal_new_dependencies_secret_inheritance_and_later_references_are_guarded() {
    let (mut s, _, e, job, mut proposal) = proposal_fixture();
    let mut secret = s.entity(&e.id).unwrap();
    secret.author_secret = true;
    let secret = s.save_entity(secret).unwrap();
    let context = s
        .build_context(
            &secret.world_id,
            std::slice::from_ref(&secret.id),
            8000,
            false,
            true,
        )
        .unwrap();
    let old = s.writing_job(&job.id).unwrap();
    let d = s.document(&old.document_id).unwrap();
    let job = s
        .prepare_writing_job(&d.id, d.revision, "world_proposal", 0, 0, &context.id)
        .unwrap();
    proposal["operations"] = json!([
        {"op":"create_entity","key":"new:org","kind":"organization","title":"组织","body":"草案","fields_json":"{\"leader\":\"new:leader\"}"},
        {"op":"create_entity","key":"new:leader","kind":"person","title":"负责人","body":"草案","fields_json":"{\"affiliation\":\"new:org\"}"},
        {"op":"link","from":"new:leader","to":secret.id,"type_id":format!("{}:related",secret.world_id)}]);
    complete_job(&mut s, &job, &proposal.to_string(), "complete");
    let r = s.apply_world_proposal(&job.id, "").unwrap();
    for change in r.changes.iter().filter(|c| c.kind == "entity") {
        assert!(s.entity(&change.object_id).unwrap().author_secret)
    }
    let created = r
        .changes
        .iter()
        .find(|c| c.kind == "entity")
        .unwrap()
        .object_id
        .clone();
    let extra = s
        .create_relation(
            &secret.id,
            &created,
            &format!("{}:related", secret.world_id),
            "",
            "后续关系",
        )
        .unwrap();
    assert!(matches!(
        s.undo_world_proposal(&r.id),
        Err(StoreError::Referenced)
    ));
    s.remove_relation(&extra).unwrap();
    s.undo_world_proposal(&r.id).unwrap();
    assert!(s.entity(&created).is_err());
    assert!(s.entity(&secret.id).unwrap().author_secret);
}
#[test]
fn protocol_profiles_are_independent_and_attempt_metadata_is_immutable() {
    let mut s = memory();
    assert_eq!(s.provider_profiles().unwrap().len(), 5);
    assert!(
        s.provider_profiles()
            .unwrap()
            .iter()
            .all(|p| p.model.is_empty())
    );
    let mut p = s.select_provider("claude").unwrap();
    p.model = "manual-later-id".into();
    p.parameters_json = r#"{"max_tokens":321}"#.into();
    p.stream = false;
    s.save_provider_profile(&p).unwrap();
    let conversation = s.create_conversation().unwrap();
    let turn = s
        .prepare_turn(&conversation.id, Some("问"), "meta", &p)
        .unwrap();
    s.save_attempt(&turn.message_id, "答", "complete", "", 9, 12)
        .unwrap();
    s.select_provider("openai").unwrap();
    let attempt = s.attempt("meta").unwrap();
    assert_eq!(attempt.profile_id, "claude");
    assert_eq!(attempt.protocol, "anthropic");
    assert!(!attempt.stream);
    assert_eq!(attempt.parameters_json, p.parameters_json);
    assert_eq!(s.select_provider("claude").unwrap().model, p.model);
}
#[test]
fn large_message_pages_and_request_budgets_are_enforced_before_materializing_history() {
    let mut s = memory();
    let c = s.create_conversation().unwrap();
    let p = s.provider().unwrap();
    let big = "x".repeat(1_800_000);
    for n in 0..4 {
        let turn = s
            .prepare_turn(&c.id, Some("问"), &format!("big-{n}"), &p)
            .unwrap();
        s.save_reply(&turn.message_id, "答", "complete", "")
            .unwrap();
    }
    s.conn
        .execute(
            "UPDATE messages SET body=?1 WHERE conversation_id=?2 AND role='assistant'",
            params![big, c.id],
        )
        .unwrap();
    let page = s.message_page(&c.id, 0, 40).unwrap();
    assert!(page.iter().map(|(_, m)| m.body.len()).sum::<usize>() <= 4 * 1024 * 1024);
    assert!(s.has_older_message(&c.id, page[0].0).unwrap());
    let older = s.message_page(&c.id, page[0].0, 40).unwrap();
    assert!(!older.is_empty());
    assert!(older.last().unwrap().0 < page[0].0);
    assert!(
        s.prepare_turn(&c.id, Some("继续"), "over-budget", &p)
            .is_err()
    );
    let count: i64 = s
        .conn
        .query_row(
            "SELECT count(*) FROM generations WHERE id='over-budget'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(count, 0);
}
