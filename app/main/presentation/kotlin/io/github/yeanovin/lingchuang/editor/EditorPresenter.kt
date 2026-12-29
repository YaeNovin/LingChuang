package io.github.yeanovin.lingchuang

import io.github.yeanovin.lingchuang.bridge.*
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.*

data class EditorExtras(val references: List<TextReference> = emptyList(), val revisions: List<EntityRevision> = emptyList(), val candidates: List<WorldEntity> = emptyList(), val hasMore: Boolean = false, val error: String? = null)
class EditorPresenter(private val core: () -> AppClient, private val scope: CoroutineScope, private val command: EditorCommand, private val accepted: (Document) -> Unit) {
    private val mutable = MutableStateFlow(EditorExtras()); val state = mutable.asStateFlow()
    private var document = ""; private var world = ""; private var route = 0L
    private suspend fun <T> io(block: () -> T): T = withContext(Dispatchers.IO) { block() }
    private fun action(expected: Long = route, block: suspend () -> Unit) = scope.launch {
        if (route != expected) return@launch
        try { block() } catch (e: CancellationException) { throw e }
        catch (e: Exception) { if (route == expected) mutable.update { it.copy(error = e.message ?: "操作失败") } }
    }
    fun clear() { route++; document = ""; world = ""; mutable.value = EditorExtras() }
    fun load(id: String, worldId: String): Job {
        val expected = ++route; document = id; world = worldId; mutable.value = EditorExtras()
        return action(expected) { reload(expected, id, worldId) }
    }
    private suspend fun reload(expected: Long, id: String, worldId: String) {
        if (route != expected) return
        val refs = io { core().textReferences(id) }
        val revs = io { core().documentRevisions(id) }
        val rows = if (worldId.isBlank()) emptyList() else io { core().entityPage(worldId, true, false, "") }
        if (route == expected) mutable.value = EditorExtras(refs, revs, rows, rows.size == 50)
    }
    fun more() = action {
        val expected = route; val worldId = world; val after = state.value.candidates.lastOrNull()?.id ?: ""
        if (worldId.isBlank()) return@action
        val rows = io { core().entityPage(worldId, true, false, after) }
        if (route == expected) mutable.update { it.copy(candidates = (it.candidates + rows).distinctBy { e -> e.id }, hasMore = rows.size == 50) }
    }
    fun reference(id: String, start: Int, end: Int, body: String) = action {
        val expected = route; val documentId = document; val worldId = world
        command(body) { doc ->
            check(route == expected && doc.id == documentId) { "编辑页面已变化" }
            io { core().addTextReference(doc.id, doc.revision, id, start.toLong(), end.toLong()) }
        }
        reload(expected, documentId, worldId)
    }
    fun removeReference(id: String) = action {
        val expected = route; val documentId = document; val worldId = world
        io { core().removeTextReference(id) }
        reload(expected, documentId, worldId)
    }
    fun restoreRevision(revision: Long, body: String) = action {
        val expected = route; val documentId = document; val worldId = world
        command(body) { doc ->
            check(route == expected && doc.id == documentId) { "编辑页面已变化" }
            val restored = io { core().restoreDocumentRevision(doc.id, doc.revision, revision) }
            if (route == expected) accepted(restored)
        }
        reload(expected, documentId, worldId)
    }
}
