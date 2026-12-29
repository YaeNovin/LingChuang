package io.github.yeanovin.lingchuang

import io.github.yeanovin.lingchuang.bridge.*
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.*

data class WritingState(
    val bookId: String? = null, val details: BookDetails? = null,
    val kind: String = "chapter", val trash: Boolean = false,
    val items: List<WritingItem> = emptyList(), val volumes: List<WritingItem> = emptyList(),
    val hasMoreVolumes: Boolean = false, val hasMoreBookTrash: Boolean = false, val hasMore: Boolean = false, val busy: Boolean = false, val error: String? = null,
    val trashedBooks: List<WritingItem> = emptyList(), val coverVersion: Long = 0,
)
class WritingPresenter(
    private val core: () -> AppClient, private val scope: CoroutineScope,
    private val openDocument: (String) -> Unit, private val booksChanged: suspend () -> Unit,
) {
    private val mutable = MutableStateFlow(WritingState())
    val state = mutable.asStateFlow()
    private var route = 0L
    private suspend fun <T> io(block: () -> T): T = withContext(Dispatchers.IO) { block() }
    private fun action(expected: Long = route, block: suspend () -> Unit) = scope.launch {
        if (route != expected) return@launch
        try { block() } catch (e: CancellationException) { throw e }
        catch (e: Exception) { if (route == expected) mutable.update { it.copy(busy = false, error = e.message ?: "操作失败") } }
    }
    fun openBook(id: String?): Job {
        val expected = ++route
        mutable.value = WritingState(bookId = id)
        return action(expected) { if (id != null) reload(expected) }
    }
    private suspend fun reload(expected: Long = route) {
        if (route != expected) return
        val before = state.value; val book = before.bookId ?: return
        val details = io { core().bookDetails(book) }
        val items = io { core().writingPage(book, before.kind, before.trash, "") }
        val volumes = io { core().writingPage(book, "volume", false, "") }
        if (route == expected) mutable.update { it.copy(details = details, items = items, volumes = volumes, hasMoreVolumes = volumes.size == 100, hasMore = items.size == 100, busy = false) }
    }
    fun refresh() = action { reload() }
    fun select(kind: String, trash: Boolean = state.value.trash): Job {
        val expected = ++route
        mutable.update { it.copy(kind = kind, trash = trash, items = emptyList(), busy = true) }
        return action(expected) { reload(expected) }
    }
    fun more() = action {
        val before = state.value; val book = before.bookId ?: return@action; val expected = route
        val page = io { core().writingPage(book, before.kind, before.trash, before.items.lastOrNull()?.id ?: "") }
        if (route == expected) mutable.update { it.copy(items = (it.items + page).distinctBy { v -> v.id }, hasMore = page.size == 100) }
    }
    fun moreVolumes() = action {
        val before = state.value; val book = before.bookId ?: return@action; val expected = route
        val rows = io { core().writingPage(book, "volume", false, before.volumes.lastOrNull()?.id ?: "") }
        if (route == expected) mutable.update { it.copy(volumes = (it.volumes + rows).distinctBy { v -> v.id }, hasMoreVolumes = rows.size == 100) }
    }
    fun moreBookTrash(project: String) = action {
        val before = state.value; val expected = route
        val rows = io { core().bookTrashPage(project, before.trashedBooks.lastOrNull()?.id ?: "") }
        if (route == expected) mutable.update { it.copy(trashedBooks = (it.trashedBooks + rows).distinctBy { b -> b.id }, hasMoreBookTrash = rows.size == 100) }
    }
    fun create(title: String) = action {
        val before = state.value; val book = before.bookId ?: return@action; val expected = route
        val item = io { core().createWritingItem(book, before.kind, UnicodeText.requireValid(title), "") }
        if (route == expected) { reload(expected); if (item.kind != "volume") openDocument(item.id) }
    }
    fun open(item: WritingItem) { if (!item.trashed && item.kind != "volume") openDocument(item.id) }
    fun trash(item: WritingItem, value: Boolean) = action { val expected = route; io { core().trashWriting(item.kind, item.id, value) }; if (route == expected) reload(expected) }
    fun move(item: WritingItem, up: Boolean) = action { val expected = route; io { core().moveWriting(item.kind, item.id, up) }; if (route == expected) reload(expected) }
    fun assign(item: WritingItem, volume: String) = action { val expected = route; io { core().assignVolume(item.id, item.revision, volume) }; if (route == expected) reload(expected) }
    fun rename(item: WritingItem, title: String) = action { val expected = route; io { core().renameVolume(item.id, item.revision, UnicodeText.requireValid(title)) }; if (route == expected) reload(expected) }
    fun saveDetails(title: String, synopsis: String, description: String, saved: () -> Unit = {}) = action {
        val d = state.value.details ?: return@action; val expected = route
        io { core().saveBookDetails(d.id, d.revision, UnicodeText.requireValid(title), UnicodeText.requireValid(synopsis), UnicodeText.requireValid(description)) }
        booksChanged(); if (route == expected) { reload(expected); saved() }
    }
    fun coverChanged() = action { val expected = route; if (state.value.bookId != null) { reload(expected); if (route == expected) mutable.update { it.copy(coverVersion = it.coverVersion + 1) } } }
    fun removeCover() = action { val book = state.value.bookId ?: return@action; val expected = route; io { core().removeBookCover(book) }; if (route == expected) { reload(expected); mutable.update { it.copy(coverVersion = it.coverVersion + 1) } } }
    fun showBookTrash(project: String) = action { val expected = route; val rows = io { core().writingTrash(project) }; if (route == expected) mutable.update { it.copy(trashedBooks = rows, hasMoreBookTrash = rows.size == 100) } }
    fun restoreBook(project: String, id: String) = action { val expected = route; io { core().trashWriting("book", id, false) }; booksChanged(); if (route == expected) showBookTrash(project) }
    fun dismissError() { mutable.update { it.copy(error = null) } }
}
