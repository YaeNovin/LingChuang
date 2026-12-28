package io.github.yeanovin.lingchuang

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import io.github.yeanovin.lingchuang.bridge.WorldEntity
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

@Composable internal fun ReferenceButton(label: String, id: String, presenter: WorldPresenter, select: () -> Unit) {
    var name by remember(id) { mutableStateOf(if (id.isEmpty()) "未选择" else "正在读取…") }
    LaunchedEffect(id) { name = try { presenter.referenceName(id) } catch (e: CancellationException) { throw e } catch (_: Exception) { "引用不可用" } }
    TextButton(onClick = select) { Text("$label：$name") }
}

@Composable internal fun EntityPicker(title: String, presenter: WorldPresenter, dismiss: () -> Unit, kind: String = "", exclude: Set<String> = emptySet(), selected: (String) -> Unit) {
    var query by remember { mutableStateOf("") }; var rows by remember { mutableStateOf(emptyList<WorldEntity>()) }
    var loading by remember { mutableStateOf(false) }; var hasMore by remember { mutableStateOf(false) }; var error by remember { mutableStateOf("") }
    val coroutine = rememberCoroutineScope()
    LaunchedEffect(query) {
        loading = true
        try { delay(180); val page = presenter.choices(query); rows = page; hasMore = page.size == 50; error = "" }
        catch (e: CancellationException) { throw e } catch (e: Exception) { error = e.message ?: "查询失败" }
        finally { loading = false }
    }
    AlertDialog(onDismissRequest = dismiss, title = { Text(title) }, text = { Column {
        OutlinedTextField(query, { query = it }, label = { Text("在当前世界搜索名称或别名") }, singleLine = true)
        if (loading) LinearProgressIndicator(Modifier.fillMaxWidth())
        if (error.isNotEmpty()) Text(error, color = MaterialTheme.colorScheme.error)
        LazyColumn(Modifier.heightIn(max = 320.dp)) {
            items(rows.filter { (kind.isEmpty() || it.kind == kind) && it.id !in exclude }, key = { it.id }) { entity ->
                Column(Modifier.fillMaxWidth().clickable { selected(entity.id) }.padding(vertical = 10.dp)) {
                    Text(entity.title); Text("${entity.kind} · ${entity.id.take(8)}", style = MaterialTheme.typography.labelSmall)
                    if (entity.summary.isNotBlank()) Text(entity.summary, maxLines = 2)
                }
            }
            if (hasMore) item { TextButton(enabled = !loading, onClick = {
                val expected = query; val after = rows.lastOrNull()?.id ?: ""; loading = true
                coroutine.launch {
                    try { val page = presenter.choices(expected, after); if (query == expected) { rows = (rows + page).distinctBy { it.id }; hasMore = page.size == 50 } }
                    catch (e: CancellationException) { throw e } catch (e: Exception) { error = e.message ?: "查询失败" }
                    finally { loading = false }
                }
            }) { Text("加载更多候选") } }
        }
    } }, confirmButton = { TextButton(onClick = { selected("") }) { Text("清除选择") } }, dismissButton = { TextButton(onClick = dismiss) { Text("取消") } })
}
