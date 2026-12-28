package io.github.yeanovin.lingchuang

import android.content.Intent
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.text.input.TextObfuscationMode
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

@Composable fun SettingsScreen(state: AppState, vm: AppViewModel) {
    var base by remember(state.baseUrl) { mutableStateOf(state.baseUrl) }
    var model by remember(state.model) { mutableStateOf(state.model) }
    val key = rememberTextFieldState()
    var restoreConfirmation by remember { mutableStateOf(false) }
    var legal by remember { mutableStateOf<String?>(null) }
    val context = LocalContext.current
    val coroutine = rememberCoroutineScope()
    val openLegal: (String) -> Unit = { name -> coroutine.launch { legal = withContext(Dispatchers.IO) { context.assets.open(name).bufferedReader().use { it.readText() } } } }
    val export = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/octet-stream")) { it?.let(vm::exportBackup) }
    val restore = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { it?.let(vm::restoreBackup) }
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Text("模型连接", style = MaterialTheme.typography.titleLarge)
        Text("Chat Completions 兼容协议 · 密钥仅保存在此设备")
        OutlinedTextField(base, { base = it }, label = { Text("基础地址（含 /v1 等服务路径）") }, modifier = Modifier.fillMaxWidth(), singleLine = true)
        OutlinedTextField(model, { model = it }, label = { Text("模型 ID") }, modifier = Modifier.fillMaxWidth(), singleLine = true)
        OutlinedSecureTextField(state = key, label = { Text(if (state.hasKey) "密钥已配置，留空保留" else "API 密钥") }, modifier = Modifier.fillMaxWidth(), textObfuscationMode = TextObfuscationMode.Hidden)
        Row { Button(onClick = { vm.saveProvider(base, model, key.text.toString()); key.edit { replace(0, length, "") } }, enabled = base.isNotBlank() && model.isNotBlank()) { Text("保存连接") }; TextButton(onClick = vm::clearKey, enabled = state.hasKey) { Text("移除密钥") } }
        OutlinedButton(onClick = vm::probeProvider, enabled = state.hasKey && !state.probing) { Text(if (state.probing) "检查中…" else "测试已保存连接") }
        HorizontalDivider()
        Text("外观", style = MaterialTheme.typography.titleLarge)
        Row { listOf("system" to "跟随系统", "light" to "浅色", "dark" to "深色").forEach { (value, title) -> FilterChip(selected = state.theme == value, onClick = { vm.theme(value) }, label = { Text(title) }, modifier = Modifier.padding(end = 6.dp)) } }
        HorizontalDivider()
        Text("备份与恢复", style = MaterialTheme.typography.titleLarge)
        Text("备份包含作品、世界条目、附件、会话、生成记录及普通连接配置，不包含 API 密钥。")
        Row { OutlinedButton(onClick = { export.launch("lingchuang-backup.db") }) { Text("导出备份") }; TextButton(onClick = { restoreConfirmation = true }) { Text("恢复备份") } }
        if (state.info.isNotBlank()) Text(state.info, color = MaterialTheme.colorScheme.primary)
        HorizontalDivider()
        Text("灵创 ${BuildConfig.VERSION_NAME}", style = MaterialTheme.typography.titleLarge)
        Text("Copyright © 2026 YaeNovin and contributors.\nAGPL-3.0-only · 本软件不提供保证。")
        TextButton(onClick = { openLegal("LICENSE") }) { Text("查看 AGPLv3 完整条款") }
        TextButton(onClick = { openLegal("THIRD_PARTY_NOTICES.md") }) { Text("第三方组件说明") }
        TextButton(onClick = { openLegal("DEPENDENCY_LICENSES.txt") }) { Text("依赖版本与许可原文") }
        TextButton(onClick = { context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse("https://github.com/YaeNovin/LingChuang"))) }) { Text("GitHub 源码") }
        Spacer(Modifier.height(16.dp))
    }
    if (restoreConfirmation) AlertDialog(onDismissRequest = { restoreConfirmation = false }, title = { Text("恢复会替换当前文本资料") }, text = { Text("建议先导出当前备份，并停止生成中的回复。密钥不会被替换。") }, confirmButton = { TextButton(onClick = { restoreConfirmation = false; restore.launch(arrayOf("*/*")) }) { Text("选择备份") } }, dismissButton = { TextButton(onClick = { restoreConfirmation = false }) { Text("取消") } })
    legal?.let { text ->
        val sections = remember(text) { text.lineSequence().chunked(30).map { it.joinToString("\n") }.toList() }
        AlertDialog(onDismissRequest = { legal = null }, title = { Text("许可与声明") }, text = { LazyColumn(Modifier.heightIn(max = 480.dp)) { items(sections) { Text(it) } } }, confirmButton = { TextButton(onClick = { legal = null }) { Text("关闭") } })
    }
}
