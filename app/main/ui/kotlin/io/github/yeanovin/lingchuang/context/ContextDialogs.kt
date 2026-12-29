package io.github.yeanovin.lingchuang

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.yeanovin.lingchuang.bridge.*

@Composable fun ContextPreview(info: ContextInfo, close: () -> Unit) {
    AlertDialog(onDismissRequest = close, title = { Text("将发送的资料快照") }, text = {
        LazyColumn(Modifier.heightIn(max = 480.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            item { Text("资料 ${info.usedBytes} / ${info.budgetBytes} 字节 · ${info.sources.size} 个来源。快照不会随源资料更新。") }
            items(info.warnings) { Text(it, color = MaterialTheme.colorScheme.tertiary) }
            items(info.sources, key = { it.id }) { source -> Column { Text("${source.title} · r${source.revision}", style = MaterialTheme.typography.titleSmall); Text("ID：${source.id} · ${if (source.draft) "草案" else "正式"} · ${if (source.factKind == "rumor") "传闻" else "事实"}${if (source.secret) " · 作者秘密" else ""}", style = MaterialTheme.typography.labelSmall); Text(source.text) } }
        }
    }, confirmButton = { TextButton(onClick = close) { Text("关闭") } })
}
@Composable fun ContextPicker(presenter: ContextPresenter, worlds: List<NamedItem>, initialWorld: String = "", onAccept: (ContextInfo) -> Unit, close: () -> Unit) {
    val state by presenter.state.collectAsStateWithLifecycle()
    var choosing by remember { mutableStateOf(false) }
    LaunchedEffect(Unit) { presenter.open(initialWorld) }
    AlertDialog(onDismissRequest = close, title = { Text("选择引用资料") }, text = {
        Column {
            Box { OutlinedButton(onClick = { choosing = true }) { Text(worlds.firstOrNull { it.id == state.worldId }?.title ?: "选择一个世界") }; DropdownMenu(choosing, { choosing = false }) { worlds.forEach { world -> DropdownMenuItem(text = { Text(world.title) }, onClick = { choosing = false; presenter.selectWorld(world.id) }) } } }
            Row { Checkbox(checked = state.drafts, onCheckedChange = { presenter.visibility(it, state.secrets) }); Text("允许选择草案", Modifier.padding(top = 12.dp)) }
            Row { Checkbox(checked = state.secrets, onCheckedChange = { presenter.visibility(state.drafts, it) }); Text("允许发送作者秘密", Modifier.padding(top = 12.dp)) }
            OutlinedTextField(state.budget, presenter::budget, label = { Text("资料预算（UTF-8 字节）") }, singleLine = true)
            Text("最多选择 16 条。此预算控制资料长度，实际 tokens 由服务返回。", style = MaterialTheme.typography.bodySmall)
            state.error?.let { Text(it, color = MaterialTheme.colorScheme.error) }
            LazyColumn(Modifier.heightIn(max = 280.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                if (worlds.isEmpty()) item { Text("尚未建立世界；普通对话与写作可以不附加资料。") }
                if (state.preview == null) {
                    items(state.candidates.filter { (state.drafts || it.canonStatus != "draft") && (state.secrets || !it.authorSecret) }, key = { it.id }) { source ->
                        Row(Modifier.fillMaxWidth().clickable { presenter.select(source.id) }) { Checkbox(checked = source.id in state.selected, onCheckedChange = { presenter.select(source.id) }); Column(Modifier.padding(top = 8.dp)) { Text(source.title); Text("${source.kind} · r${source.revision}${if (source.authorSecret) " · 作者秘密" else ""}${if (source.canonStatus == "draft") " · 草案" else ""}", style = MaterialTheme.typography.labelSmall) } }
                    }
                    if (state.hasMore) item { TextButton(onClick = presenter::more, enabled = !state.loading) { Text("加载更多资料") } }
                } else {
                    val preview = state.preview!!
                    item { Text("实际包含 ${preview.sources.size} 条 · ${preview.usedBytes} / ${preview.budgetBytes} 字节") }
                    items(preview.warnings) { Text(it, color = MaterialTheme.colorScheme.tertiary) }
                    items(preview.sources, key = { it.id }) { s -> Column { Text("${s.title} · r${s.revision}", style = MaterialTheme.typography.titleSmall); Text(s.text) } }
                }
            }
            if (state.loading) LinearProgressIndicator(Modifier.fillMaxWidth())
        }
    }, confirmButton = { if (state.preview != null) TextButton(onClick = { onAccept(state.preview!!); close() }, enabled = state.preview!!.sources.isNotEmpty()) { Text("使用此快照") } else TextButton(onClick = presenter::build, enabled = !state.loading && state.selected.isNotEmpty()) { Text("预览发送内容") } }, dismissButton = { TextButton(onClick = close) { Text("取消") } })
}
