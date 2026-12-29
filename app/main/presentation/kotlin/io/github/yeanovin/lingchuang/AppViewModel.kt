package io.github.yeanovin.lingchuang

import android.app.Application
import android.net.Uri
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import io.github.yeanovin.lingchuang.bridge.*
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import java.util.UUID

data class AppState(
    val ready: Boolean = false, val tab: Int = 0, val error: String? = null,
    val providerPage: Boolean = false, val profiles: List<ProviderSettings> = emptyList(), val providerId: String = "openai", val protocol: String = "openai_responses", val parametersJson: String = "{}", val stream: Boolean = true, val models: List<String> = emptyList(),
    val hasMoreProjects: Boolean = false, val hasMoreWorlds: Boolean = false, val hasMoreConversations: Boolean = false, val projectTrash: Boolean = false, val projects: List<NamedItem> = emptyList(), val worlds: List<NamedItem> = emptyList(), val conversations: List<NamedItem> = emptyList(),
    val scopeId: String? = null, val scopeTitle: String = "", val documents: List<Document> = emptyList(), val hasMoreDocuments: Boolean = false,
    val books: List<BookItem> = emptyList(), val hasMoreBooks: Boolean = false, val bookId: String? = null,
    val editorCommand: Boolean = false, val editorEpoch: Long = 0, val document: Document? = null, val draftTitle: String = "", val draftBody: String = "", val dirty: Boolean = false,
    val assets: List<AssetItem> = emptyList(),
    val searchQuery: String = "", val searchHits: List<SearchHit> = emptyList(),
    val conversationId: String? = null, val messages: List<ChatItem> = emptyList(), val generation: GenerationSnapshot? = null,
    val beforeSeq: Long = 0, val hasOlderMessages: Boolean = false, val loadingOlder: Boolean = false, val sending: Boolean = false,
    val lastAttempt: AttemptInfo? = null, val attachedContext: ContextInfo? = null, val branches: List<BranchItem> = emptyList(),
    val baseUrl: String = "", val model: String = "", val hasKey: Boolean = false, val probing: Boolean = false, val info: String = "", val theme: String = "system",
)

