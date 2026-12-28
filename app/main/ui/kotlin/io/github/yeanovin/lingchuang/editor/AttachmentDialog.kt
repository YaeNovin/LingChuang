package io.github.yeanovin.lingchuang

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp

@Composable fun AttachmentDialog(state: AppState, vm: AppViewModel, close: () -> Unit) {
    var exportId by remember { mutableStateOf<String?>(null) }
    val importer = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { it?.let(vm::importAsset) }
    val exporter = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/octet-stream")) { uri -> exportId?.let { id -> uri?.let { vm.exportAsset(id, it) } }; exportId = null }
    AlertDialog(onDismissRequest = close, title = { Text("章节/条目附件") }, text = {
        Column {
            Text("图片、PDF 或 UTF-8 文本；每份最多 8 MiB，全部附件最多 128 MiB。附件会随备份导出。")
            LazyColumn(Modifier.heightIn(max = 340.dp)) {
                items(state.assets, key = { it.id }) { asset ->
                    Column(Modifier.fillMaxWidth().padding(vertical = 8.dp)) {
                        Text(asset.name); Text("${asset.byteCount} 字节", style = MaterialTheme.typography.labelSmall)
                        Row { TextButton(onClick = { exportId = asset.id; exporter.launch(asset.name) }) { Text("导出") }; TextButton(onClick = { vm.removeAsset(asset.id) }) { Text("移除") } }
                    }
                }
            }
        }
    }, confirmButton = { TextButton(onClick = { importer.launch(arrayOf("image/png", "image/jpeg", "image/webp", "application/pdf", "text/plain")) }) { Text("导入附件") } }, dismissButton = { TextButton(onClick = close) { Text("关闭") } })
}
