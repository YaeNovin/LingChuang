package io.github.yeanovin.lingchuang

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import io.github.yeanovin.lingchuang.bridge.ChatItem
import com.mikepenz.markdown.m3.Markdown

@Composable fun ChatScreen(state: AppState, vm: AppViewModel) {
    if (state.conversationId == null) {
        Column(Modifier.fillMaxSize().padding(16.dp)) {
            Button(onClick = vm::newConversation) { Text("新建普通对话") }
            Text("可直接询问；不会自动附加作品或世界资料。", Modifier.padding(vertical = 16.dp))
            LazyColumn(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                if (state.hasMoreConversations) item { TextButton(onClick = { vm.moreScopes("conversation") }) { Text("加载更多对话") } }
                items(state.conversations, key = { it.id }) { conversation -> ElevatedCard(Modifier.fillMaxWidth().clickable { vm.openConversation(conversation.id) }) { Text(conversation.title, Modifier.padding(20.dp)) } }
            }
        }
        return
    }
    var chooseContext by remember { mutableStateOf(false) }
    var previewContext by remember { mutableStateOf(false) }
    var branches by remember { mutableStateOf(false) }
    var editing by remember { mutableStateOf<ChatItem?>(null) }
    val input = rememberTextFieldState()
    val active = state.generation?.takeIf { it.conversationId == state.conversationId }
    val busy = state.sending || active?.status in listOf("queued", "streaming")
    Column(Modifier.fillMaxSize().padding(horizontal = 16.dp)) {
        Text("${if (state.attachedContext == null) "普通对话" else "引用资料对话"} · ${state.model.ifBlank { "尚未配置模型" }}", style = MaterialTheme.typography.labelMedium, modifier = Modifier.padding(bottom = 12.dp))
        androidx.compose.foundation.lazy.LazyRow {
            item { TextButton(onClick = vm::openProviders, enabled = !busy) { Text("供应商") } }
            item { TextButton(onClick = { chooseContext = true }, enabled = !busy) { Text("选择资料") } }
            item { TextButton(onClick = { vm.loadBranches(); branches = true }, enabled = !busy) { Text("历史分支") } }
        }
        state.attachedContext?.let { info -> Row { TextButton(onClick = { previewContext = true }) { Text("查看 ${info.sources.size} 条资料快照") }; TextButton(onClick = { vm.attachContext(null) }, enabled = !busy) { Text("移除") } } }
        LazyColumn(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(12.dp), contentPadding = PaddingValues(bottom = 16.dp)) {
            if (state.hasOlderMessages) item { TextButton(onClick = vm::loadOlderMessages, enabled = !state.loadingOlder) { Text(if (state.loadingOlder) "加载中…" else "加载更早消息") } }
            items(state.messages, key = { it.id }) { message ->
                val live = active?.takeIf { it.messageId == message.id }
                val body = live?.text ?: message.body
                val status = live?.status ?: message.status
                Card(Modifier.fillMaxWidth(), colors = CardDefaults.cardColors(containerColor = if (message.role == "user") MaterialTheme.colorScheme.secondaryContainer else MaterialTheme.colorScheme.surfaceContainer)) {
                    Column(Modifier.padding(16.dp)) {
                        Text(if (message.role == "user") "你" else "模型", style = MaterialTheme.typography.labelMedium)
                        SelectionContainer { if (body.isEmpty()) Text(if (status == "queued") "等待响应…" else "暂无文本") else if (message.role == "assistant" && status !in listOf("queued", "streaming")) Markdown(body) else Text(body) }
                        if (message.role == "assistant" && status != "complete") Text(statusLabel(status), style = MaterialTheme.typography.labelSmall)
                        if (message.role == "user") TextButton(onClick = { editing = message }, enabled = !busy) { Text("修改并新建分支") }
                        (live?.error ?: message.error).takeIf { it.isNotBlank() }?.let { Text(it, color = MaterialTheme.colorScheme.error) }
                    }
                }
            }
        }
        if (busy) TextButton(onClick = vm::stop) { Text("停止生成") }
        else if (state.messages.lastOrNull()?.role == "assistant") TextButton(onClick = vm::retry) { Text("重新生成（保留本次回复）") }
        state.lastAttempt?.let { attempt ->
            Text("${attempt.model} · ${protocolLabel(attempt.protocol)} · 输入 ${attempt.inputTokens} / 输出 ${attempt.outputTokens} tokens${if (attempt.retryOf.isNotEmpty()) " · 重试" else ""}", style = MaterialTheme.typography.labelSmall)
            if (attempt.inputTokens == 0uL || attempt.outputTokens == 0uL) Text("0 也可能表示服务未报告用量。", style = MaterialTheme.typography.labelSmall)
        }
        OutlinedTextField(state = input, label = { Text("输入问题") }, modifier = Modifier.fillMaxWidth().heightIn(max = 160.dp).testTag("chat_input"))
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) { Button(onClick = { val prompt = input.text.toString(); vm.send(prompt) { input.edit { replace(0, length, "") } } }, enabled = !busy && input.text.isNotBlank() && input.composition == null && UnicodeText.isWellFormed(input.text.toString())) { Text("发送") } }
    }
    if (chooseContext) ContextPicker(vm.contexts, state.worlds, onAccept = vm::attachContext, close = { chooseContext = false })
    if (previewContext) state.attachedContext?.let { ContextPreview(it) { previewContext = false } }
    if (branches) AlertDialog(onDismissRequest = { branches = false }, title = { Text("选择历史路径") }, text = { LazyColumn(Modifier.heightIn(max = 400.dp)) { items(state.branches, key = { it.id }) { branch -> TextButton(onClick = { vm.selectBranch(branch.id); branches = false }) { Text("${if (branch.active) "当前 · " else ""}${statusLabel(branch.status)} · ${branch.preview.ifBlank { "无文本" }}") } }; if (state.branches.size >= 100) item { TextButton(onClick = vm::moreBranches) { Text("加载更早分支") } } } }, confirmButton = { TextButton(onClick = { branches = false }) { Text("关闭") } })
    editing?.let { message -> var value by remember(message.id) { mutableStateOf(message.body) }; AlertDialog(onDismissRequest = { editing = null }, title = { Text("修改后重发") }, text = { Column { Text("原消息及后续回复保留在原分支。新请求仅使用所选路径。") ; OutlinedTextField(value, { value = it }, label = { Text("问题") }, modifier = Modifier.heightIn(max = 240.dp)) } }, confirmButton = { TextButton(onClick = { vm.editMessage(message.id, value); editing = null }, enabled = value.isNotBlank() && UnicodeText.isWellFormed(value)) { Text("建立分支并发送") } }, dismissButton = { TextButton(onClick = { editing = null }) { Text("取消") } }) }
}
fun statusLabel(status: String): String = when (status) { "prepared" -> "待发送"; "starting" -> "启动中"; "generated" -> "已生成"; "applied" -> "已采纳"; "reverted" -> "已撤销"; "queued" -> "等待中"; "streaming" -> "接收中"; "stopped" -> "已停止"; "incomplete", "interrupted" -> "未完整结束"; "failed" -> "生成失败"; else -> status }

fun protocolLabel(value: String): String = when(value) { "openai_responses" -> "OpenAI Responses"; "anthropic" -> "Anthropic Messages"; "google" -> "Google GenerateContent"; else -> "OpenAI Chat" }
