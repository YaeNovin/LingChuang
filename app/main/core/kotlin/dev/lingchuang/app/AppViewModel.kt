package dev.lingchuang.app

import android.app.Application
import android.net.Uri
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import dev.lingchuang.core.*
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import java.util.UUID

data class AppState(
    val ready: Boolean = false, val tab: Int = 0, val error: String? = null,
    val projects: List<NamedItem> = emptyList(), val worlds: List<NamedItem> = emptyList(), val conversations: List<NamedItem> = emptyList(),
    val scopeId: String? = null, val scopeTitle: String = "", val documents: List<Document> = emptyList(),
    val document: Document? = null, val draftTitle: String = "", val draftBody: String = "", val dirty: Boolean = false,
    val searchQuery: String = "", val searchHits: List<SearchHit> = emptyList(),
    val conversationId: String? = null, val messages: List<ChatItem> = emptyList(), val generation: GenerationSnapshot? = null,
    val baseUrl: String = "", val model: String = "", val hasKey: Boolean = false, val probing: Boolean = false, val info: String = "", val theme: String = "system",
)

class AppViewModel(application: Application) : AndroidViewModel(application) {
    private val app get() = getApplication<FoundationApplication>()
    private val core get() = app.core
    private val mutable = MutableStateFlow(AppState())
    val state = mutable.asStateFlow()
    private val saveMutex = Mutex()
    private val connectionMutex = Mutex()
    private var saveJob: Job? = null
    private var pollJob: Job? = null
    private val preferences = application.getSharedPreferences("appearance", Application.MODE_PRIVATE)
    init { action { reload(); val p = io { core.provider() }; val hasKey = io { app.secrets.present(p.baseUrl) }; mutable.update { it.copy(ready = true, baseUrl = p.baseUrl, model = p.model, hasKey = hasKey, theme = preferences.getString("theme", "system") ?: "system") } } }
    private suspend fun <T> io(block: () -> T): T = withContext(Dispatchers.IO) { block() }
    private fun action(block: suspend () -> Unit) { viewModelScope.launch { try { block() } catch (e: CancellationException) { throw e } catch (e: Exception) { mutable.update { it.copy(error = e.message ?: "操作失败，请重试") } } } }
    fun dismissError() { mutable.update { it.copy(error = null) } }
    private suspend fun reload() {
        val p = io { core.projects() }; val w = io { core.worlds() }; val c = io { core.conversations() }
        mutable.update { it.copy(projects = p, worlds = w, conversations = c) }
    }
    fun navigate(tab: Int) = action { flush(); mutable.update { it.copy(tab = tab, scopeId = null, document = null, conversationId = null, searchQuery = "", searchHits = emptyList()) }; reload() }
    fun createScope(title: String) = action {
        val item = io { if (state.value.tab == 0) core.createProject(UnicodeText.requireValid(title)) else core.createWorld(UnicodeText.requireValid(title)) }
        reload(); openScopeNow(item)
    }
    fun openScope(item: NamedItem) = action { flush(); openScopeNow(item) }
    private suspend fun openScopeNow(item: NamedItem) {
        val docs = io { core.documents(if (state.value.tab == 0) "chapter" else "entity", item.id) }
        mutable.update { it.copy(scopeId = item.id, scopeTitle = item.title, documents = docs, document = null, searchQuery = "", searchHits = emptyList()) }
    }
    fun createDocument(title: String, kind: String) = action {
        val scope = state.value.scopeId ?: return@action
        val doc = io { core.createDocument(scope, kind, UnicodeText.requireValid(title)) }
        mutable.update { it.copy(document = doc, draftTitle = doc.title, draftBody = doc.body, dirty = false) }
    }
    fun openDocument(id: String) = action { flush(); val doc = io { core.document(id) }; mutable.update { it.copy(document = doc, draftTitle = doc.title, draftBody = doc.body, dirty = false) } }
    fun updateDraft(body: String? = null, title: String? = null) {
        val before = state.value; val doc = before.document ?: return
        val nextBody = body ?: before.draftBody; val nextTitle = title ?: before.draftTitle
        mutable.update { it.copy(draftBody = nextBody, draftTitle = nextTitle, dirty = nextBody != doc.body || nextTitle != doc.title) }
        saveJob?.cancel(); saveJob = viewModelScope.launch { delay(600); saveNow() }
    }
    private suspend fun flush() = saveMutex.withLock {
        val before = state.value; val doc = before.document ?: return@withLock
        if (!before.dirty) return@withLock
        val saved = io { core.saveDocument(doc.id, doc.revision, UnicodeText.requireValid(before.draftTitle), UnicodeText.requireValid(before.draftBody)) }
        mutable.update { now -> if (now.document?.id != saved.id) now else now.copy(document = saved, dirty = now.draftBody != saved.body || now.draftTitle != saved.title) }
    }
    fun saveNow() = action { flush() }
    fun back() = action {
        flush(); val before = state.value
        if (before.document != null) {
            val docs = io { core.documents(if (before.tab == 0) "chapter" else "entity", before.scopeId ?: "") }
            mutable.update { it.copy(document = null, documents = docs) }
        } else mutable.update { it.copy(scopeId = null, conversationId = null, generation = null, searchQuery = "", searchHits = emptyList()) }
        reload()
    }
    fun search(query: String) {
        mutable.update { it.copy(searchQuery = query) }
        action {
            delay(180); if (state.value.searchQuery != query) return@action
            val hits = io { core.search(UnicodeText.requireValid(query), if (state.value.tab == 0) "chapter" else "entity", state.value.scopeId ?: "") }
            mutable.update { if (it.searchQuery == query) it.copy(searchHits = hits) else it }
        }
    }
    fun newConversation() = action { val c = io { core.createConversation() }; reload(); openConversationNow(c.id) }
    fun openConversation(id: String) = action { openConversationNow(id) }
    private suspend fun openConversationNow(id: String) {
        val messages = io { core.messages(id) }
        val snapshot = messages.lastOrNull()?.generationId?.takeIf { it.isNotEmpty() }?.let { run -> io { runCatching { core.generation(run) }.getOrNull() } }
        mutable.update { it.copy(conversationId = id, messages = messages, generation = snapshot) }
        if (snapshot?.status in listOf("queued", "streaming")) poll(snapshot!!.id, id)
    }
    fun send(prompt: String, onAccepted: () -> Unit = {}) = action {
        val conversation = state.value.conversationId ?: return@action
        val generation = connectionMutex.withLock { io { val provider = core.provider(); core.startChat(conversation, UnicodeText.requireValid(prompt), app.secrets.read(provider.baseUrl)) } }
        onAccepted()
        poll(generation, conversation)
    }
    private fun poll(generation: String, conversation: String) {
        pollJob?.cancel()
        pollJob = viewModelScope.launch {
            try {
                while (isActive) {
                    val snapshot = io { core.generation(generation) }
                    if (state.value.conversationId == conversation) {
                        val messages = io { core.messages(conversation) }
                        mutable.update { it.copy(messages = messages, generation = snapshot) }
                    }
                    if (snapshot.status !in listOf("queued", "streaming")) { reload(); break }
                    delay(120)
                }
            } catch (e: Exception) { if (e !is CancellationException) mutable.update { it.copy(error = e.message) } }
        }
    }
    fun stop() = action { state.value.generation?.let { io { core.stopGeneration(it.id) } } }
    fun retry() { state.value.messages.lastOrNull { it.role == "user" }?.let { send(it.body) } }
    fun saveProvider(base: String, model: String, key: String) = action {
        val present = connectionMutex.withLock { io { core.saveProvider(UnicodeText.requireValid(base.trim()), UnicodeText.requireValid(model.trim())); if (key.isNotBlank()) app.secrets.save(key.trim(), base.trim()); app.secrets.present(base.trim()) } }
        mutable.update { it.copy(baseUrl = base.trim(), model = model.trim(), hasKey = present, info = if (present) "连接设置已保存" else "连接设置已保存，请为此地址配置密钥") }
    }
    fun clearKey() = action { io { app.secrets.clear() }; mutable.update { it.copy(hasKey = false, info = "密钥已移除") } }
    fun probeProvider() = action {
        if (state.value.probing) return@action
        mutable.update { it.copy(probing = true, info = "正在检查已保存的连接…") }
        try {
            val ids = connectionMutex.withLock { io { core.probeProvider(app.secrets.read(core.provider().baseUrl)) } }
            mutable.update { it.copy(info = "连接成功，可见 ${ids.size} 个模型；" + if (it.model in ids) "已找到所填模型" else "列表未包含所填模型，请向服务商确认") }
        } finally { mutable.update { it.copy(probing = false) } }
    }
    fun theme(value: String) { preferences.edit().putString("theme", value).apply(); mutable.update { it.copy(theme = value) } }
    fun exportBackup(uri: Uri) = action {
        flush(); val file = app.noBackupFilesDir.resolve("export-${UUID.randomUUID()}.db")
        try { io { core.backup(file.absolutePath); app.contentResolver.openOutputStream(uri)?.use { out -> file.inputStream().use { it.copyTo(out) } } ?: error("无法写入备份文件") }; mutable.update { it.copy(info = "文本与配置备份已导出；不含 API 密钥") } } finally { file.delete() }
    }
    fun restoreBackup(uri: Uri) = action {
        saveJob?.cancel(); flush(); val file = app.noBackupFilesDir.resolve("restore-${UUID.randomUUID()}.db")
        try {
            val provider = connectionMutex.withLock { io { app.contentResolver.openInputStream(uri)?.use { input -> file.outputStream().use { input.copyTo(it) } } ?: error("无法读取备份"); core.restore(file.absolutePath); core.provider() } }
            val present = io { app.secrets.present(provider.baseUrl) }
            pollJob?.cancel()
            mutable.update { it.copy(document = null, scopeId = null, conversationId = null, generation = null, baseUrl = provider.baseUrl, model = provider.model, hasKey = present, info = "备份已恢复") }; reload()
        } finally { file.delete() }
    }
}
