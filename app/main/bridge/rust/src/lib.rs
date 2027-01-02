//! Application facade. Kotlin owns UI/IME; Rust owns persisted state and generation.
use lingchuang_conversation::ChatService;
use lingchuang_store as db;
use std::{
    path::Path,
    sync::{Arc, Mutex},
};
uniffi::setup_scaffolding!();
mod assistant;
mod atlas;
mod branches;
mod context;
mod providers;
mod reading;
mod world;
mod writing;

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
    pub id: String,
    pub protocol: String,
    pub parameters_json: String,
    pub stream: bool,
}
impl From<db::Provider> for ProviderSettings {
    fn from(p: db::Provider) -> Self {
        Self {
            base_url: p.base_url,
            model: p.model,
            id: p.id,
            protocol: p.protocol,
            parameters_json: p.parameters_json,
            stream: p.stream,
        }
    }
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
#[derive(uniffi::Object)]
pub struct AppClient {
    store: Arc<Mutex<db::Store>>,
    chat: ChatService,
}

impl From<lingchuang_conversation::Snapshot> for GenerationSnapshot {
    fn from(s: lingchuang_conversation::Snapshot) -> Self {
        Self {
            id: s.id,
            conversation_id: s.conversation_id,
            message_id: s.message_id,
            text: s.text,
            status: s.status,
            error: s.error,
            input_tokens: s.input_tokens,
            output_tokens: s.output_tokens,
        }
    }
}
#[derive(Clone, uniffi::Record)]
pub struct GenerationUpdate {
    pub snapshot: GenerationSnapshot,
    pub start_utf16: u64,
    pub end_utf16: u64,
}
#[derive(Clone, uniffi::Record)]
pub struct AssetItem {
    pub id: String,
    pub owner_id: String,
    pub name: String,
    pub media_type: String,
    pub byte_count: u64,
}
impl From<db::Asset> for AssetItem {
    fn from(a: db::Asset) -> Self {
        Self {
            id: a.id,
            owner_id: a.owner_id,
            name: a.name,
            media_type: a.media_type,
            byte_count: a.byte_count,
        }
    }
}
#[derive(Clone, uniffi::Record)]
pub struct MessagePage {
    pub items: Vec<ChatItem>,
    pub before_seq: i64,
    pub has_more: bool,
}
#[derive(Clone, uniffi::Record)]
pub struct AttemptInfo {
    pub profile_id: String,
    pub protocol: String,
    pub parameters_json: String,
    pub stream: bool,
    pub base_url: String,
    pub context_id: String,
    pub id: String,
    pub message_id: String,
    pub retry_of: String,
    pub model: String,
    pub status: String,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub started_ms: i64,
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
        let store = Arc::new(Mutex::new(store));
        let chat = ChatService::new(store.clone()).map_err(error)?;
        Ok(Arc::new(Self { store, chat }))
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
    pub fn document_page(
        &self,
        kind: String,
        scope_id: String,
        after_id: String,
    ) -> Result<Vec<Document>> {
        Ok(self
            .store
            .lock()
            .map_err(error)?
            .document_page(&kind, &scope_id, &after_id)
            .map_err(error)?
            .into_iter()
            .map(Into::into)
            .collect())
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
        Ok(p.into())
    }
    pub fn save_provider(&self, base_url: String, model: String) -> Result<()> {
        lingchuang_ai::validate(&lingchuang_ai::Config {
            base_url: base_url.clone(),
            model: model.clone(),
            ..lingchuang_ai::Config::default()
        })
        .map_err(error)?;
        self.store
            .lock()
            .map_err(error)?
            .save_provider(&base_url, &model)
            .map_err(error)
    }
    pub fn probe_provider(&self, api_key: String) -> Result<Vec<String>> {
        self.chat.models(api_key).map_err(error)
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
        self.chat.restore(Path::new(&path)).map_err(error)
    }
    pub fn start_chat(
        &self,
        conversation_id: String,
        prompt: String,
        api_key: String,
    ) -> Result<String> {
        self.chat
            .start(conversation_id, Some(prompt), api_key)
            .map_err(error)
    }
    pub fn retry_chat(&self, conversation_id: String, api_key: String) -> Result<String> {
        self.chat
            .start(conversation_id, None, api_key)
            .map_err(error)
    }
    pub fn generation(&self, id: String) -> Result<GenerationSnapshot> {
        self.chat.snapshot(&id).map(Into::into).map_err(error)
    }
    pub fn generation_update(&self, id: String, offset_utf16: u64) -> Result<GenerationUpdate> {
        let u = self.chat.update(&id, offset_utf16).map_err(error)?;
        Ok(GenerationUpdate {
            snapshot: u.snapshot.into(),
            start_utf16: u.start_utf16,
            end_utf16: u.end_utf16,
        })
    }
    pub fn stop_generation(&self, id: String) -> Result<()> {
        self.chat.stop(&id).map_err(error)
    }
    pub fn message_page(&self, conversation_id: String, before_seq: i64) -> Result<MessagePage> {
        let rows = self
            .store
            .lock()
            .map_err(error)?
            .message_page(&conversation_id, before_seq, 40)
            .map_err(error)?;
        let cursor = rows.first().map(|(seq, _)| *seq).unwrap_or(0);
        let has_more = self
            .store
            .lock()
            .map_err(error)?
            .has_older_message(&conversation_id, cursor)
            .map_err(error)?;
        Ok(MessagePage {
            items: rows.into_iter().map(|(_, m)| m.into()).collect(),
            before_seq: cursor,
            has_more,
        })
    }
    pub fn attempt(&self, id: String) -> Result<AttemptInfo> {
        let a = self
            .store
            .lock()
            .map_err(error)?
            .attempt(&id)
            .map_err(error)?;
        Ok(AttemptInfo {
            profile_id: a.profile_id,
            protocol: a.protocol,
            parameters_json: a.parameters_json,
            stream: a.stream,
            base_url: a.base_url,
            context_id: a.context_id,
            id: a.id,
            message_id: a.message_id,
            retry_of: a.retry_of,
            model: a.model,
            status: a.status,
            input_tokens: a.input_tokens,
            output_tokens: a.output_tokens,
            started_ms: a.started_ms,
        })
    }
    pub fn assets(&self, owner_id: String) -> Result<Vec<AssetItem>> {
        Ok(self
            .store
            .lock()
            .map_err(error)?
            .assets(&owner_id)
            .map_err(error)?
            .into_iter()
            .map(Into::into)
            .collect())
    }
    pub fn import_asset(
        &self,
        owner_id: String,
        name: String,
        media_type: String,
        path: String,
    ) -> Result<AssetItem> {
        self.store
            .lock()
            .map_err(error)?
            .import_asset(&owner_id, &name, &media_type, Path::new(&path))
            .map(Into::into)
            .map_err(error)
    }
    pub fn export_asset(&self, id: String, path: String) -> Result<()> {
        self.store
            .lock()
            .map_err(error)?
            .export_asset(&id, Path::new(&path))
            .map_err(error)
    }
    pub fn remove_asset(&self, id: String) -> Result<()> {
        self.store
            .lock()
            .map_err(error)?
            .remove_asset(&id)
            .map_err(error)
    }
}
