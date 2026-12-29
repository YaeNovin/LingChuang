package io.github.yeanovin.lingchuang

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.yeanovin.lingchuang.bridge.*
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject

private data class PreviewPart(val label: String, val text: String)
@Composable private fun previewParts(key: Any?, sources: List<Pair<String, String>>): List<PreviewPart> {
    var parts by remember { mutableStateOf<List<PreviewPart>>(emptyList()) }
    LaunchedEffect(key) { parts = withContext(Dispatchers.Default) { sources.flatMap { (label, value) -> textChunks(value, 4096u).mapIndexed { index, chunk -> PreviewPart(if (index == 0) label else "", chunk) } } } }
    return parts
}
@Composable fun WritingAssistantDialog(state: AppState, vm: AppViewModel, body: () -> String, selection: () -> Pair<Int, Int>, canEdit: Boolean, close: () -> Unit) {
    val doc = state.document ?: return
    val assistant by vm.assistant.state.collectAsStateWithLifecycle()
    var mode by remember { mutableStateOf("rewrite") }
    var chooseContext by remember { mutableStateOf(false) }
    var inspectContext by remember { mutableStateOf(false) }
    var records by remember { mutableStateOf(false) }
    LaunchedEffect(doc.id) { vm.assistant.open(doc.id) }
    val job = assistant.job
    val result = assistant.result
    val proposal = assistant.proposal
    val sections = remember(proposal, result, job) { when {
        proposal != null -> proposal.changes.flatMap { c -> listOf("${if (c.kind == "relation") "关系" else "实体"} · 修改前" to (c.beforeJson ?: "不存在"), "修改后" to runCatching { JSONObject(c.afterJson).toString(2) }.getOrDefault(c.afterJson)) }
        result != null && job?.mode != "world_proposal" -> listOf("原选区" to result.originalSelection.ifEmpty { "在光标处插入" }, "模型建议" to result.suggestion)
        job != null -> listOf("将发送的写作请求" to job.prompt)
        else -> emptyList()
    } }
    val parts = previewParts(listOf(job?.id, result?.status, proposal?.id, result?.suggestion), sections)
    Dialog(onDismissRequest = close, properties = DialogProperties(usePlatformDefaultWidth = false)) {
        Surface(Modifier.fillMaxWidth().fillMaxHeight(0.94f).padding(16.dp), shape = MaterialTheme.shapes.extraLarge) {
            Column(Modifier.padding(16.dp)) {
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) { Text("写作 AI 建议", style = MaterialTheme.typography.titleLarge); TextButton(onClick = close) { Text("关闭") } }
                Text("${state.model.ifBlank { "请先配置模型" }} · 正文不会自动改变", style = MaterialTheme.typography.labelSmall)
                LazyColumn(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    item { LazyRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) { items(listOf("rewrite" to "改写", "continue" to "续写", "complete" to "补全", "world_proposal" to "世界草案")) { (value, label) -> FilterChip(selected = (job?.mode ?: mode) == value, onClick = { mode = value }, enabled = job == null && !assistant.busy, label = { Text(label) }) } } }
                    item { Row { TextButton(onClick = { chooseContext = true }, enabled = job == null && !assistant.busy) { Text(if (assistant.context == null) "选择引用资料（可选）" else "已选资料") }; assistant.context?.let { TextButton(onClick = { inspectContext = true }) { Text("查看发送快照") }; if (job == null) TextButton(onClick = vm.assistant::removeContext, enabled = !assistant.busy) { Text("移除") } } } }
                    if (job == null) item {
                        Text("先在正文选择需要改写的文字或放置光标。续写和补全会预览有限的前后文；世界草案需要明确选择世界资料。")
                        Button(onClick = { val range = selection(); vm.assistant.prepare(mode, range.first, range.second, body()) }, enabled = !assistant.busy && canEdit && (mode != "world_proposal" || assistant.context != null)) { Text("准备并预览请求") }
                    }
                    assistant.error?.let { message -> item { Text(message, color = MaterialTheme.colorScheme.error) } }
                    if (job != null) item { Text("来源：章节 r${job.baseRevision} · UTF-16 [${job.startUtf16}, ${job.endUtf16}) · ${statusLabel(result?.status ?: job.state)}", style = MaterialTheme.typography.labelSmall) }
                    if (assistant.busy) item { LinearProgressIndicator(Modifier.fillMaxWidth()); Text("生成片段预览：${assistant.live}"); TextButton(onClick = vm.assistant::stop) { Text("停止生成") } }
                    if (job?.mode == "world_proposal" && result != null && !assistant.appliedProposal) item {
                        OutlinedTextField(assistant.proposalJson, vm.assistant::proposalJson, label = { Text("提案 JSON，可审阅修改") }, modifier = Modifier.fillMaxWidth().heightIn(max = 240.dp), minLines = 5, enabled = !assistant.busy)
                        TextButton(onClick = vm.assistant::previewProposal, enabled = !assistant.busy && result.status == "complete" && UnicodeText.isWellFormed(assistant.proposalJson)) { Text("校验整批提案并查看差异") }
                    }
                    items(parts) { part -> Column { if (part.label.isNotBlank()) Text(part.label, style = MaterialTheme.typography.titleSmall); Text(part.text) } }
                    if (proposal != null) item { Text("应用后条目保持为草案；更新现有条目也会改为草案。撤销会移除同批新建条目，并检查后续引用与修改。", color = MaterialTheme.colorScheme.tertiary) }
                }
                LazyRow {
                    if (job?.state == "prepared") item { Button(onClick = { vm.assistant.send(body()) }, enabled = !assistant.busy && canEdit && state.hasKey && state.model.isNotBlank()) { Text("发送写作请求") } }
                    if (result?.status == "complete" && job?.state == "generated" && job.mode != "world_proposal") item { Button(onClick = { vm.assistant.apply(body()) }, enabled = !assistant.busy && canEdit) { Text("采纳建议") } }
                    if (job?.state == "applied" && job.mode != "world_proposal") item { TextButton(onClick = { vm.assistant.undo(body()) }, enabled = !assistant.busy && canEdit && job.appliedRevision == state.document.revision) { Text("撤销此次采纳") } }
                    if (proposal != null && !assistant.appliedProposal) item { Button(onClick = { vm.assistant.applyProposal(body()) }, enabled = !assistant.busy && canEdit) { Text("整批应用为草案") } }
                    if (proposal != null && assistant.appliedProposal && !proposal.reverted) item { TextButton(onClick = vm.assistant::undoProposal, enabled = !assistant.busy) { Text("撤销整批提案") } }
                    item { TextButton(onClick = vm.assistant::newJob, enabled = !assistant.busy) { Text("新建议") } }
                    item { TextButton(onClick = { records = true }, enabled = !assistant.busy) { Text("生成记录") } }
                }
            }
        }
    }
    if (chooseContext) ContextPicker(vm.contexts, state.worlds, initialWorld = state.books.firstOrNull { it.id == state.bookId }?.worldId ?: "", onAccept = vm.assistant::chooseContext, close = { chooseContext = false })
    if (inspectContext) assistant.context?.let { ContextPreview(it) { inspectContext = false } }
    if (records) AlertDialog(onDismissRequest = { records = false }, title = { Text("写作生成记录") }, text = { LazyColumn(Modifier.heightIn(max = 400.dp)) { items(assistant.records, key = { it.id }) { item -> TextButton(onClick = { vm.assistant.load(item.id); records = false }) { Text("${item.mode} · r${item.baseRevision} · ${statusLabel(item.state)}") } }; if (assistant.records.isEmpty()) item { Text("还没有写作建议记录。") } } }, confirmButton = { TextButton(onClick = { records = false }) { Text("关闭") } })
}
