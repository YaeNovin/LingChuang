package io.github.yeanovin.lingchuang

import io.github.yeanovin.lingchuang.bridge.*
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.*

typealias EditorCommand = suspend (String, suspend (Document) -> Unit) -> Unit

data class AssistantState(
    val documentId: String = "", val context: ContextInfo? = null, val job: WritingJobInfo? = null,
    val result: WritingResultInfo? = null, val live: String = "", val busy: Boolean = false,
    val error: String? = null, val records: List<WritingJobInfo> = emptyList(),
    val proposal: ProposalInfo? = null, val proposalJson: String = "", val appliedProposal: Boolean = false,
)
class AssistantPresenter(
    private val core: () -> AppClient, private val scope: CoroutineScope,
    private val command: EditorCommand, private val accepted: (Document) -> Unit,
    private val start: suspend (String) -> String,
) {
    private val mutable = MutableStateFlow(AssistantState())
    val state = mutable.asStateFlow()
    private var poll: Job? = null
    private var route = 0L
    private suspend fun <T> io(block: () -> T): T = withContext(Dispatchers.IO) { block() }
    private fun action(expected: Long = route, block: suspend () -> Unit) = scope.launch {
        if (route != expected) return@launch
        try { block() } catch (e: CancellationException) { throw e }
        catch (e: Exception) { if (route == expected) mutable.update { it.copy(busy = false, error = e.message ?: "写作操作失败") } }
    }
    fun clear() { route++; poll?.cancel(); mutable.value = AssistantState() }
    fun open(id: String) {
        if (state.value.documentId != id) { clear(); mutable.value = AssistantState(documentId = id) }
        action { records() }
    }
    private suspend fun records() {
        val id = state.value.documentId
        if (id.isNotBlank()) { val rows = io { core().writingJobs(id) }; mutable.update { if (it.documentId == id) it.copy(records = rows) else it } }
    }
    fun chooseContext(value: ContextInfo) { if (!state.value.busy) { route++; mutable.update { it.copy(context = value, job = null, result = null, proposal = null, proposalJson = "", error = null, appliedProposal = false) } } }
    fun removeContext() { if (!state.value.busy) { route++; mutable.update { it.copy(context = null, job = null, result = null, proposal = null, error = null) } } }
    fun newJob() { if (!state.value.busy) { route++; poll?.cancel(); mutable.update { it.copy(job = null, result = null, live = "", proposal = null, proposalJson = "", appliedProposal = false, error = null) } } }
    fun prepare(mode: String, start: Int, end: Int, body: String): Job? {
        if (state.value.busy) return null
        val before = state.value; val expected = ++route
        mutable.update { it.copy(busy = true, error = null, result = null, live = "", proposal = null) }
        return action(expected) {
            command(body) { doc ->
                check(route == expected && doc.id == before.documentId) { "编辑页面已变化" }
                val job = io { core().prepareWritingJob(doc.id, doc.revision, mode, start.toLong(), end.toLong(), before.context?.id ?: "") }
                if (route == expected) mutable.update { it.copy(job = job, busy = false, proposalJson = "", appliedProposal = false) }
            }
            if (route == expected) records()
        }
    }
    fun send(body: String): Job? {
        val before = state.value; val job = before.job ?: return null
        if (before.busy || job.state != "prepared") return null
        val expected = ++route; mutable.update { it.copy(busy = true, error = null, live = "") }
        return action(expected) {
            var generation = ""
            command(body) { doc -> check(route == expected && doc.id == before.documentId) { "编辑页面已变化" }; generation = start(job.id) }
            if (route == expected) {
                mutable.update { it.copy(job = job.copy(generationId = generation, state = "generated")) }
                watch(job.id, generation, expected)
            }
        }
    }
    private fun watch(job: String, generation: String, expected: Long) {
        poll?.cancel()
        poll = action(expected) {
            var offset = 0uL; var live = ""
            while (currentCoroutineContext().isActive && route == expected) {
                val update = io { runCatching { core().generationUpdate(generation, offset) }.getOrNull() }
                if (update == null) { loadNow(job, expected); break }
                check(update.startUtf16 == offset) { "生成范围不一致，请重新加载记录" }
                offset = update.endUtf16
                live += update.snapshot.text
                var from = (live.length - 4096).coerceAtLeast(0)
                if (from < live.length && live[from].isLowSurrogate()) from++
                live = live.substring(from)
                if (route != expected) break
                mutable.update { it.copy(live = live) }
                if (update.snapshot.status !in listOf("queued", "streaming")) { loadNow(job, expected); break }
                delay(250)
            }
        }
    }
    fun stop() = action { state.value.job?.generationId?.takeIf { it.isNotBlank() }?.let { id -> io { core().stopGeneration(id) } } }
    private suspend fun loadNow(id: String, expected: Long): WritingResultInfo {
        val result = io { core().writingResult(id) }
        val context = result.job.contextId.takeIf { it.isNotBlank() }?.let { io { core().contextBundle(it) } }
        val proposal = io { core().proposalForJob(id) }
        if (route == expected) {
            mutable.update { it.copy(job = result.job, result = result, context = context, busy = result.status in listOf("queued", "streaming"), proposalJson = if (result.job.mode == "world_proposal") result.suggestion else "", proposal = proposal, appliedProposal = proposal != null, live = "") }
            records()
        }
        return result
    }
    fun load(id: String): Job? {
        if (state.value.busy) return null
        val expected = ++route; poll?.cancel(); mutable.update { it.copy(busy = true, error = null) }
        return action(expected) {
            val result = loadNow(id, expected)
            if (route == expected && result.status in listOf("queued", "streaming")) watch(id, result.job.generationId, expected)
        }
    }
    private fun changeText(body: String, undo: Boolean): Job? {
        val before = state.value; val id = before.job?.id ?: return null
        if (before.busy) return null
        val expected = ++route; mutable.update { it.copy(busy = true, error = null) }
        return action(expected) {
            command(body) { doc ->
                check(route == expected && doc.id == before.documentId) { "编辑页面已变化" }
                val result = io { if (undo) core().undoWritingJob(id) else core().applyWritingJob(id) }
                if (route == expected) accepted(result)
            }
            if (route == expected) loadNow(id, expected)
        }
    }
    fun apply(body: String) = changeText(body, false)
    fun undo(body: String) = changeText(body, true)
    fun proposalJson(value: String) { if (!state.value.busy) mutable.update { it.copy(proposalJson = value, proposal = null, appliedProposal = false) } }
    fun previewProposal(): Job? {
        val before = state.value; val id = before.job?.id ?: return null
        if (before.busy) return null
        val expected = ++route; mutable.update { it.copy(busy = true, error = null) }
        return action(expected) {
            val preview = io { core().previewWorldProposal(id, UnicodeText.requireValid(before.proposalJson)) }
            if (route == expected) mutable.update { it.copy(proposal = preview, busy = false, appliedProposal = false) }
        }
    }
    fun applyProposal(body: String): Job? {
        val before = state.value; val id = before.job?.id ?: return null
        if (before.busy || before.proposal == null) return null
        val expected = ++route; mutable.update { it.copy(busy = true, error = null) }
        return action(expected) {
            var receipt: ProposalInfo? = null
            command(body) { doc -> check(route == expected && doc.id == before.documentId) { "编辑页面已变化" }; receipt = io { core().applyWorldProposal(id, UnicodeText.requireValid(before.proposalJson)) } }
            if (route == expected) { loadNow(id, expected); mutable.update { it.copy(proposal = receipt, appliedProposal = true) } }
        }
    }
    fun undoProposal(): Job? {
        val before = state.value; val id = before.proposal?.id ?: return null
        if (before.busy) return null
        val expected = ++route; mutable.update { it.copy(busy = true, error = null) }
        return action(expected) {
            val result = io { core().undoWorldProposal(id) }
            if (route == expected) { mutable.update { it.copy(proposal = result, busy = false, appliedProposal = true, job = it.job?.copy(state = "reverted")) }; records() }
        }
    }
}