class AppViewModel(application: Application) : AndroidViewModel(application) {
    private val app get() = getApplication<FoundationApplication>()
    private val core get() = app.core
    private val mutable = MutableStateFlow(AppState())
    val state = mutable.asStateFlow()
    val world = WorldPresenter({ core }, viewModelScope)
    val atlas = AtlasPresenter({ core }, viewModelScope, app)
    val contexts = ContextPresenter({ core }, viewModelScope)
    val writing = WritingPresenter({ core }, viewModelScope, { openDocument(it) }, { state.value.scopeId?.let { refreshBooks(it) } })
    val editor = EditorPresenter({ core }, viewModelScope, { body, run -> editorCommand(body, run) }, ::acceptEdited)
    val assistant = AssistantPresenter({ core }, viewModelScope, { body, run -> editorCommand(body, run) }, ::acceptEdited, { id -> connectionMutex.withLock { io { val p = core.provider(); core.startWritingJob(id, app.secretsFor(p.id).read(p.baseUrl)) } } })
    private val editorMutex = Mutex()
    private val saveMutex = Mutex()
    private val connectionMutex = Mutex()
    private var saveJob: Job? = null
    private var pollJob: Job? = null
    private var searchJob: Job? = null
    private var route = 0L
    private val preferences = application.getSharedPreferences("appearance", Application.MODE_PRIVATE)
    init { action {
        reload()
        val p = io { core.provider() }; val hasKey = io { app.secretsFor(p.id).present(p.baseUrl) }; val profiles = io { core.providerProfiles() }
        mutable.update { it.copy(ready = true, baseUrl = p.baseUrl, model = p.model, hasKey = hasKey, providerId = p.id, protocol = p.protocol, parametersJson = p.parametersJson, stream = p.stream, profiles = profiles, theme = preferences.getString("theme", "system") ?: "system") }
    } }
    private suspend fun <T> io(block: () -> T): T = withContext(Dispatchers.IO) { block() }
    private fun action(block: suspend () -> Unit): Job = viewModelScope.launch {
        try { block() } catch (e: CancellationException) { throw e } catch (e: Exception) { mutable.update { it.copy(error = e.message ?: "操作失败，请重试") } }
    }
    fun dismissError() { mutable.update { it.copy(error = null) } }
    private suspend fun reload() {
        val p = io { core.scopePage("project", state.value.projectTrash, "") }; val w = io { core.worlds() }; val c = io { core.conversations() }
        mutable.update { it.copy(projects = p, worlds = w, conversations = c, hasMoreProjects = p.size == 100, hasMoreWorlds = w.size == 100, hasMoreConversations = c.size == 100) }
    }
    fun moreScopes(kind: String) = action {
        val before = state.value; val expected = route
        val list = when (kind) { "project" -> before.projects; "world" -> before.worlds; else -> before.conversations }
        val page = io { core.scopePage(kind, kind == "project" && before.projectTrash, list.lastOrNull()?.id ?: "") }
        if (route == expected && before.projectTrash == state.value.projectTrash) mutable.update { when (kind) {
            "project" -> it.copy(projects = (it.projects + page).distinctBy { row -> row.id }, hasMoreProjects = page.size == 100)
            "world" -> it.copy(worlds = (it.worlds + page).distinctBy { row -> row.id }, hasMoreWorlds = page.size == 100)
            else -> it.copy(conversations = (it.conversations + page).distinctBy { row -> row.id }, hasMoreConversations = page.size == 100)
        } }
    }
    fun projectTrash(value: Boolean) = action { mutable.update { it.copy(projectTrash = value, projects = emptyList()) }; reload() }
    fun trashProject(id: String, trash: Boolean) = action { io { core.trashWriting("project", id, trash) }; reload() }
    fun renameProject(id: String, title: String) = action { io { core.renameProject(id, UnicodeText.requireValid(title)) }; reload() }
    fun navigate(tab: Int) = action {
        val expectedRoute = ++route; pollJob?.cancel(); searchJob?.cancel(); flush()
        if (route != expectedRoute) return@action
        world.clear(); atlas.clear(); assistant.clear(); editor.clear()
        mutable.update { it.copy(tab = tab, providerPage = false, scopeId = null, document = null, conversationId = null, generation = null, attachedContext = null, branches = emptyList(), assets = emptyList(), books = emptyList(), bookId = null, searchQuery = "", searchHits = emptyList()) }; reload()
    }
    fun createScope(title: String) = action {
        val expectedRoute = route; val tab = state.value.tab
        if (tab == 0) mutable.update { it.copy(projectTrash = false) }
        val item = io { if (tab == 0) core.createProject(UnicodeText.requireValid(title)) else core.createWorld(UnicodeText.requireValid(title)) }
        reload(); if (route == expectedRoute) openScopeNow(item)
    }
    fun openScope(item: NamedItem) = action {
        val expectedRoute = ++route; flush()
        if (route == expectedRoute) openScopeNow(item)
    }
    private suspend fun openScopeNow(item: NamedItem) {
        val expectedRoute = ++route; val tab = state.value.tab; searchJob?.cancel()
        val books = if (tab == 0) io { core.books(item.id) } else emptyList()
        val book = books.firstOrNull()?.id
        val docs = if (book != null) io { core.bookChapters(book, "") } else emptyList()
        if (route == expectedRoute) mutable.update { it.copy(scopeId = item.id, scopeTitle = item.title, books = books, hasMoreBooks = books.size == 100, bookId = book, documents = docs, hasMoreDocuments = docs.size == 100, document = null, searchQuery = "", searchHits = emptyList()) }
    }
    fun loadMoreDocuments() = action {
        val before = state.value; val scope = before.scopeId ?: return@action
        val book = before.bookId ?: return@action
        val docs = io { core.bookChapters(book, before.documents.lastOrNull()?.id ?: "") }
        mutable.update { if (it.scopeId == scope && it.bookId == book) it.copy(documents = (it.documents + docs).distinctBy { d -> d.id }, hasMoreDocuments = docs.size == 100) else it }
    }
    fun createDocument(title: String, kind: String) = action {
        val scope = state.value.scopeId ?: return@action; val expectedRoute = ++route
        val book = state.value.bookId ?: return@action
        val doc = io { core.createBookChapter(book, UnicodeText.requireValid(title)) }
        if (route == expectedRoute) mutable.update { it.copy(document = doc, draftTitle = doc.title, draftBody = doc.body, dirty = false, assets = emptyList()) }
    }
    fun openDocument(id: String) = action {
        val expectedRoute = ++route; searchJob?.cancel()
        flush(); assistant.clear(); editor.clear(); val doc = io { core.document(id) }; val book = io { core.documentBook(id) }; val assets = io { core.assets(id) }
        if (route == expectedRoute) mutable.update { it.copy(document = doc, bookId = book?.id ?: it.bookId, books = if (book != null && it.books.none { b -> b.id == book.id }) it.books + book else it.books, draftTitle = doc.title, draftBody = doc.body, dirty = false, assets = assets) }
    }
    fun updateDraft(body: String? = null, title: String? = null) {
        val before = state.value; val doc = before.document ?: return
        val nextBody = body ?: before.draftBody; val nextTitle = title ?: before.draftTitle
        if (nextBody == before.draftBody && nextTitle == before.draftTitle) return
        mutable.update { it.copy(draftBody = nextBody, draftTitle = nextTitle, dirty = nextBody != doc.body || nextTitle != doc.title) }
        saveJob?.cancel(); saveJob = viewModelScope.launch { delay(600); saveNow() }
    }
    private suspend fun flush() = saveMutex.withLock { flushLocked() }
    private suspend fun flushLocked() {
        val before = state.value; val doc = before.document ?: return
        if (!before.dirty) return
        val saved = io { core.saveDocument(doc.id, doc.revision, UnicodeText.requireValid(before.draftTitle), UnicodeText.requireValid(before.draftBody)) }
        mutable.update { now -> if (now.document?.id != saved.id) now else now.copy(document = saved, dirty = now.draftBody != saved.body || now.draftTitle != saved.title) }
    }
    suspend fun editorCommand(body: String, block: suspend (Document) -> Unit) = editorMutex.withLock {
        val id = state.value.document?.id ?: error("请先打开章节")
        val expected = route
        mutable.update { it.copy(editorCommand = true) }
        try {
            saveJob?.cancel()
            saveMutex.withLock {
                updateDraft(body = UnicodeText.requireValid(body)); saveJob?.cancel(); flushLocked()
                val document = state.value.document ?: error("页面已切换")
                check(document.id == id && route == expected && state.value.draftBody == body) { "页面或正文已变化，请重试" }
                block(document)
            }
        } finally { mutable.update { it.copy(editorCommand = false) } }
    }
    private fun acceptEdited(document: Document) { mutable.update { if (it.document?.id == document.id) it.copy(document = document, draftBody = document.body, draftTitle = document.title, dirty = false, editorEpoch = it.editorEpoch + 1) else it } }
    fun saveNow() = action { flush() }
    fun back() = action {
        if (state.value.providerPage) { mutable.update { it.copy(providerPage = false) }; return@action }
        if (state.value.tab == 1 && world.state.value.entity != null) { world.requestClose(); return@action }
        val expectedRoute = ++route; searchJob?.cancel(); flush()
        if (route != expectedRoute) return@action
        val before = state.value
        if (before.document != null) {
            assistant.clear(); editor.clear()
            val docs = io { core.bookChapters(before.bookId ?: "", "") }
            if (route == expectedRoute) { writing.select(writing.state.value.kind); mutable.update { it.copy(document = null, documents = docs, hasMoreDocuments = docs.size == 100, assets = emptyList()) } }
        } else { pollJob?.cancel(); mutable.update { it.copy(scopeId = null, conversationId = null, generation = null, searchQuery = "", searchHits = emptyList()) } }
        reload()
    }
    fun search(query: String) {
        mutable.update { it.copy(searchQuery = query) }; searchJob?.cancel()
        val expectedRoute = route; val scope = state.value.scopeId ?: ""; val kind = if (state.value.tab == 0) "chapter" else "entity"
        searchJob = action {
            delay(180)
            val hits = io { core.search(UnicodeText.requireValid(query), kind, scope) }
            if (route == expectedRoute) mutable.update { if (it.searchQuery == query) it.copy(searchHits = hits) else it }
        }
    }
    fun newConversation() = action { val expectedRoute = route; val c = io { core.createConversation() }; reload(); if (route == expectedRoute) openConversationNow(c.id) }
    fun openConversation(id: String) = action { openConversationNow(id) }
    private suspend fun openConversationNow(id: String) {
        val expectedRoute = ++route; pollJob?.cancel()
        val page = io { core.messagePage(id, 0) }
        val attached = io { core.conversationContext(id) }
        val run = page.items.lastOrNull()?.generationId?.takeIf { it.isNotEmpty() }
        val snapshot = run?.let { io { runCatching { core.generation(it) }.getOrNull() } }
        val attempt = run?.let { io { runCatching { core.attempt(it) }.getOrNull() } }
        if (route != expectedRoute) return
        mutable.update { it.copy(conversationId = id, attachedContext = attached, branches = emptyList(), messages = page.items, beforeSeq = page.beforeSeq, hasOlderMessages = page.hasMore, loadingOlder = false, sending = false, generation = snapshot, lastAttempt = attempt) }
        if (snapshot?.status in listOf("queued", "streaming")) poll(snapshot!!.id, id)
    }
    fun loadOlderMessages() = action {
        val before = state.value; val id = before.conversationId ?: return@action; val expectedRoute = route
        if (before.loadingOlder || !before.hasOlderMessages) return@action
        mutable.update { it.copy(loadingOlder = true) }
        try {
            val page = io { core.messagePage(id, before.beforeSeq) }
            if (route == expectedRoute) mutable.update { if (it.conversationId != id) it else it.copy(messages = (page.items + it.messages).distinctBy { m -> m.id }, beforeSeq = page.beforeSeq, hasOlderMessages = page.hasMore) }
        } finally { if (route == expectedRoute) mutable.update { it.copy(loadingOlder = false) } }
    }
    fun send(prompt: String, onAccepted: () -> Unit = {}) = startGeneration(prompt, onAccepted)
    fun retry() = startGeneration(null)
    private fun startGeneration(prompt: String?, onAccepted: () -> Unit = {}, editMessage: String? = null) = action {
        val conversation = state.value.conversationId ?: return@action; val expectedRoute = route
        if (state.value.sending || state.value.generation?.status in listOf("queued", "streaming")) return@action
        mutable.update { it.copy(sending = true) }
        try {
            val generation = connectionMutex.withLock { io {
                val provider = core.provider(); val key = app.secretsFor(provider.id).read(provider.baseUrl)
                if (editMessage != null) core.editChat(conversation, editMessage, UnicodeText.requireValid(prompt!!), key) else if (prompt == null) core.retryChat(conversation, key) else core.startChat(conversation, UnicodeText.requireValid(prompt), key)
            } }
            onAccepted()
            if (route == expectedRoute && state.value.conversationId == conversation) {
                val page = io { core.messagePage(conversation, 0) }
                if (route == expectedRoute) {
                    mutable.update { it.copy(messages = page.items, beforeSeq = page.beforeSeq, hasOlderMessages = page.hasMore, lastAttempt = null) }
                    poll(generation, conversation)
                }
            }
        } finally { if (route == expectedRoute) mutable.update { it.copy(sending = false) } }
    }
    private fun mergeLatestMessages(conversation: String, page: MessagePage) {
        mutable.update { current ->
            if (current.conversationId != conversation) current else {
                val latest = page.items.associateBy { it.id }
                val messages = current.messages.map { latest[it.id] ?: it } + page.items.filter { item -> current.messages.none { it.id == item.id } }
                current.copy(messages = messages, beforeSeq = if (current.messages.isEmpty()) page.beforeSeq else current.beforeSeq,
                    hasOlderMessages = if (current.messages.isEmpty()) page.hasMore else current.hasOlderMessages)
            }
        }
    }
    private fun poll(generation: String, conversation: String) {
        pollJob?.cancel()
        pollJob = action {
            var text = ""; var offset = 0uL
            while (currentCoroutineContext().isActive && state.value.conversationId == conversation) {
                val update = io { core.generationUpdate(generation, offset) }
                check(update.startUtf16 == offset) { "回复范围不一致，请重新打开对话" }
                text += update.snapshot.text; offset = update.endUtf16
                val snapshot = update.snapshot.copy(text = text)
                mutable.update { if (it.conversationId == conversation) it.copy(generation = snapshot) else it }
                if (snapshot.status !in listOf("queued", "streaming")) {
                    val page = io { core.messagePage(conversation, 0) }; val attempt = io { core.attempt(generation) }
                    mergeLatestMessages(conversation, page)
                    mutable.update { if (it.conversationId == conversation) it.copy(lastAttempt = attempt) else it }
                    reload(); break
                }
                delay(250)
            }
        }
    }
    fun editMessage(id: String, prompt: String) = startGeneration(prompt, editMessage = id)
    fun loadBranches() = action {
        val conversation = state.value.conversationId ?: return@action; val expected = route
        val rows = io { core.conversationBranches(conversation, 0) }
        if (route == expected) mutable.update { it.copy(branches = rows) }
    }
    fun moreBranches() = action {
        val before = state.value; val conversation = before.conversationId ?: return@action; val expected = route
        val rows = io { core.conversationBranches(conversation, before.branches.lastOrNull()?.seq ?: 0) }
        if (route == expected) mutable.update { it.copy(branches = (it.branches + rows).distinctBy { b -> b.id }) }
    }
    fun selectBranch(leaf: String) = action {
        val conversation = state.value.conversationId ?: return@action; val expected = ++route; pollJob?.cancel()
        io { core.selectConversationBranch(conversation, leaf) }
        if (route == expected) openConversationNow(conversation)
    }
    fun attachContext(info: ContextInfo?) = action {
        val conversation = state.value.conversationId ?: return@action; val expected = route
        io { core.attachContext(conversation, info?.id ?: "") }
        if (route == expected) mutable.update { it.copy(attachedContext = info) }
    }
    fun stop() = action { state.value.generation?.let { io { core.stopGeneration(it.id) } } }
    fun saveProvider(base: String, model: String, key: String) = saveProviderSettings(ProviderSettings(base.trim(), model.trim(), "legacy", "openai_chat", "{}", true), key)
    fun clearKey() = action {
        connectionMutex.withLock {
            val provider = io { core.provider() }
            io { app.secretsFor(provider.id).clear() }
            if (state.value.providerId == provider.id) mutable.update { it.copy(hasKey = false, info = "密钥已移除") }
        }
    }
    fun probeProvider() = action {
        if (state.value.probing) return@action
        mutable.update { it.copy(probing = true, info = "正在读取已保存连接的模型列表…") }
        try {
            val result = connectionMutex.withLock { io { val p = core.provider(); p to core.probeProvider(app.secretsFor(p.id).read(p.baseUrl)) } }
            val (p, ids) = result
            mutable.update { if (it.providerId != p.id || it.baseUrl != p.baseUrl) it else it.copy(models = ids, info = "连接成功，可见 ${ids.size} 个模型；" + if (it.model in ids) "已找到所填模型" else "可继续手填模型 ID") }
        } finally { mutable.update { it.copy(probing = false) } }
    }
    fun openProviders() { mutable.update { it.copy(providerPage = true, info = "") } }
    fun selectProvider(id: String) = action {
        connectionMutex.withLock {
            val p = io { core.selectProvider(id) }; val present = io { app.secretsFor(p.id).present(p.baseUrl) }
            mutable.update { it.copy(providerId = p.id, baseUrl = p.baseUrl, model = p.model, protocol = p.protocol, parametersJson = p.parametersJson, stream = p.stream, hasKey = present, models = emptyList(), info = "") }
        }
    }
    fun saveProviderSettings(p: ProviderSettings, key: String) = action {
        connectionMutex.withLock {
            val present = io {
                core.saveProviderSettings(p)
                if (key.isNotBlank()) app.secretsFor(p.id).save(key.trim(), p.baseUrl)
                app.secretsFor(p.id).present(p.baseUrl)
            }
            val profiles = io { core.providerProfiles() }
            mutable.update { it.copy(providerId = p.id, baseUrl = p.baseUrl, model = p.model, protocol = p.protocol, parametersJson = p.parametersJson, stream = p.stream, profiles = profiles, hasKey = present, models = emptyList(), info = "连接设置已保存") }
        }
    }
    fun theme(value: String) { preferences.edit().putString("theme", value).apply(); mutable.update { it.copy(theme = value) } }
    fun importAsset(uri: Uri) = action {
        val owner = state.value.document?.id ?: world.state.value.entity?.id ?: return@action
        val file = app.cacheDir.resolve("asset-${UUID.randomUUID()}.tmp")
        try {
            io {
                val resolver = app.contentResolver
                resolver.openInputStream(uri)?.use { BoundedFiles.copy(it, file, 8L * 1024 * 1024) } ?: error("无法读取附件")
                core.importAsset(owner, BoundedFiles.name(resolver, uri), resolver.getType(uri) ?: "text/plain", file.absolutePath)
            }
            val assets = io { core.assets(owner) }; mutable.update { if (it.document?.id == owner) it.copy(assets = assets) else it }
            if (world.state.value.entity?.id == owner) world.reloadDetails()
        } finally { file.delete() }
    }
    fun removeAsset(id: String) = action { val owner = state.value.document?.id ?: world.state.value.entity?.id ?: return@action; io { core.removeAsset(id) }; val assets = io { core.assets(owner) }; mutable.update { if (it.document?.id == owner) it.copy(assets = assets) else it }; if (world.state.value.entity?.id == owner) world.reloadDetails() }
    fun exportAsset(id: String, uri: Uri) = action {
        val file = app.cacheDir.resolve("asset-export-${UUID.randomUUID()}.tmp")
        try { io { core.exportAsset(id, file.absolutePath); app.contentResolver.openOutputStream(uri)?.use { out -> file.inputStream().use { it.copyTo(out) } } ?: error("无法导出附件") } } finally { file.delete() }
    }
    fun exportBackup(uri: Uri) = action {
        flush(); val file = app.noBackupFilesDir.resolve("export-${UUID.randomUUID()}.db")
        try { io { core.backup(file.absolutePath); app.contentResolver.openOutputStream(uri)?.use { out -> file.inputStream().use { it.copyTo(out) } } ?: error("无法写入备份文件") }; mutable.update { it.copy(info = "正文、附件与配置备份已导出；不含 API 密钥") } } finally { file.delete() }
    }
    fun restoreBackup(uri: Uri) = action {
        saveJob?.cancel(); flush(); val file = app.noBackupFilesDir.resolve("restore-${UUID.randomUUID()}.db")
        try {
            val provider = connectionMutex.withLock { io { app.contentResolver.openInputStream(uri)?.use { BoundedFiles.copy(it, file, 512L * 1024 * 1024) } ?: error("无法读取备份"); core.restore(file.absolutePath); core.provider() } }
            val present = io { app.secretsFor(provider.id).present(provider.baseUrl) }; val profiles = io { core.providerProfiles() }; route++; pollJob?.cancel(); world.clear(); atlas.clear(); writing.openBook(null); assistant.clear(); editor.clear(); contexts.clear()
            mutable.update { it.copy(document = null, scopeId = null, conversationId = null, generation = null, assets = emptyList(), baseUrl = provider.baseUrl, model = provider.model, hasKey = present, providerId = provider.id, protocol = provider.protocol, parametersJson = provider.parametersJson, stream = provider.stream, profiles = profiles, attachedContext = null, branches = emptyList(), models = emptyList(), info = "正文、附件和配置已恢复") }; reload()
        } finally { file.delete() }
    }
    fun selectBook(id: String) = action {
        val expected = ++route; flush()
        val docs = io { core.bookChapters(id, "") }
        val selected = io { core.book(id) }
        if (route == expected && state.value.scopeId != null) mutable.update { it.copy(books = if (it.books.any { b -> b.id == id }) it.books else it.books + selected) }
        if (route == expected) mutable.update { it.copy(bookId = id, documents = docs, hasMoreDocuments = docs.size == 100, searchQuery = "", searchHits = emptyList()) }
    }
    fun createBook(title: String) = action {
        val project = state.value.scopeId ?: return@action; val expected = route
        val book = io { core.createBook(project, UnicodeText.requireValid(title)) }; refreshBooks(project); if (route == expected && state.value.scopeId == project) selectBook(book.id)
    }
    private suspend fun refreshBooks(project: String) { val books = io { core.books(project) }; mutable.update { if (it.scopeId == project) it.copy(books = books, hasMoreBooks = books.size == 100) else it } }
    fun moreBooks() = action {
        val before = state.value; val project = before.scopeId ?: return@action; val expected = route
        val books = io { core.bookPage(project, before.books.lastOrNull()?.id ?: "") }
        if (route == expected) mutable.update { it.copy(books = (it.books + books).distinctBy { b -> b.id }, hasMoreBooks = books.size == 100) }
    }
    fun moveBook(up: Boolean) = action { val before = state.value; val book = before.bookId ?: return@action; val project = before.scopeId ?: return@action; io { core.moveWriting("book", book, up) }; refreshBooks(project) }
    fun bindBook(worldId: String) = action { val book = state.value.bookId ?: return@action; val project = state.value.scopeId ?: return@action; io { core.bindBook(book, worldId) }; refreshBooks(project) }
    fun deleteBook() = action {
        val book = state.value.bookId ?: return@action; val project = state.value.scopeId ?: return@action; val expected = ++route
        io { core.deleteBook(book) }; refreshBooks(project)
        if (route != expected || state.value.scopeId != project) return@action
        val next = state.value.books.firstOrNull()?.id
        if (next != null) selectBook(next) else mutable.update { it.copy(bookId = null, documents = emptyList(), hasMoreDocuments = false) }
    }
}
