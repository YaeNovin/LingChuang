//! Application facade. Kotlin owns UI/IME; Rust owns persisted state and generation.
use lingchuang_ai::{CancelToken, ChatMessage, Config, Event};
use lingchuang_store as db;
use std::{
    collections::HashMap,
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Instant,
};
use uuid::Uuid;
uniffi::setup_scaffolding!();

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum AppError {
    #[error("{detail}")]
    Operation { detail: String },
}
type Result<T> = std::result::Result<T, AppError>;
fn error(e: impl std::fmt::Display) -> AppError {
    AppError::Operation {
        detail: e.to_string(),
    }
}
#[derive(Clone, uniffi::Record)]
pub struct NamedItem {
    pub id: String,
    pub title: String,
}
impl From<db::Named> for NamedItem {
    fn from(n: db::Named) -> Self {
        Self {
            id: n.id,
            title: n.title,
        }
    }
}
#[derive(Clone, uniffi::Record)]
pub struct Document {
    pub id: String,
    pub scope_id: String,
    pub kind: String,
    pub title: String,
    pub body: String,
    pub revision: i64,
}
impl From<db::Document> for Document {
    fn from(d: db::Document) -> Self {
        Self {
            id: d.id,
            scope_id: d.scope_id,
            kind: d.kind,
            title: d.title,
            body: d.body,
            revision: d.revision,
        }
    }
}
#[derive(Clone, uniffi::Record)]
pub struct ChatItem {
    pub id: String,
    pub conversation_id: String,
    pub role: String,
    pub body: String,
    pub status: String,
    pub error: String,
    pub generation_id: String,
}
impl From<db::Message> for ChatItem {
    fn from(m: db::Message) -> Self {
        Self {
            id: m.id,
            conversation_id: m.conversation_id,
            role: m.role,
            body: m.body,
            status: m.status,
            error: m.error,
            generation_id: m.generation_id,
        }
    }
}
#[derive(Clone, uniffi::Record)]
pub struct ProviderSettings {
    pub base_url: String,
    pub model: String,
}
#[derive(Clone, uniffi::Record)]
pub struct TextMetrics {
    pub utf8_bytes: u64,
    pub utf16_units: u64,
    pub scalar_count: u64,
    pub grapheme_count: u64,
}
#[derive(Clone, uniffi::Record)]
pub struct TextHit {
    pub start_utf8: u64,
    pub end_utf8: u64,
    pub start_utf16: u64,
    pub end_utf16: u64,
}
#[derive(Clone, uniffi::Record)]
pub struct SearchHit {
    pub object_id: String,
    pub kind: String,
    pub scope_id: String,
    pub title: String,
    pub snippet: String,
    pub route: String,
    pub start_utf16: u64,
    pub end_utf16: u64,
}
#[derive(Clone, uniffi::Record)]
pub struct GenerationSnapshot {
    pub id: String,
    pub conversation_id: String,
    pub message_id: String,
    pub text: String,
    pub status: String,
    pub error: String,
    pub input_tokens: u64,
    pub output_tokens: u64,
}
struct Generation {
    snapshot: Mutex<GenerationSnapshot>,
    cancel: CancelToken,
    committed: AtomicBool,
}

#[derive(uniffi::Object)]
pub struct AppClient {
    store: Arc<Mutex<db::Store>>,
    runtime: tokio::runtime::Runtime,
    runs: Mutex<HashMap<String, Arc<Generation>>>,
}

