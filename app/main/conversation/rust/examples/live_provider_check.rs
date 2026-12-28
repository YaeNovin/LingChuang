//! Explicit opt-in only: never run by routine tests or CI.
use lingchuang_conversation::ChatService;
use lingchuang_store::Store;
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
fn main() {
    let load = |name: &str| {
        std::env::var(name).unwrap_or_else(|_| {
            eprintln!("Missing required environment variable: {name}");
            std::process::exit(2)
        })
    };
    let base = load("LINGCHUANG_AI_BASE_URL");
    let model = load("LINGCHUANG_AI_MODEL");
    let key = load("LINGCHUANG_AI_API_KEY");
    if !base.starts_with("https://") {
        eprintln!("Live acceptance requires HTTPS.");
        std::process::exit(2);
    }
    let directory = tempfile::tempdir().unwrap();
    let store = Arc::new(Mutex::new(
        Store::open(&directory.path().join("acceptance.db")).unwrap(),
    ));
    let conversation = {
        let mut db = store.lock().unwrap();
        db.save_provider(&base, &model).unwrap();
        db.create_conversation().unwrap()
    };
    let service = ChatService::new(store).unwrap();
    let run = service
        .start(
            conversation.id,
            Some("请用一句中文说明你可以协助整理写作思路。".into()),
            key,
        )
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(190);
    loop {
        let state = service.snapshot(&run).unwrap();
        if !matches!(state.status.as_str(), "queued" | "streaming") {
            println!(
                "Live provider status: {}; response UTF-8 bytes: {}",
                state.status,
                state.text.len()
            );
            if state.status != "complete" {
                eprintln!("{}", state.error);
                std::process::exit(1);
            }
            break;
        }
        if Instant::now() > deadline {
            service.stop(&run).unwrap();
            std::process::exit(1);
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}
