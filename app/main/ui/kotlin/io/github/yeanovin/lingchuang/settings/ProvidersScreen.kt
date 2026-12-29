package io.github.yeanovin.lingchuang

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.text.input.TextObfuscationMode
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import io.github.yeanovin.lingchuang.bridge.ProviderSettings

private val providerNames = mapOf("openai" to "OpenAI", "claude" to "Claude", "gemini" to "Gemini", "deepseek" to "DeepSeek", "qwen" to "千问", "legacy" to "原有兼容连接")
private val protocolNames = linkedMapOf("openai_chat" to "OpenAI Chat Completions", "openai_responses" to "OpenAI Responses", "anthropic" to "Anthropic Messages", "google" to "Google GenerateContent")
@Composable fun ProvidersScreen(state: AppState, vm: AppViewModel) {
    var choosing by remember { mutableStateOf(false) }
    var protocolMenu by remember { mutableStateOf(false) }
    var modelsMenu by remember { mutableStateOf(false) }
    key(state.providerId, state.baseUrl, state.model, state.protocol, state.parametersJson, state.stream) {
        var base by remember { mutableStateOf(state.baseUrl) }
        var model by remember { mutableStateOf(state.model) }
        var protocol by remember { mutableStateOf(state.protocol) }
        var parameters by remember { mutableStateOf(state.parametersJson) }
        var stream by remember { mutableStateOf(state.stream) }
        val key = rememberTextFieldState()
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Text("供应商", style = MaterialTheme.typography.titleLarge)
            Box {
                OutlinedButton(onClick = { choosing = true }) { Text(providerNames[state.providerId] ?: state.providerId) }
                DropdownMenu(expanded = choosing, onDismissRequest = { choosing = false }) { state.profiles.forEach { p -> DropdownMenuItem(text = { Text(providerNames[p.id] ?: p.id) }, onClick = { choosing = false; vm.selectProvider(p.id) }) } }
            }
            Text("各供应商配置与密钥分别保存。切换后使用已保存的连接。")
            OutlinedTextField(base, { base = it }, label = { Text("基础地址（保留 /v1 或 /v1beta）") }, singleLine = true, modifier = Modifier.fillMaxWidth())
            Box {
                OutlinedButton(onClick = { protocolMenu = true }) { Text(protocolNames[protocol] ?: protocol) }
                DropdownMenu(protocolMenu, { protocolMenu = false }) { protocolNames.forEach { (id, name) -> DropdownMenuItem(text = { Text(name) }, onClick = { protocol = id; parameters = "{}"; protocolMenu = false }) } }
            }
            Text("协议必须与服务端支持的接口一致；不会根据模型名称自动改写协议。", style = MaterialTheme.typography.bodySmall)
            OutlinedTextField(model, { model = it }, label = { Text("模型 ID（可手填）") }, singleLine = true, modifier = Modifier.fillMaxWidth())
            if (state.models.isNotEmpty()) Box {
                TextButton(onClick = { modelsMenu = true }) { Text("从服务返回的 ${state.models.size} 个模型中选择") }
                if (modelsMenu) {
                    var query by remember { mutableStateOf("") }
                    val visible = remember(query, state.models) { state.models.filter { it.contains(query, ignoreCase = true) } }
                    AlertDialog(onDismissRequest = { modelsMenu = false }, title = { Text("选择模型") }, text = {
                        Column { OutlinedTextField(query, { query = it }, label = { Text("搜索服务返回的模型") }, singleLine = true); LazyColumn(Modifier.heightIn(max = 360.dp)) { items(visible, key = { it }) { id -> TextButton(onClick = { model = id; modelsMenu = false }) { Text(id) } } } }
                    }, confirmButton = { TextButton(onClick = { modelsMenu = false }) { Text("关闭") } })
                }
            }
            OutlinedSecureTextField(state = key, label = { Text(if (state.hasKey) "密钥已配置，留空保留" else "API 密钥") }, modifier = Modifier.fillMaxWidth(), textObfuscationMode = TextObfuscationMode.Hidden)
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) { Text("流式回复", Modifier.padding(top = 12.dp)); Switch(checked = stream, onCheckedChange = { stream = it }) }
            OutlinedTextField(parameters, { parameters = it }, label = { Text("协议参数 JSON（可选）") }, minLines = 3, modifier = Modifier.fillMaxWidth())
            Text(when (protocol) {
                "anthropic" -> "参数示例：max_tokens、temperature 或 top_p、thinking；max_tokens 默认 4096。"
                "google" -> "generationConfig 参数：maxOutputTokens、temperature、topP、thinkingConfig。"
                "openai_responses" -> "参数示例：max_output_tokens、temperature、top_p、reasoning。请求使用 store=false。"
                else -> "参数示例：max_completion_tokens（部分兼容服务使用 max_tokens）、temperature、top_p、reasoning_effort、enable_thinking。"
            }, style = MaterialTheme.typography.bodySmall)
            Text("参数能力由模型与服务决定；不支持的参数会显示错误，生成请求不会自动重发。千问的地域、工作空间与密钥需匹配，可按服务文档修改基础地址。", style = MaterialTheme.typography.bodySmall)
            Button(onClick = { vm.saveProviderSettings(ProviderSettings(baseUrl = UnicodeText.requireValid(base.trim()), model = UnicodeText.requireValid(model.trim()), id = state.providerId, protocol = protocol, parametersJson = UnicodeText.requireValid(parameters), stream = stream), key.text.toString()); key.edit { replace(0, length, "") } }, enabled = base.isNotBlank() && UnicodeText.isWellFormed(base) && UnicodeText.isWellFormed(model) && UnicodeText.isWellFormed(parameters)) { Text("保存连接") }
            OutlinedButton(onClick = vm::probeProvider, enabled = state.hasKey && !state.probing) { Text(if (state.probing) "读取模型中…" else "读取已保存连接的模型列表") }
            TextButton(onClick = vm::clearKey, enabled = state.hasKey) { Text("移除此供应商密钥") }
            if (state.info.isNotBlank()) Text(state.info, color = MaterialTheme.colorScheme.primary)
            Spacer(Modifier.height(16.dp))
        }
    }
}