#[uniffi::export]
pub fn toolchain_echo(text: String) -> String {
    text
}
#[uniffi::export]
pub fn text_metrics(text: String) -> TextMetrics {
    TextMetrics {
        utf8_bytes: text.len() as u64,
        utf16_units: text.encode_utf16().count() as u64,
        scalar_count: text.chars().count() as u64,
        grapheme_count: lingchuang_text::grapheme_count(&text) as u64,
    }
}
#[uniffi::export]
pub fn utf16_to_utf8(text: String, offset: u64) -> Result<u64> {
    lingchuang_text::utf16_to_utf8(&text, usize::try_from(offset).map_err(error)?)
        .map(|x| x as u64)
        .map_err(error)
}
#[uniffi::export]
pub fn utf8_to_utf16(text: String, offset: u64) -> Result<u64> {
    lingchuang_text::utf8_to_utf16(&text, usize::try_from(offset).map_err(error)?)
        .map(|x| x as u64)
        .map_err(error)
}
#[uniffi::export]
pub fn find_in_text(text: String, query: String) -> Vec<TextHit> {
    lingchuang_text::find(&text, &query, 200)
        .into_iter()
        .map(|h| TextHit {
            start_utf8: h.start_utf8 as u64,
            end_utf8: h.end_utf8 as u64,
            start_utf16: h.start_utf16 as u64,
            end_utf16: h.end_utf16 as u64,
        })
        .collect()
}
#[uniffi::export]
pub fn replace_text(
    text: String,
    start_utf16: u64,
    end_utf16: u64,
    replacement: String,
) -> Result<String> {
    lingchuang_text::replace(
        &text,
        usize::try_from(start_utf16).map_err(error)?,
        usize::try_from(end_utf16).map_err(error)?,
        &replacement,
    )
    .map_err(error)
}

