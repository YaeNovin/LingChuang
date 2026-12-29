package io.github.yeanovin.lingchuang

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle

@Composable fun EditorDetailsDialog(state: AppState, vm: AppViewModel, body: () -> String, selection: () -> Pair<Int, Int>, history: Boolean, close: () -> Unit) {
    val doc = state.document ?: return
    val extras by vm.editor.state.collectAsStateWithLifecycle()
    val world = state.books.firstOrNull { it.id == state.bookId }?.worldId ?: ""
    LaunchedEffect(doc.id) { vm.editor.load(doc.id, world) }
    AlertDialog(onDismissRequest = close, title = { Text(if (history) "正文修订" else "正文实体引用") }, text = {
        LazyColumn(Modifier.heightIn(max = 440.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            extras.error?.let { item { Text(it, color = MaterialTheme.colorScheme.error) } }
            if (history) {
                item { Text("恢复会创建新修订，不覆盖历史记录。") }
                items(extras.revisions, key = { it.revision }) { revision -> TextButton(onClick = { vm.editor.restoreRevision(revision.revision, body()); close() }) { Text("恢复 r${revision.revision} · ${revision.title}") } }
            } else {
                item { Text("引用使用稳定 ID；实体改名后仍指向同一条资料。先选中正文中的完整文字，再选择实体。") }
                items(extras.references, key = { it.id }) { reference -> Column { Text("${reference.title} · UTF-16 [${reference.startUtf16}, ${reference.endUtf16})"); Text("ID：${reference.entityId}", style = MaterialTheme.typography.labelSmall); TextButton(onClick = { vm.editor.removeReference(reference.id) }) { Text("移除引用") } } }
                if (world.isBlank()) item { Text("此书尚未绑定世界，可在书籍页绑定后建立引用。") }
                items(extras.candidates, key = { it.id }) { entity -> TextButton(onClick = { val range = selection(); vm.editor.reference(entity.id, range.first, range.second, body()) }, enabled = selection().first < selection().second) { Text("引用 ${entity.title} · ${entity.id.takeLast(8)}") } }
                if (extras.hasMore) item { TextButton(onClick = vm.editor::more) { Text("加载更多实体") } }
            }
        }
    }, confirmButton = { TextButton(onClick = close) { Text("关闭") } })
}
