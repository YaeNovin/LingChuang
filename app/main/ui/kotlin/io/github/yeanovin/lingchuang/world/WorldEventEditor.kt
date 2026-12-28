package io.github.yeanovin.lingchuang

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import io.github.yeanovin.lingchuang.bridge.EventItem

@Composable internal fun WorldEventDialog(original: EventItem, presenter: WorldPresenter, dismiss: () -> Unit) {
    var event by remember(original) { mutableStateOf(original) }; var chronology by remember(original) { mutableStateOf(original.chronology?.toString() ?: "") }
    var picker by remember { mutableStateOf("") }; var error by remember { mutableStateOf("") }
    AlertDialog(onDismissRequest = dismiss, title = { Text("事件时间与引用") }, text = {
        LazyColumn(Modifier.heightIn(max = 460.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            item { Text("事件时间与录入时间独立。可使用虚构历法描述；排序值由作者指定，留空表示尚无确定排序。") }
            item { Column { listOf("unknown" to "时间未知", "approximate" to "约略日期", "exact" to "明确日期").forEach { (value, label) -> FilterChip(event.precision == value, { event = event.copy(precision = value); if (value == "unknown") chronology = "" }, label = { Text(label) }) } } }
            item { OutlinedTextField(event.dateLabel, { event = event.copy(dateLabel = it) }, label = { Text("日期描述，例如“约在星历三百年”") }) }
            if (event.precision != "unknown") item { OutlinedTextField(chronology, { chronology = it }, label = { Text("相对排序值（可选整数）") }) }
            item { ReferenceButton("地点", event.placeId, presenter) { picker = "place" }; if (event.placeId.isNotEmpty()) TextButton(onClick = { dismiss(); presenter.openEntity(event.placeId) }) { Text("查看地点资料") } }
            item { ReferenceButton("来源", event.sourceId, presenter) { picker = "source" }; if (event.sourceId.isNotEmpty()) TextButton(onClick = { dismiss(); presenter.openEntity(event.sourceId) }) { Text("查看来源资料") } }
            item { Text("参与者"); TextButton(onClick = { picker = "participant" }) { Text("添加参与者") } }
            items(event.participants, key = { "participant:$it" }) { id -> Row { ReferenceButton("参与", id, presenter) { dismiss(); presenter.openEntity(id) }; TextButton(onClick = { event = event.copy(participants = event.participants - id) }) { Text("移除") } } }
            item { Text("此前发生的事件"); TextButton(onClick = { picker = "predecessor" }) { Text("添加前置事件") } }
            items(event.predecessors, key = { "predecessor:$it" }) { id -> Row { ReferenceButton("此前", id, presenter) { dismiss(); presenter.openEntity(id) }; TextButton(onClick = { event = event.copy(predecessors = event.predecessors - id) }) { Text("移除") } } }
            if (error.isNotEmpty()) item { Text(error, color = MaterialTheme.colorScheme.error) }
        }
    }, confirmButton = { TextButton(onClick = {
        val order = if (chronology.isBlank() || event.precision == "unknown") null else chronology.toLongOrNull()
        if (chronology.isNotBlank() && event.precision != "unknown" && order == null) error = "排序值需要填写有效整数"
        else if (event.precision != "unknown" && event.dateLabel.isBlank()) error = "请填写日期描述"
        else if (!UnicodeText.isWellFormed(event.dateLabel)) error = "日期包含不完整字符"
        else { presenter.saveEvent(event.copy(chronology = order)); dismiss() }
    }) { Text("保存事件") } }, dismissButton = { TextButton(onClick = dismiss) { Text("取消") } })
    if (picker.isNotEmpty()) EntityPicker("选择${when (picker) { "place" -> "地点"; "source" -> "来源"; "predecessor" -> "前置事件"; else -> "参与者" }}", presenter, { picker = "" }, kind = when (picker) { "place" -> "place"; "predecessor" -> "event"; else -> "" }, exclude = if (picker == "predecessor") event.predecessors.toSet() + event.entityId else emptySet()) { id ->
        when (picker) {
            "place" -> event = event.copy(placeId = id)
            "source" -> event = event.copy(sourceId = id)
            "participant" -> if (id.isNotEmpty()) event = event.copy(participants = (event.participants + id).distinct())
            "predecessor" -> if (id.isNotEmpty()) event = event.copy(predecessors = (event.predecessors + id).distinct())
        }; picker = ""
    }
}
