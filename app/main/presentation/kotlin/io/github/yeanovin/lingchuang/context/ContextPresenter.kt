package io.github.yeanovin.lingchuang

import io.github.yeanovin.lingchuang.bridge.*
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.*

data class ContextPickerState(
    val worldId: String = "", val candidates: List<WorldEntity> = emptyList(), val selected: Set<String> = emptySet(),
    val drafts: Boolean = false, val secrets: Boolean = false, val budget: String = "8000", val hasMore: Boolean = false,
    val loading: Boolean = false, val preview: ContextInfo? = null, val error: String? = null,
)
class ContextPresenter(private val core: () -> AppClient, private val scope: CoroutineScope) {
    private val mutable = MutableStateFlow(ContextPickerState())
    val state = mutable.asStateFlow()
    private var route = 0L
    private suspend fun <T> io(block: () -> T): T = withContext(Dispatchers.IO) { block() }
    private fun action(expected: Long = route, block: suspend () -> Unit) = scope.launch {
        if (route != expected) return@launch
        try { block() } catch (e: CancellationException) { throw e } catch (e: Exception) { if (route == expected) mutable.update { it.copy(loading = false, error = e.message ?: "无法读取资料") } }
    }
    fun clear() { route++; mutable.value = ContextPickerState() }
    fun open(world: String) { mutable.value = ContextPickerState(); selectWorld(world) }
    fun selectWorld(world: String): Job {
        val expected = ++route
        mutable.value = ContextPickerState(worldId = world, loading = world.isNotBlank())
        return action(expected) {
            if (world.isBlank()) return@action
            val rows = io { core().entityPage(world, false, false, "") }
            if (route == expected) mutable.update { it.copy(candidates = rows, hasMore = rows.size == 50, loading = false) }
        }
    }
    fun visibility(drafts: Boolean, secrets: Boolean): Job {
        val world = state.value.worldId; val expected = ++route
        mutable.update { it.copy(drafts = drafts, secrets = secrets, selected = emptySet(), preview = null, candidates = emptyList(), loading = true) }
        return action(expected) {
            val rows = if (world.isBlank()) emptyList() else io { core().entityPage(world, drafts || secrets, false, "") }
            if (route == expected) mutable.update { it.copy(candidates = rows, hasMore = rows.size == 50, loading = false) }
        }
    }
    fun more() = action {
        val before = state.value; if (before.loading || !before.hasMore) return@action; val expected = route
        mutable.update { it.copy(loading = true) }
        val rows = io { core().entityPage(before.worldId, before.drafts || before.secrets, false, before.candidates.lastOrNull()?.id ?: "") }
        if (route == expected) mutable.update { it.copy(candidates = (it.candidates + rows).distinctBy { s -> s.id }, hasMore = rows.size == 50, loading = false) }
    }
    fun select(id: String) { mutable.update { it.copy(selected = if (id in it.selected) it.selected - id else if (it.selected.size < 16) it.selected + id else it.selected, preview = null) } }
    fun budget(value: String) { mutable.update { it.copy(budget = value, preview = null) } }
    fun build() = action {
        val before = state.value; val budget = before.budget.toULongOrNull() ?: error("请输入 1024–64000 的资料字节预算")
        require(budget in 1024uL..64000uL) { "资料字节预算应为 1024–64000" }
        val expected = route; mutable.update { it.copy(loading = true, error = null) }
        val result = io { core().buildContext(before.worldId, before.selected.toList(), budget, before.drafts, before.secrets) }
        if (route == expected) mutable.update { if (it.selected == before.selected && it.budget == before.budget && it.drafts == before.drafts && it.secrets == before.secrets) it.copy(preview = result, loading = false) else it.copy(loading = false) }
    }
}
