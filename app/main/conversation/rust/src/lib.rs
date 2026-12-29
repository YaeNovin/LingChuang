//! Conversation orchestration, independent of FFI and Android.
use lingchuang_ai::{CancelToken, ChatMessage, Config, Event};
use lingchuang_store::Store;
use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use uuid::Uuid;

pub type Result<T> = std::result::Result<T, String>;
#[derive(Clone, Debug)]
pub struct Snapshot {
    pub id: String,
    pub conversation_id: String,
    pub message_id: String,
    pub text: String,
    pub status: String,
    pub error: String,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub utf16_units: u64,
}
#[derive(Clone, Debug)]
pub struct Update {
    pub snapshot: Snapshot,
    pub start_utf16: u64,
    pub end_utf16: u64,
}
struct Run {
    state: Mutex<Snapshot>,
    cancel: CancelToken,
    committed: AtomicBool,
}
pub struct ChatService {
    store: Arc<Mutex<Store>>,
    runtime: Option<tokio::runtime::Runtime>,
    runs: Mutex<HashMap<String, Arc<Run>>>,
}
impl ChatService {
    pub fn new(store: Arc<Mutex<Store>>) -> Result<Self> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .map_err(|_| "无法启动生成服务")?;
        Ok(Self {
            store,
            runtime: Some(runtime),
            runs: Mutex::new(HashMap::new()),
        })
    }
    pub fn start(
        &self,
        conversation: String,
        prompt: Option<String>,
        api_key: String,
    ) -> Result<String> {
        self.start_at(conversation, prompt, api_key, None)
    }
    pub fn start_edited(
        &self,
        conversation: String,
        message: String,
        prompt: String,
        api_key: String,
    ) -> Result<String> {
        self.start_at(conversation, Some(prompt), api_key, Some(message))
    }
    fn start_at(
        &self,
        conversation: String,
        prompt: Option<String>,
        api_key: String,
        edit: Option<String>,
    ) -> Result<String> {
        let key = zeroize::Zeroizing::new(api_key);
        if key.trim().is_empty() {
            return Err("请在设置中配置 API 密钥".into());
        }
        let mut runs = self.runs.lock().map_err(|_| "生成状态不可用")?;
        if runs
            .values()
            .filter(|r| !r.committed.load(Ordering::Acquire))
            .count()
            >= 2
        {
            return Err("请先停止正在进行的生成".into());
        }
        while runs.len() >= 8 {
            let finished = runs
                .iter()
                .filter(|(_, r)| r.committed.load(Ordering::Acquire))
                .map(|(id, _)| id.clone())
                .next();
            if let Some(id) = finished {
                runs.remove(&id);
            } else {
                break;
            }
        }
        let mut store = self.store.lock().map_err(|_| "存储状态不可用")?;
        let provider = store.provider().map_err(|e| e.to_string())?;
        let config = Config {
            base_url: provider.base_url.clone(),
            model: provider.model.clone(),
            protocol: lingchuang_ai::Protocol::parse(&provider.protocol)
                .map_err(|e| e.to_string())?,
            provider_id: provider.id.clone(),
            parameters_json: provider.parameters_json.clone(),
            stream: provider.stream,
        };
        lingchuang_ai::validate(&config).map_err(|e| e.to_string())?;
        let id = Uuid::new_v4().to_string();
        let turn = store
            .prepare_turn_at(
                &conversation,
                prompt.as_deref(),
                &id,
                &provider,
                edit.as_deref(),
            )
            .map_err(|e| e.to_string())?;
        drop(store);
        let messages = turn
            .request
            .into_iter()
            .map(|(role, content)| ChatMessage { role, content })
            .collect();
        let run = Arc::new(Run {
            state: Mutex::new(Snapshot {
                id: id.clone(),
                conversation_id: conversation,
                message_id: turn.message_id,
                text: String::new(),
                status: "queued".into(),
                error: String::new(),
                input_tokens: 0,
                output_tokens: 0,
                utf16_units: 0,
            }),
            cancel: CancelToken::new(),
            committed: AtomicBool::new(false),
        });
        runs.insert(id.clone(), run.clone());
        let database = self.store.clone();
        self.runtime.as_ref().ok_or("生成服务已关闭")?.spawn(async move {
            let(tx,mut rx)=tokio::sync::mpsc::channel(64);
            let request=tokio::spawn(lingchuang_ai::generate(config,key,messages,run.cancel.clone(),tx));
            let mut interval=tokio::time::interval(Duration::from_millis(400));
            interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            let mut dirty=false;let mut storage_failed=false;
            loop {
                tokio::select! {
                    event=rx.recv()=>match event {
                        Some(event)=>{let mut state=run.state.lock().unwrap();state.status="streaming".into();match event{Event::Text(s)=>{state.utf16_units+=s.encode_utf16().count() as u64;state.text.push_str(&s);},Event::Usage{input,output}=>{state.input_tokens=input;state.output_tokens=output;}}dirty=true;},
                        None=>break
                    },
                    _=interval.tick()=>if dirty {if !persist(&database,&run).await {storage_failed=true;run.cancel.cancel();}dirty=false;}
                }
            }
            let result=request.await;
            {let mut state=run.state.lock().unwrap();
                if storage_failed {state.status="failed".into();state.error="回复保存失败，请检查存储空间".into();}
                else {match result {
                    Ok(Ok(()))=>state.status="complete".into(),
                    Ok(Err(e))=>{state.status=match e {lingchuang_ai::AiError::Cancelled=>"stopped",lingchuang_ai::AiError::Incomplete=>"incomplete",_=>"failed"}.into();state.error=e.to_string();},
                    Err(_)=>{state.status="failed".into();state.error="生成任务已结束".into();}
                }}
            }
            if !persist(&database,&run).await {let mut state=run.state.lock().unwrap();state.status="failed".into();state.error="回复保存失败，请检查存储空间".into();}
            run.committed.store(true,Ordering::Release);
        });
        Ok(id)
    }
    pub fn snapshot(&self, id: &str) -> Result<Snapshot> {
        self.update(id, 0).map(|u| u.snapshot)
    }
    /// Append-only delta in Android UTF-16 units; no database read during polling.
    pub fn update(&self, id: &str, offset: u64) -> Result<Update> {
        let runs = self.runs.lock().map_err(|_| "生成状态不可用")?;
        let run = runs
            .get(id)
            .ok_or("生成记录不在当前进程中，请重新载入会话")?;
        let state = run.state.lock().map_err(|_| "生成状态不可用")?;
        if offset > state.utf16_units {
            return Err("UTF-16 偏移无效".into());
        }
        // Polling normally asks for the previous tail. Scan only the newly
        // arrived suffix, not the complete accumulated response each time.
        let mut suffix_units = state.utf16_units - offset;
        let mut byte = state.text.len();
        for (position, ch) in state.text.char_indices().rev() {
            if suffix_units == 0 {
                break;
            }
            let count = ch.len_utf16() as u64;
            if count > suffix_units {
                return Err("UTF-16 偏移无效".into());
            }
            suffix_units -= count;
            byte = position;
        }
        let mut snapshot = Snapshot {
            id: state.id.clone(),
            conversation_id: state.conversation_id.clone(),
            message_id: state.message_id.clone(),
            text: state.text[byte..].into(),
            status: state.status.clone(),
            error: state.error.clone(),
            input_tokens: state.input_tokens,
            output_tokens: state.output_tokens,
            utf16_units: state.utf16_units,
        };
        if !run.committed.load(Ordering::Acquire)
            && !matches!(snapshot.status.as_str(), "queued" | "streaming")
        {
            snapshot.status = "streaming".into();
        }
        Ok(Update {
            snapshot,
            start_utf16: offset,
            end_utf16: state.utf16_units,
        })
    }
    pub fn stop(&self, id: &str) -> Result<()> {
        if let Some(run) = self.runs.lock().map_err(|_| "生成状态不可用")?.get(id) {
            run.cancel.cancel();
        }
        Ok(())
    }
    pub fn restore(&self, path: &std::path::Path) -> Result<()> {
        let mut runs = self.runs.lock().map_err(|_| "生成状态不可用")?;
        if runs.values().any(|r| !r.committed.load(Ordering::Acquire)) {
            return Err("请先停止生成，再恢复备份".into());
        }
        self.store
            .lock()
            .map_err(|_| "存储状态不可用")?
            .restore(path)
            .map_err(|e| e.to_string())?;
        runs.clear();
        Ok(())
    }
    pub fn models(&self, key: String) -> Result<Vec<String>> {
        let p = self
            .store
            .lock()
            .map_err(|_| "存储状态不可用")?
            .provider()
            .map_err(|e| e.to_string())?;
        self.runtime
            .as_ref()
            .ok_or("生成服务已关闭")?
            .block_on(lingchuang_ai::models(
                Config {
                    base_url: p.base_url,
                    model: p.model,
                    protocol: lingchuang_ai::Protocol::parse(&p.protocol)
                        .map_err(|e| e.to_string())?,
                    provider_id: p.id,
                    parameters_json: p.parameters_json,
                    stream: p.stream,
                },
                zeroize::Zeroizing::new(key),
            ))
            .map_err(|e| e.to_string())
    }
}
impl Drop for ChatService {
    fn drop(&mut self) {
        if let Ok(runs) = self.runs.lock() {
            for r in runs.values() {
                r.cancel.cancel();
            }
        }
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_background();
        }
    }
}
async fn persist(database: &Arc<Mutex<Store>>, run: &Arc<Run>) -> bool {
    let db = database.clone();
    let state = run.state.lock().unwrap().clone();
    matches!(
        tokio::task::spawn_blocking(move || db
            .lock()
            .map_err(|_| ())?
            .save_attempt(
                &state.message_id,
                &state.text,
                &state.status,
                &state.error,
                state.input_tokens,
                state.output_tokens
            )
            .map_err(|_| ()))
        .await,
        Ok(Ok(()))
    )
}
#[cfg(test)]
mod tests;
