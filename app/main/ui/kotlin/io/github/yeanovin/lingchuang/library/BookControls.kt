package io.github.yeanovin.lingchuang

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp

@Composable fun BookControls(state: AppState, vm: AppViewModel) {
    var create by remember { mutableStateOf(false) }; var bind by remember { mutableStateOf(false) }; var delete by remember { mutableStateOf(false) }
    val book = state.books.firstOrNull { it.id == state.bookId }
    LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        items(state.books, key = { it.id }) { item -> FilterChip(selected = item.id == state.bookId, onClick = { vm.selectBook(item.id) }, label = { Text(item.title) }) }
        if (state.hasMoreBooks) item { TextButton(onClick = vm::moreBooks) { Text("更多书籍") } }
        item { TextButton(onClick = { create = true }) { Text("新建书籍") } }
    }
    if (book != null) {
        Text(if (book.worldId.isEmpty()) "此书未绑定世界，可独立写作" else "共享世界：${state.worlds.firstOrNull { it.id == book.worldId }?.title ?: "已绑定"} · 主线", style = MaterialTheme.typography.labelMedium)
        LazyRow {
            item { TextButton(onClick = { bind = true }) { Text("绑定世界") } }
            item { TextButton(onClick = { vm.moveBook(true) }) { Text("书籍前移") } }
            item { TextButton(onClick = { vm.moveBook(false) }) { Text("书籍后移") } }
            item { TextButton(onClick = { delete = true }) { Text("删除此书") } }
        }
    }
    if (create) NameDialog("新建书籍", { create = false }, vm::createBook)
    if (bind) AlertDialog(onDismissRequest = { bind = false }, title = { Text("绑定已有世界") }, text = {
        LazyColumn(Modifier.heightIn(max = 320.dp)) {
            item { Text("多个书籍可以引用同一世界；删除书籍会保留共享世界。") }
            item { TextButton(onClick = { vm.bindBook(""); bind = false }) { Text("解除绑定") } }
            items(state.worlds, key = { it.id }) { world -> TextButton(onClick = { vm.bindBook(world.id); bind = false }) { Text(world.title) } }
            if (state.worlds.isEmpty()) item { Text("请先在“世界”页创建一个世界。") }
        }
    }, confirmButton = { TextButton(onClick = { bind = false }) { Text("关闭") } })
    if (delete) AlertDialog(onDismissRequest = { delete = false }, title = { Text("删除此书？") }, text = { Text("书籍将移入回收站，章节、大纲、便签和附件会保留，可在书籍回收站恢复。共享世界及其资料不受影响。") }, confirmButton = { TextButton(onClick = { vm.deleteBook(); delete = false }) { Text("删除") } }, dismissButton = { TextButton(onClick = { delete = false }) { Text("取消") } })
}
