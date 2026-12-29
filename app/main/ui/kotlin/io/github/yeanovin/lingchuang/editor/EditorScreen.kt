package io.github.yeanovin.lingchuang

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.text.input.InputTransformation
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.unit.dp
import io.github.yeanovin.lingchuang.bridge.*
import io.github.yeanovin.lingchuang.bridge.findInText
import io.github.yeanovin.lingchuang.bridge.replaceText
import io.github.yeanovin.lingchuang.bridge.textMetrics
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

@Composable fun EditorScreen(state: AppState, vm: AppViewModel) {
    val doc = state.document ?: return
    key(doc.id) {
        val text = rememberTextFieldState(initialText = state.draftBody)
        var findDialog by remember { mutableStateOf(false) }
        var attachments by remember { mutableStateOf(false) }
        val history = remember { EditHistory(state.draftBody) }
        var historyVersion by remember { mutableIntStateOf(0) }
        var formatting by remember { mutableStateOf(false) }
        var formatOriginal by remember { mutableStateOf("") }
        var formatPreview by remember { mutableStateOf("") }
        var formatRevision by remember { mutableLongStateOf(0) }
        var formatChunks by remember { mutableStateOf<List<String>>(emptyList()) }
        var names by remember { mutableStateOf<List<String>>(emptyList()) }
        var statistics by remember { mutableStateOf(false) }
        var details by remember { mutableStateOf(false) }
        var revisions by remember { mutableStateOf(false) }
        var assistant by remember { mutableStateOf(false) }
        var feedback by remember { mutableStateOf("") }
        val coroutine = rememberCoroutineScope()
        fun applyEdit(value: String, start: Int = value.length, end: Int = start) {
            history.record(value, start, end); historyVersion++
            text.edit { replace(0, length, value); selection = TextRange(start, end) }
            vm.updateDraft(body = value)
        }
        LaunchedEffect(state.editorEpoch) {
            if (text.composition == null && state.draftBody != text.text.toString() && !state.dirty) applyEdit(state.draftBody)
        }
        var lastMetricsText by remember { mutableStateOf<String?>(null) }
        var metrics by remember { mutableStateOf("") }
        val focus = remember { FocusRequester() }
        LaunchedEffect(text) {
            snapshotFlow { if (text.composition == null) Triple(text.text.toString(), text.selection.start, text.selection.end) else null }.distinctUntilChanged().collect { value ->
                if (value != null && UnicodeText.isWellFormed(value.first)) {
                    history.record(value.first, value.second, value.third); historyVersion++
                    vm.updateDraft(body = value.first)
                    if (lastMetricsText != value.first) {
                        lastMetricsText = value.first
                        val result = withContext(Dispatchers.Default) { textMetrics(value.first) }
                        metrics = "${result.graphemeCount} 字素"
                    }
                }
            }
        }
        Column(Modifier.fillMaxSize().padding(horizontal = 16.dp)) {
            OutlinedTextField(state.draftTitle, { vm.updateDraft(title = it) }, label = { Text("标题") }, singleLine = true, enabled = !state.editorCommand, modifier = Modifier.fillMaxWidth())
            TextButton(onClick = { attachments = true }) { Text("附件（${state.assets.size}）") }
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                Text("$metrics · ${if (state.dirty || text.composition != null) "待保存" else "已保存"}", Modifier.padding(vertical = 14.dp), style = MaterialTheme.typography.labelMedium)
                Row { TextButton(onClick = { findDialog = true }, enabled = text.composition == null && !state.editorCommand) { Text("查找替换") }; TextButton(onClick = vm::saveNow, enabled = text.composition == null && !state.editorCommand) { Text("保存") } }
            }
            LazyRow(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                item { TextButton(onClick = { history.undo()?.let { value -> text.edit { replace(0, length, value.text); selection = TextRange(value.start, value.end) }; vm.updateDraft(body = value.text); historyVersion++ } }, enabled = historyVersion >= 0 && history.canUndo && text.composition == null && !state.editorCommand) { Text("撤销") } }
                item { TextButton(onClick = { history.redo()?.let { value -> text.edit { replace(0, length, value.text); selection = TextRange(value.start, value.end) }; vm.updateDraft(body = value.text); historyVersion++ } }, enabled = history.canRedo && text.composition == null && !state.editorCommand) { Text("重做") } }
                item { TextButton(onClick = { coroutine.launch { try { val original = text.text.toString(); vm.editorCommand(original) { current -> formatOriginal = original; formatRevision = current.revision; formatPreview = withContext(Dispatchers.Default) { formatText(original) }; formatChunks = withContext(Dispatchers.Default) { textChunks(formatPreview, 4096u) }; formatting = true } } catch (e: Exception) { feedback = e.message ?: "无法预览排版" } } }, enabled = text.composition == null && !state.editorCommand) { Text("排版预览") } }
                item { TextButton(onClick = { names = quickNames(System.nanoTime().toULong()) }, enabled = text.composition == null && !state.editorCommand) { Text("快速取名") } }
                item { TextButton(onClick = { statistics = true }) { Text("统计") } }
                item { TextButton(onClick = { details = true }, enabled = text.composition == null && !state.editorCommand) { Text("正文引用") } }
                item { TextButton(onClick = { revisions = true }, enabled = text.composition == null && !state.editorCommand) { Text("修订") } }
                if (doc.kind == "chapter") item { TextButton(onClick = { assistant = true }, enabled = text.composition == null && !state.editorCommand) { Text("AI 建议") } }
            }
            if (feedback.isNotBlank()) Text(feedback, color = MaterialTheme.colorScheme.error)
            BasicTextField(state = text, inputTransformation = InputTransformation { if (vm.state.value.editorCommand) revertAllChanges() }, readOnly = state.editorCommand, modifier = Modifier.fillMaxWidth().weight(1f).background(MaterialTheme.colorScheme.surfaceContainerLow).padding(16.dp).focusRequester(focus).testTag("document_body").semantics { contentDescription = "正文编辑" }, textStyle = MaterialTheme.typography.bodyLarge.copy(color = MaterialTheme.colorScheme.onSurface))
            Spacer(Modifier.height(12.dp))
        }
        if (formatting) AlertDialog(onDismissRequest = { formatting = false }, title = { Text("排版差异预览") }, text = { LazyColumn(Modifier.heightIn(max = 400.dp)) { item { Text("调整段首缩进、行尾空格和重复空行；确认后作为一次操作，可完整撤销。") }; items(formatChunks) { Text(it) } } }, confirmButton = { TextButton(onClick = { if (text.text.toString() == formatOriginal && vm.state.value.document?.revision == formatRevision && text.composition == null) { applyEdit(formatPreview); formatting = false } else feedback = "正文或修订已变化，请重新预览" }) { Text("应用排版") } }, dismissButton = { TextButton(onClick = { formatting = false }) { Text("取消") } })
        if (names.isNotEmpty()) AlertDialog(onDismissRequest = { names = emptyList() }, title = { Text("快速取名") }, text = { Column { Text("在当前光标或选区插入；可通过撤销恢复。") ; names.forEach { name -> TextButton(onClick = { coroutine.launch { try { val original = text.text.toString(); val range = text.selection; val updated = withContext(Dispatchers.Default) { replaceText(original, range.min.toULong(), range.max.toULong(), name) }; if (text.text.toString() == original && text.composition == null) { applyEdit(updated, range.min + name.length); names = emptyList() } } catch (e: Exception) { feedback = e.message ?: "无法插入名称" } } }) { Text(name) } } } }, confirmButton = { TextButton(onClick = { names = emptyList() }) { Text("关闭") } })
        if (statistics) { var info by remember { mutableStateOf<TextMetrics?>(null) }; LaunchedEffect(Unit) { info = withContext(Dispatchers.Default) { textMetrics(text.text.toString()) } }; AlertDialog(onDismissRequest = { statistics = false }, title = { Text("文本统计") }, text = { info?.let { Text("UTF-8 字节：${it.utf8Bytes}\nUTF-16 代码单元：${it.utf16Units}\nUnicode 标量：${it.scalarCount}\n扩展字素簇：${it.graphemeCount}\n字素不等于传统中文作品的字数。") } }, confirmButton = { TextButton(onClick = { statistics = false }) { Text("关闭") } }) }
        if (details || revisions) EditorDetailsDialog(state, vm, { text.text.toString() }, { text.selection.min to text.selection.max }, revisions) { details = false; revisions = false }
        if (assistant) WritingAssistantDialog(state, vm, { text.text.toString() }, { text.selection.min to text.selection.max }, text.composition == null && !state.editorCommand) { assistant = false }
        if (attachments) AttachmentDialog(state, vm) { attachments = false }
        if (findDialog) {
            var query by remember { mutableStateOf("") }; var replacement by remember { mutableStateOf("") }; var feedback by remember { mutableStateOf("") }
            val coroutine = rememberCoroutineScope()
            AlertDialog(onDismissRequest = { findDialog = false }, title = { Text("查找替换") }, text = { Column { OutlinedTextField(query, { query = it }, label = { Text("查找内容") }, modifier = Modifier.testTag("find_query")); OutlinedTextField(replacement, { replacement = it }, label = { Text("替换为") }, modifier = Modifier.testTag("find_replacement")); Text(feedback) } }, confirmButton = {
                TextButton(enabled = text.composition == null && !state.editorCommand && query.isNotEmpty() && UnicodeText.isWellFormed(query) && UnicodeText.isWellFormed(replacement), onClick = {
                    coroutine.launch {
                        try {
                            val original = UnicodeText.requireValid(text.text.toString())
                            vm.editorCommand(original) { current ->
                                val hit = withContext(Dispatchers.Default) { findInText(original, query).firstOrNull() }
                                if (hit == null) feedback = "未找到匹配" else {
                                    val updated = withContext(Dispatchers.Default) { replaceText(original, hit.startUtf16, hit.endUtf16, replacement) }
                                    if (text.text.toString() == original && vm.state.value.document?.id == doc.id && vm.state.value.document?.revision == current.revision && text.composition == null) { applyEdit(updated); findDialog = false }
                                }
                            }
                        } catch (e: Exception) { feedback = e.message ?: "替换失败" }
                    }
                }) { Text("替换首处") }
            }, dismissButton = {
                Row {
                    TextButton(enabled = text.composition == null && !state.editorCommand && query.isNotEmpty() && UnicodeText.isWellFormed(query), onClick = {
                        coroutine.launch {
                            val original = text.text.toString()
                            val hits = withContext(Dispatchers.Default) { findInText(original, query) }
                            if (hits.isEmpty()) feedback = "未找到匹配" else if (text.text.toString() == original) { text.edit { selection = TextRange(hits.first().startUtf16.toInt(), hits.first().endUtf16.toInt()) }; findDialog = false; focus.requestFocus() }
                        }
                    }) { Text("定位") }
                    TextButton(onClick = { findDialog = false }) { Text("关闭") }
                }
            })
        }
    }
}