#[uniffi::export]
impl AppClient {
    #[uniffi::constructor]
    pub fn open(path: String) -> Result<Arc<Self>> {
        let store = db::Store::open(Path::new(&path)).map_err(error)?;
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .map_err(error)?;
        Ok(Arc::new(Self {
            store: Arc::new(Mutex::new(store)),
            runtime,
            runs: Mutex::new(HashMap::new()),
        }))
    }
    pub fn projects(&self) -> Result<Vec<NamedItem>> {
        Ok(self
            .store
            .lock()
            .map_err(error)?
            .projects()
            .map_err(error)?
            .into_iter()
            .map(Into::into)
            .collect())
    }
    pub fn worlds(&self) -> Result<Vec<NamedItem>> {
        Ok(self
            .store
            .lock()
            .map_err(error)?
            .worlds()
            .map_err(error)?
            .into_iter()
            .map(Into::into)
            .collect())
    }
    pub fn conversations(&self) -> Result<Vec<NamedItem>> {
        Ok(self
            .store
            .lock()
            .map_err(error)?
            .conversations()
            .map_err(error)?
            .into_iter()
            .map(Into::into)
            .collect())
    }
    pub fn create_project(&self, title: String) -> Result<NamedItem> {
        self.store
            .lock()
            .map_err(error)?
            .create_project(&title)
            .map(Into::into)
            .map_err(error)
    }
    pub fn create_world(&self, title: String) -> Result<NamedItem> {
        self.store
            .lock()
            .map_err(error)?
            .create_world(&title)
            .map(Into::into)
            .map_err(error)
    }
    pub fn create_conversation(&self) -> Result<NamedItem> {
        self.store
            .lock()
            .map_err(error)?
            .create_conversation()
            .map(Into::into)
            .map_err(error)
    }
    pub fn documents(&self, kind: String, scope_id: String) -> Result<Vec<Document>> {
        Ok(self
            .store
            .lock()
            .map_err(error)?
            .documents(&kind, &scope_id)
            .map_err(error)?
            .into_iter()
            .map(Into::into)
            .collect())
    }
    pub fn document(&self, id: String) -> Result<Document> {
        self.store
            .lock()
            .map_err(error)?
            .document(&id)
            .map(Into::into)
            .map_err(error)
    }
    pub fn create_document(
        &self,
        scope_id: String,
        kind: String,
        title: String,
    ) -> Result<Document> {
        self.store
            .lock()
            .map_err(error)?
            .create_document(&scope_id, &kind, &title)
            .map(Into::into)
            .map_err(error)
    }
    pub fn save_document(
        &self,
        id: String,
        revision: i64,
        title: String,
        body: String,
    ) -> Result<Document> {
        self.store
            .lock()
            .map_err(error)?
            .save_document(&id, revision, &title, &body)
            .map(Into::into)
            .map_err(error)
    }
    pub fn search(&self, query: String, kind: String, scope_id: String) -> Result<Vec<SearchHit>> {
        Ok(self
            .store
            .lock()
            .map_err(error)?
            .search(&query, &kind, &scope_id)
            .map_err(error)?
            .into_iter()
            .map(|h| SearchHit {
                object_id: h.object_id,
                kind: h.kind,
                scope_id: h.scope_id,
                title: h.title,
                snippet: h.snippet,
                route: h.route,
                start_utf16: h.start_utf16 as u64,
                end_utf16: h.end_utf16 as u64,
            })
            .collect())
    }
    pub fn messages(&self, conversation_id: String) -> Result<Vec<ChatItem>> {
        Ok(self
            .store
            .lock()
            .map_err(error)?
            .messages(&conversation_id)
            .map_err(error)?
            .into_iter()
            .map(Into::into)
            .collect())
    }
    pub fn provider(&self) -> Result<ProviderSettings> {
        let p = self
            .store
            .lock()
            .map_err(error)?
            .provider()
            .map_err(error)?;
        Ok(ProviderSettings {
            base_url: p.base_url,
            model: p.model,
        })
    }
    pub fn save_provider(&self, base_url: String, model: String) -> Result<()> {
        lingchuang_ai::validate(&Config {
            base_url: base_url.clone(),
            model: model.clone(),
        })
        .map_err(error)?;
        self.store
            .lock()
            .map_err(error)?
            .save_provider(&base_url, &model)
            .map_err(error)
    }
    pub fn probe_provider(&self, api_key: String) -> Result<Vec<String>> {
        let p = self
            .store
            .lock()
            .map_err(error)?
            .provider()
            .map_err(error)?;
        self.runtime
            .block_on(lingchuang_ai::models(
                Config {
                    base_url: p.base_url,
                    model: p.model,
                },
                zeroize::Zeroizing::new(api_key),
            ))
            .map_err(error)
    }
    pub fn sqlite_version(&self) -> Result<String> {
        Ok(self.store.lock().map_err(error)?.sqlite_version())
    }
    pub fn backup(&self, path: String) -> Result<()> {
        self.store
            .lock()
            .map_err(error)?
            .backup(Path::new(&path))
            .map_err(error)
    }
    pub fn restore(&self, path: String) -> Result<()> {
        let mut runs = self.runs.lock().map_err(error)?;
        if runs.values().any(|r| !r.committed.load(Ordering::Acquire)) {
            return Err(error("请先停止生成，再恢复备份"));
        }
        self.store
            .lock()
            .map_err(error)?
            .restore(Path::new(&path))
            .map_err(error)?;
        runs.clear();
        Ok(())
    }
    pub fn start_chat(
        &self,
        conversation_id: String,
        prompt: String,
        api_key: String,
    ) -> Result<String> {
        let mut runs = self.runs.lock().map_err(error)?;
        if runs
            .values()
            .filter(|r| !r.committed.load(Ordering::Acquire))
            .count()
            >= 2
        {
            return Err(error("请先停止正在进行的生成"));
        }
        if runs.len() >= 32 {
            let finished = runs
                .iter()
                .find(|(_, r)| r.committed.load(Ordering::Acquire))
                .map(|(id, _)| id.clone());
            if let Some(id) = finished {
                runs.remove(&id);
            }
        }
        let mut store = self.store.lock().map_err(error)?;
        let provider = store.provider().map_err(error)?;
        let config = Config {
            base_url: provider.base_url,
            model: provider.model,
        };
        lingchuang_ai::validate(&config).map_err(error)?;
        if api_key.trim().is_empty() {
            return Err(error("请在设置中配置 API 密钥"));
        }
        let existing = store.messages(&conversation_id).map_err(error)?;
        if existing
            .iter()
            .filter(|m| m.role == "user" || m.status == "complete")
            .rev()
            .take(63)
            .map(|m| m.body.len())
            .sum::<usize>()
            + prompt.len()
            > 256_000
        {
            return Err(error("当前会话过长，请新建对话"));
        }
        let generation_id = Uuid::new_v4().to_string();
        let message_id = store
            .begin_turn(&conversation_id, &prompt, &generation_id)
            .map_err(error)?;
        let messages = store
            .messages(&conversation_id)
            .map_err(error)?
            .into_iter()
            .filter(|m| m.role == "user" || m.status == "complete")
            .map(|m| ChatMessage {
                role: m.role,
                content: m.body,
            })
            .collect::<Vec<_>>();
        let mut messages = messages.into_iter().rev().take(64).collect::<Vec<_>>();
        messages.reverse();
        drop(store);
        let run = Arc::new(Generation {
            snapshot: Mutex::new(GenerationSnapshot {
                id: generation_id.clone(),
                conversation_id,
                message_id,
                text: String::new(),
                status: "queued".into(),
                error: String::new(),
                input_tokens: 0,
                output_tokens: 0,
            }),
            cancel: CancelToken::new(),
            committed: AtomicBool::new(false),
        });
        runs.insert(generation_id.clone(), run.clone());
        let database = self.store.clone();
        self.runtime.spawn(async move {
            let (tx, mut rx) = tokio::sync::mpsc::channel(128);
            let request = tokio::spawn(lingchuang_ai::generate(
                config,
                zeroize::Zeroizing::new(api_key),
                messages,
                run.cancel.clone(),
                tx,
            ));
            let mut checkpoint = Instant::now();
            while let Some(event) = rx.recv().await {
                {
                    let mut s = run.snapshot.lock().unwrap();
                    s.status = "streaming".into();
                    match event {
                        Event::Text(t) => s.text.push_str(&t),
                        Event::Usage { input, output } => {
                            s.input_tokens = input;
                            s.output_tokens = output;
                        }
                    }
                }
                if checkpoint.elapsed().as_millis() >= 400 {
                    persist(&database, &run).await;
                    checkpoint = Instant::now();
                }
            }
            let result = request.await;
            {
                let mut s = run.snapshot.lock().unwrap();
                match result {
                    Ok(Ok(())) => s.status = "complete".into(),
                    Ok(Err(ref e)) => {
                        s.status = match e {
                            lingchuang_ai::AiError::Cancelled => "stopped",
                            lingchuang_ai::AiError::Incomplete => "incomplete",
                            _ => "failed",
                        }
                        .into();
                        s.error = e.to_string();
                    }
                    Err(_) => {
                        s.status = "failed".into();
                        s.error = "生成任务已结束".into();
                    }
                }
            }
            persist(&database, &run).await;
            run.committed.store(true, Ordering::Release);
        });
        Ok(generation_id)
    }
    pub fn generation(&self, id: String) -> Result<GenerationSnapshot> {
        self.runs
            .lock()
            .map_err(error)?
            .get(&id)
            .map(|r| {
                let mut snapshot = r.snapshot.lock().unwrap().clone();
                if !r.committed.load(Ordering::Acquire)
                    && !matches!(snapshot.status.as_str(), "queued" | "streaming")
                {
                    snapshot.status = "streaming".into();
                }
                snapshot
            })
            .ok_or_else(|| error("生成记录不在当前进程中，请重新载入会话"))
    }
    pub fn stop_generation(&self, id: String) -> Result<()> {
        if let Some(run) = self.runs.lock().map_err(error)?.get(&id) {
            run.cancel.cancel();
        }
        Ok(())
    }
}
async fn persist(database: &Arc<Mutex<db::Store>>, run: &Arc<Generation>) {
    let db = database.clone();
    let snapshot = run.snapshot.lock().unwrap().clone();
    let result = tokio::task::spawn_blocking(move || {
        db.lock()
            .map_err(|_| "存储状态不可用".to_string())?
            .save_reply(
                &snapshot.message_id,
                &snapshot.text,
                &snapshot.status,
                &snapshot.error,
            )
            .map_err(|e| e.to_string())
    })
    .await;
    if !matches!(result, Ok(Ok(()))) {
        let mut s = run.snapshot.lock().unwrap();
        s.status = "failed".into();
        s.error = "回复保存失败，请检查存储空间".into();
        run.cancel.cancel();
    }
}
