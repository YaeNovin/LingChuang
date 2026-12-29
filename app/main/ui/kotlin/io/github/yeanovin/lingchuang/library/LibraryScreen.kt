package io.github.yeanovin.lingchuang

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp

@Composable fun LibraryScreen(state: AppState, vm: AppViewModel) {
    if (state.tab == 0 && state.scopeId != null) { WritingLibraryScreen(state, vm); return }
    var dialog by remember { mutableStateOf(false) }
    var rename by remember { mutableStateOf<io.github.yeanovin.lingchuang.bridge.NamedItem?>(null) }
    var remove by remember { mutableStateOf<io.github.yeanovin.lingchuang.bridge.NamedItem?>(null) }
    var kind by remember { mutableStateOf("人物") }
    val isBook = state.tab == 0
    Column(Modifier.fillMaxSize().padding(horizontal = 16.dp)) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Text(if (state.scopeId == null) if (isBook) "作品与章节" else "独立的世界资料" else if (isBook) "章节" else "设定条目", style = MaterialTheme.typography.titleMedium, modifier = Modifier.padding(vertical = 12.dp))
            TextButton(onClick = { dialog = true }) { Text(if (state.scopeId == null) if (isBook) "新建作品" else "新建世界" else if (isBook) "新建章节" else "新建条目") }
        }
        if (isBook && state.scopeId == null) FilterChip(selected = state.projectTrash, onClick = { vm.projectTrash(!state.projectTrash) }, label = { Text("作品回收站") })
        if (isBook && state.scopeId != null) BookControls(state, vm)
        if (state.scopeId != null) {
            OutlinedTextField(state.searchQuery, vm::search, label = { Text("搜索当前项目全部书籍的名称与正文") }, modifier = Modifier.fillMaxWidth(), singleLine = true)
            Spacer(Modifier.height(12.dp))
        }
        LazyColumn(Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(10.dp), contentPadding = PaddingValues(bottom = 20.dp)) {
            if (state.scopeId == null) {
                val list = if (isBook) state.projects else state.worlds
                if (list.isEmpty()) item { Text(if (isBook) "从一部作品开始，内容保存在此设备。" else "先建立世界，再整理人物、地点与设定。", Modifier.padding(vertical = 24.dp)) }
                items(list, key = { it.id }) { item -> ElevatedCard(Modifier.fillMaxWidth()) {
                    Column {
                        Row(Modifier.fillMaxWidth().clickable(enabled = !isBook || !state.projectTrash) { vm.openScope(item) }.padding(16.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) { FeatureIcon(if (isBook) R.drawable.feature_book else R.drawable.feature_world); Text(item.title, style = MaterialTheme.typography.titleMedium) }
                        if (isBook) Row(Modifier.padding(horizontal = 12.dp)) {
                            if (state.projectTrash) TextButton(onClick = { vm.trashProject(item.id, false) }) { Text("恢复作品") }
                            else { TextButton(onClick = { rename = item }) { Text("重命名") }; TextButton(onClick = { remove = item }) { Text("移入回收站") } }
                        }
                    }
                } }
                if (if (isBook) state.hasMoreProjects else state.hasMoreWorlds) item { TextButton(onClick = { vm.moreScopes(if (isBook) "project" else "world") }) { Text("加载更多") } }
            } else if (state.searchQuery.isNotEmpty()) {
                if (state.searchHits.isEmpty()) item { Text("没有匹配的已保存内容", Modifier.padding(16.dp)) }
                items(state.searchHits, key = { it.objectId }) { hit -> ElevatedCard(Modifier.fillMaxWidth().clickable { vm.openDocument(hit.objectId) }) { Column(Modifier.padding(16.dp)) { Text(hit.title, style = MaterialTheme.typography.titleMedium); Text(hit.snippet, maxLines = 4) } } }
                item { Text("最多显示 100 条结果", style = MaterialTheme.typography.labelSmall) }
            } else {
                if (state.documents.isEmpty()) item { Text("还没有条目，点击右上角创建。", Modifier.padding(20.dp)) }
                items(state.documents, key = { it.id }) { doc -> ElevatedCard(Modifier.fillMaxWidth().clickable { vm.openDocument(doc.id) }) { Column(Modifier.padding(16.dp)) { Text(doc.title, style = MaterialTheme.typography.titleMedium); Text(if (isBook) "章节" else doc.kind, style = MaterialTheme.typography.labelSmall); if (doc.body.isNotBlank()) Text(doc.body, maxLines = 2) } } }
                if (state.hasMoreDocuments) item { TextButton(onClick = vm::loadMoreDocuments) { Text("加载更多条目") } }
            }
        }
    }
    rename?.let { project -> var title by remember(project.id) { mutableStateOf(project.title) }; AlertDialog(onDismissRequest = { rename = null }, title = { Text("重命名作品") }, text = { OutlinedTextField(title, { title = it }, label = { Text("名称") }) }, confirmButton = { TextButton(onClick = { vm.renameProject(project.id, title); rename = null }, enabled = title.isNotBlank() && UnicodeText.isWellFormed(title)) { Text("保存") } }, dismissButton = { TextButton(onClick = { rename = null }) { Text("取消") } }) }
    remove?.let { project -> AlertDialog(onDismissRequest = { remove = null }, title = { Text("将作品移入回收站？") }, text = { Text("${project.title} 的书籍、章节和附件会保留，可从作品回收站恢复。") }, confirmButton = { TextButton(onClick = { vm.trashProject(project.id, true); remove = null }) { Text("移入回收站") } }, dismissButton = { TextButton(onClick = { remove = null }) { Text("取消") } }) }
    if (dialog && (state.scopeId == null || isBook)) NameDialog(if (state.scopeId == null) if (isBook) "新建作品" else "新建世界" else if (state.bookId == null) "新建书籍" else "新建章节", { dialog = false }) { title -> if (state.scopeId == null) vm.createScope(title) else if (state.bookId == null) vm.createBook(title) else vm.createDocument(title, "chapter") }
    if (dialog && state.scopeId != null && !isBook) {
        var title by remember { mutableStateOf("") }
        AlertDialog(onDismissRequest = { dialog = false }, title = { Text("新建世界条目") }, text = { Column { OutlinedTextField(title, { title = it }, label = { Text("名称") }); Row { listOf("人物", "地点", "组织", "设定").forEach { option -> FilterChip(selected = kind == option, onClick = { kind = option }, label = { Text(option) }, modifier = Modifier.padding(end = 4.dp)) } } } }, confirmButton = { TextButton(onClick = { vm.createDocument(title, kind); dialog = false }, enabled = title.isNotBlank() && UnicodeText.isWellFormed(title)) { Text("创建") } }, dismissButton = { TextButton(onClick = { dialog = false }) { Text("取消") } })
    }
}
