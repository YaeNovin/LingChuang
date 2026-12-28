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
import com.mikepenz.markdown.m3.Markdown

@Composable fun ChatScreen(state: AppState, vm: AppViewModel) {
    if (state.conversationId == null) {
        Column(Modifier.fillMaxSize().padding(16.dp)) {
            Button(onClick = vm::newConversation) { Text("新建普通对话") }
            Text("可直接询问；不会自动附加作品或世界资料。", Modifier.padding(vertical = 16.dp))
            LazyColumn(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                items(state.conversations, key = { it.id }) { conversation -> ElevatedCard(Modifier.fillMaxWidth().clickable { vm.openConversation(conversation.id) }) { Text(conversation.title, Modifier.padding(20.dp)) } }
            }
        }
        return
    }
    val input = rememberTextFieldState()
    val active = state.generation?.takeIf { it.conversationId == state.conversationId }
    val busy = state.sending || active?.status in listOf("queued", "streaming")
    Column(Modifier.fillMaxSize().padding(horizontal = 16.dp)) {
        Text("普通对话 · ${state.model.ifBlank { "尚未配置模型" }}", style = MaterialTheme.typography.labelMedium, modifier = Modifier.padding(bottom = 12.dp))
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
                        (live?.error ?: message.error).takeIf { it.isNotBlank() }?.let { Text(it, color = MaterialTheme.colorScheme.error) }
                    }
                }
            }
        }
        if (busy) TextButton(onClick = vm::stop) { Text("停止生成") }
        else if (state.messages.lastOrNull()?.role == "assistant") TextButton(onClick = vm::retry) { Text("重新生成（保留本次回复）") }
        state.lastAttempt?.let { attempt -> Text("${attempt.model} · 输入 ${attempt.inputTokens} / 输出 ${attempt.outputTokens} tokens${if (attempt.retryOf.isNotEmpty()) " · 重试" else ""}", style = MaterialTheme.typography.labelSmall) }
        OutlinedTextField(state = input, label = { Text("输入问题") }, modifier = Modifier.fillMaxWidth().heightIn(max = 160.dp).testTag("chat_input"))
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) { Button(onClick = { val prompt = input.text.toString(); vm.send(prompt) { input.edit { replace(0, length, "") } } }, enabled = !busy && input.text.isNotBlank() && input.composition == null && UnicodeText.isWellFormed(input.text.toString())) { Text("发送") } }
    }
}
fun statusLabel(status: String): String = when (status) { "queued" -> "等待中"; "streaming" -> "接收中"; "stopped" -> "已停止"; "incomplete", "interrupted" -> "未完整结束"; "failed" -> "生成失败"; else -> status }
