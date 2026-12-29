use super::*;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};
fn wait(mut predicate: impl FnMut() -> bool) {
    let start = std::time::Instant::now();
    while !predicate() {
        assert!(start.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(10));
    }
}
#[test]
fn attempt_retry_delta_checkpoint_and_restart() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("chat.db");
    let store = Arc::new(Mutex::new(Store::open(&path).unwrap()));
    let service = ChatService::new(store.clone()).unwrap();
    let listener = service
        .runtime
        .as_ref()
        .unwrap()
        .block_on(TcpListener::bind("127.0.0.1:0"))
        .unwrap();
    let port = listener.local_addr().unwrap().port();
    service.runtime.as_ref().unwrap().spawn(async move {
        for turn in 0..2 {
            let(mut socket,_)=listener.accept().await.unwrap();let mut header=Vec::new();let mut b=[0];
            while !header.ends_with(b"\r\n\r\n"){socket.read_exact(&mut b).await.unwrap();header.push(b[0]);}
            let head=String::from_utf8(header).unwrap();let size=head.lines().find_map(|s|s.to_lowercase().strip_prefix("content-length:").and_then(|n|n.trim().parse::<usize>().ok())).unwrap();
            let mut body=vec![0;size];socket.read_exact(&mut body).await.unwrap();let body=String::from_utf8(body).unwrap();assert_eq!(body.matches("测试问题").count(),1);assert!(!body.contains("世界秘密"));
            socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n").await.unwrap();
            socket.write_all("data: {\"choices\":[{\"index\":0,\"delta\":{\"content\":\"中文𠮷\"}}]}\n\n".as_bytes()).await.unwrap();
            tokio::time::sleep(Duration::from_millis(700)).await;
            if turn==1 {let _=socket.write_all(b"data: {\"choices\":[{\"index\":0,\"delta\":{},\"finish_reason\":\"stop\"}]}\n\ndata: {\"usage\":{\"prompt_tokens\":9,\"completion_tokens\":3},\"choices\":[]}\n\ndata: [DONE]\n\n").await;}
            else {tokio::time::sleep(Duration::from_secs(1)).await;}
        }
    });
    let conversation = {
        let mut db = store.lock().unwrap();
        db.save_provider(&format!("http://127.0.0.1:{port}/v1"), "fixture")
            .unwrap();
        let world = db.create_world("私有资料作用域").unwrap();
        let mut hidden = db.create_entity(&world.id, "note", "世界秘密").unwrap();
        hidden.body = "世界秘密：不应进入普通聊天请求".into();
        hidden.author_secret = true;
        db.save_entity(hidden).unwrap();
        db.create_conversation().unwrap()
    };
    let first = service
        .start(
            conversation.id.clone(),
            Some("测试问题".into()),
            "private-fixture-key".into(),
        )
        .unwrap();
    wait(|| service.snapshot(&first).unwrap().text == "中文𠮷");
    let delta = service.update(&first, 2).unwrap();
    assert_eq!(delta.snapshot.text, "𠮷");
    assert_eq!(delta.end_utf16, 4);
    assert!(service.update(&first, 3).is_err());
    wait(|| {
        store
            .lock()
            .unwrap()
            .messages(&conversation.id)
            .unwrap()
            .last()
            .unwrap()
            .body
            == "中文𠮷"
    });
    service.stop(&first).unwrap();
    wait(|| service.snapshot(&first).unwrap().status == "stopped");
    let second = service
        .start(conversation.id.clone(), None, "private-fixture-key".into())
        .unwrap();
    wait(|| service.snapshot(&second).unwrap().status == "complete");
    let db = store.lock().unwrap();
    let items = db.messages(&conversation.id).unwrap();
    assert_eq!(items.iter().filter(|m| m.role == "user").count(), 1);
    assert_eq!(items.len(), 2);
    assert_eq!(db.branches(&conversation.id, 0).unwrap().len(), 2);
    let a = db.attempt(&second).unwrap();
    assert_eq!(a.retry_of, first);
    assert_eq!(a.input_tokens, 9);
    assert_eq!(a.output_tokens, 3);
    assert_eq!(db.attempt(&first).unwrap().status, "stopped");
    drop(db);
    drop(service);
    drop(store);
    let db = Store::open(&path).unwrap();
    assert_eq!(db.attempt(&second).unwrap().status, "complete");
    assert_eq!(db.messages(&conversation.id).unwrap().len(), 2);
    assert_eq!(db.branches(&conversation.id, 0).unwrap().len(), 2);
    for file in std::fs::read_dir(dir.path()).unwrap() {
        let bytes = std::fs::read(file.unwrap().path()).unwrap();
        assert!(!bytes.windows(19).any(|w| w == b"private-fixture-key"));
    }
}
