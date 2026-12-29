package io.github.yeanovin.lingchuang

import android.graphics.BitmapFactory
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import kotlinx.coroutines.*
import java.util.UUID

@Composable fun BookDetailsDialog(state: AppState, vm: AppViewModel, close: () -> Unit) {
    val writing by vm.writing.state.collectAsStateWithLifecycle()
    val d = writing.details ?: return
    val app = LocalContext.current.applicationContext as FoundationApplication
    val coroutine = rememberCoroutineScope()
    var title by remember(d.id, d.revision) { mutableStateOf(d.title) }
    var synopsis by remember(d.id, d.revision) { mutableStateOf(d.synopsis) }
    var description by remember(d.id, d.revision) { mutableStateOf(d.description) }
    var image by remember(d.id) { mutableStateOf<androidx.compose.ui.graphics.ImageBitmap?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    var loading by remember { mutableStateOf(false) }
    LaunchedEffect(d.id, d.hasCover, writing.coverVersion) {
        image = if (!d.hasCover) null else withContext(Dispatchers.IO) {
            val file = app.cacheDir.resolve("cover-view-${UUID.randomUUID()}.jpg")
            try { app.core.exportBookCover(d.id, file.absolutePath); BitmapFactory.decodeFile(file.absolutePath)?.asImageBitmap() } finally { file.delete() }
        }
    }
    val picker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri -> if (uri != null) coroutine.launch {
        loading = true
        val source = app.cacheDir.resolve("cover-source-${UUID.randomUUID()}.tmp"); val target = app.cacheDir.resolve("cover-thumb-${UUID.randomUUID()}.jpg")
        try { withContext(Dispatchers.IO) { BookCovers.thumbnail(app, uri, source, target); app.core.setBookCover(d.id, target.absolutePath) }; vm.writing.coverChanged() }
        catch (e: Exception) { error = e.message ?: "封面导入失败" }
        finally { source.delete(); target.delete(); loading = false }
    } }
    AlertDialog(onDismissRequest = close, title = { Text("封面与书籍资料") }, text = {
        Column(Modifier.heightIn(max = 480.dp).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            image?.let { Image(it, contentDescription = "书籍封面", modifier = Modifier.height(144.dp).width(96.dp)) }
            Text("封面按 2:3 居中裁切并保存缩略图。", style = MaterialTheme.typography.bodySmall)
            Row { TextButton(onClick = { picker.launch(arrayOf("image/png", "image/jpeg", "image/webp")) }, enabled = !loading) { Text(if (loading) "处理中…" else "选择封面") }; if (d.hasCover) TextButton(onClick = vm.writing::removeCover) { Text("移除") } }
            OutlinedTextField(title, { title = it }, label = { Text("书名") }, singleLine = true)
            OutlinedTextField(synopsis, { synopsis = it }, label = { Text("简介") }, minLines = 3)
            OutlinedTextField(description, { description = it }, label = { Text("说明") }, minLines = 3)
            (error ?: writing.error)?.let { Text(it, color = MaterialTheme.colorScheme.error) }
        }
    }, confirmButton = { TextButton(onClick = { vm.writing.saveDetails(title, synopsis, description, close) }, enabled = title.isNotBlank() && UnicodeText.isWellFormed(title) && UnicodeText.isWellFormed(synopsis) && UnicodeText.isWellFormed(description)) { Text("保存") } }, dismissButton = { TextButton(onClick = close) { Text("关闭") } })
}
