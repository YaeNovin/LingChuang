package io.github.yeanovin.lingchuang

import androidx.compose.foundation.Image
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.yeanovin.lingchuang.bridge.WritingItem

@Composable fun WritingLibraryScreen(state: AppState, vm: AppViewModel) {
    val writing by vm.writing.state.collectAsStateWithLifecycle()
    var create by remember { mutableStateOf(false) }
    var details by remember { mutableStateOf(false) }
    var bookTrash by remember { mutableStateOf(false) }
    var volume by remember { mutableStateOf<WritingItem?>(null) }
    var rename by remember { mutableStateOf<WritingItem?>(null) }
    LaunchedEffect(state.bookId) { if (vm.writing.state.value.bookId != state.bookId) vm.writing.openBook(state.bookId) else vm.writing.refresh() }
    Column(Modifier.fillMaxSize().padding(horizontal = 16.dp)) {
        BookControls(state, vm)
        Row { TextButton(onClick = { details = true }, enabled = state.bookId != null) { Text("封面与书籍资料") }; TextButton(onClick = { vm.writing.showBookTrash(state.scopeId!!); bookTrash = true }) { Text("书籍回收站") } }
        writing.error?.let { Text(it, color = MaterialTheme.colorScheme.error); TextButton(onClick = vm.writing::dismissError) { Text("关闭提示") } }
        LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            items(listOf("chapter" to "章节", "volume" to "分卷", "outline" to "大纲", "note" to "灵感便签")) { (kind, label) -> FilterChip(selected = writing.kind == kind, onClick = { vm.writing.select(kind) }, label = { Text(label) }) }
        }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            FilterChip(selected = writing.trash, onClick = { vm.writing.select(writing.kind, !writing.trash) }, label = { Text("回收站") })
            TextButton(onClick = { create = true }, enabled = state.bookId != null && !writing.trash) { Text("新建") }
        }
        OutlinedTextField(state.searchQuery, vm::search, label = { Text("搜索项目内章节正文") }, singleLine = true, modifier = Modifier.fillMaxWidth())
        Spacer(Modifier.height(8.dp))
        LazyColumn(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(8.dp), contentPadding = PaddingValues(bottom = 16.dp)) {
            if (state.searchQuery.isNotBlank()) {
                items(state.searchHits, key = { it.objectId }) { item -> ElevatedCard(Modifier.fillMaxWidth().clickable { vm.openDocument(item.objectId) }) { Column(Modifier.padding(12.dp)) { Text(item.title); Text(item.snippet, maxLines = 2) } } }
            } else {
                if (writing.items.isEmpty()) item { Text(if (writing.trash) "回收站为空。" else "添加章节、分卷、大纲或灵感便签。", Modifier.padding(16.dp)) }
                items(writing.items, key = { it.id }) { item -> ElevatedCard(Modifier.fillMaxWidth()) {
                    Column(Modifier.padding(12.dp)) {
                        Column(Modifier.fillMaxWidth().clickable(enabled = !item.trashed && item.kind != "volume") { vm.writing.open(item) }) {
                            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                FeatureIcon(if (item.kind == "note" || item.kind == "outline") R.drawable.feature_note else R.drawable.feature_book)
                                Text(item.title, style = MaterialTheme.typography.titleMedium)
                            }
                            if (item.volumeId.isNotBlank()) Text(writing.volumes.firstOrNull { it.id == item.volumeId }?.title ?: "分卷", style = MaterialTheme.typography.labelSmall)
                            if (item.preview.isNotBlank()) Text(item.preview, maxLines = 2)
                        }
                        LazyRow {
                            if (item.trashed) item { TextButton(onClick = { vm.writing.trash(item, false) }) { Text("恢复") } }
                            else {
                                item { TextButton(onClick = { vm.writing.move(item, true) }) { Text("上移") } }
                                item { TextButton(onClick = { vm.writing.move(item, false) }) { Text("下移") } }
                                if (item.kind == "chapter") item { TextButton(onClick = { volume = item }) { Text("分卷") } }
                                if (item.kind == "volume") item { TextButton(onClick = { rename = item }) { Text("重命名") } }
                                item { TextButton(onClick = { vm.writing.trash(item, true) }) { Text("移入回收站") } }
                            }
                        }
                    }
                } }
                if (writing.hasMore) item { TextButton(onClick = vm.writing::more) { Text("加载更多") } }
            }
        }
    }
    if (create) NameDialog("新建${mapOf("chapter" to "章节", "volume" to "分卷", "outline" to "大纲", "note" to "便签")[writing.kind]}", { create = false }, vm.writing::create)
    if (details) BookDetailsDialog(state, vm) { details = false }
    volume?.let { item -> AlertDialog(onDismissRequest = { volume = null }, title = { Text("选择分卷") }, text = { LazyColumn(Modifier.heightIn(max = 320.dp)) { item { TextButton(onClick = { vm.writing.assign(item, ""); volume = null }) { Text("不分卷") } }; items(writing.volumes, key = { it.id }) { v -> TextButton(onClick = { vm.writing.assign(item, v.id); volume = null }) { Text(v.title) } }; if (writing.hasMoreVolumes) item { TextButton(onClick = vm.writing::moreVolumes) { Text("更多分卷") } } } }, confirmButton = { TextButton(onClick = { volume = null }) { Text("关闭") } }) }
    rename?.let { item -> var title by remember(item.id) { mutableStateOf(item.title) }; AlertDialog(onDismissRequest = { rename = null }, title = { Text("重命名分卷") }, text = { OutlinedTextField(title, { title = it }, label = { Text("名称") }) }, confirmButton = { TextButton(onClick = { vm.writing.rename(item, title); rename = null }, enabled = title.isNotBlank() && UnicodeText.isWellFormed(title)) { Text("保存") } }, dismissButton = { TextButton(onClick = { rename = null }) { Text("取消") } }) }
    if (bookTrash) AlertDialog(onDismissRequest = { bookTrash = false }, title = { Text("书籍回收站") }, text = { LazyColumn(Modifier.heightIn(max = 400.dp)) { if (writing.trashedBooks.isEmpty()) item { Text("没有已删除书籍。") }; items(writing.trashedBooks, key = { it.id }) { book -> TextButton(onClick = { vm.writing.restoreBook(state.scopeId!!, book.id) }) { Text("恢复 ${book.title}") } }; if (writing.hasMoreBookTrash) item { TextButton(onClick = { vm.writing.moreBookTrash(state.scopeId!!) }) { Text("加载更多已删除书籍") } } } }, confirmButton = { TextButton(onClick = { bookTrash = false }) { Text("关闭") } })
}
