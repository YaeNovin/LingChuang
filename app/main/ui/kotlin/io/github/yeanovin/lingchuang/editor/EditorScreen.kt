package io.github.yeanovin.lingchuang

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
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
        var metrics by remember { mutableStateOf("") }
        val focus = remember { FocusRequester() }
        LaunchedEffect(text) {
            snapshotFlow { if (text.composition == null) text.text.toString() else null }.distinctUntilChanged().collect { value ->
                if (value != null && UnicodeText.isWellFormed(value)) {
                    vm.updateDraft(body = value)
                    val result = withContext(Dispatchers.Default) { textMetrics(value) }
                    metrics = "${result.graphemeCount} 字素"
                }
            }
        }
        Column(Modifier.fillMaxSize().padding(horizontal = 16.dp)) {
            OutlinedTextField(state.draftTitle, { vm.updateDraft(title = it) }, label = { Text("标题") }, singleLine = true, modifier = Modifier.fillMaxWidth())
            TextButton(onClick = { attachments = true }) { Text("附件（${state.assets.size}）") }
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                Text("$metrics · ${if (state.dirty || text.composition != null) "待保存" else "已保存"}", Modifier.padding(vertical = 14.dp), style = MaterialTheme.typography.labelMedium)
                Row { TextButton(onClick = { findDialog = true }) { Text("查找替换") }; TextButton(onClick = vm::saveNow, enabled = text.composition == null) { Text("保存") } }
            }
            BasicTextField(state = text, modifier = Modifier.fillMaxWidth().weight(1f).background(MaterialTheme.colorScheme.surfaceContainerLow).padding(16.dp).focusRequester(focus).testTag("document_body").semantics { contentDescription = "正文编辑" }, textStyle = MaterialTheme.typography.bodyLarge.copy(color = MaterialTheme.colorScheme.onSurface))
            Spacer(Modifier.height(12.dp))
        }
        if (attachments) AttachmentDialog(state, vm) { attachments = false }
        if (findDialog) {
            var query by remember { mutableStateOf("") }; var replacement by remember { mutableStateOf("") }; var feedback by remember { mutableStateOf("") }
            val coroutine = rememberCoroutineScope()
            AlertDialog(onDismissRequest = { findDialog = false }, title = { Text("查找替换") }, text = { Column { OutlinedTextField(query, { query = it }, label = { Text("查找内容") }, modifier = Modifier.testTag("find_query")); OutlinedTextField(replacement, { replacement = it }, label = { Text("替换为") }, modifier = Modifier.testTag("find_replacement")); Text(feedback) } }, confirmButton = {
                TextButton(enabled = query.isNotEmpty() && UnicodeText.isWellFormed(query) && UnicodeText.isWellFormed(replacement), onClick = {
                    coroutine.launch {
                        try {
                            val original = UnicodeText.requireValid(text.text.toString())
                            val hit = withContext(Dispatchers.Default) { findInText(original, query).firstOrNull() }
                            if (hit == null) feedback = "未找到匹配" else if (text.text.toString() == original) {
                                val updated = withContext(Dispatchers.Default) { replaceText(original, hit.startUtf16, hit.endUtf16, replacement) }
                                if (text.text.toString() == original) { text.edit { replace(0, length, updated) }; findDialog = false }
                            }
                        } catch (e: Exception) { feedback = e.message ?: "替换失败" }
                    }
                }) { Text("替换首处") }
            }, dismissButton = {
                Row {
                    TextButton(enabled = query.isNotEmpty() && UnicodeText.isWellFormed(query), onClick = {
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
