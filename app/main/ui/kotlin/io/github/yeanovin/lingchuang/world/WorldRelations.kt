package io.github.yeanovin.lingchuang

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp

@Composable internal fun WorldRelationsDialog(state: WorldState, presenter: WorldPresenter, dismiss: () -> Unit) {
    var add by remember { mutableStateOf(false) }; var type by remember { mutableStateOf(false) }; var remove by remember { mutableStateOf<String?>(null) }
    val selected = state.entity?.id ?: return
    AlertDialog(onDismissRequest = dismiss, title = { Text("关系与反向引用") }, text = { Column {
        LazyRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            item { FilterChip(state.relationFilter.isEmpty(), { presenter.relations("") }, label = { Text("全部类型") }) }
            items(state.types, key = { it.id }) { t -> FilterChip(state.relationFilter == t.id, { presenter.relations(t.id) }, label = { Text(t.label) }) }
        }
        LazyColumn(Modifier.heightIn(max = 360.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            items(state.relations, key = { "relation:${it.id}" }) { relation ->
                Column {
                    Text(if (selected == relation.toId) "${relation.inverseLabel}：${relation.fromTitle}" else "${relation.fromTitle} ${relation.label} ${relation.toTitle}")
                    if (relation.note.isNotBlank()) Text(relation.note)
                    Row {
                        TextButton(onClick = { dismiss(); presenter.openEntity(if (selected == relation.fromId) relation.toId else relation.fromId) }) { Text("查看另一端") }
                        if (relation.sourceId.isNotEmpty()) TextButton(onClick = { dismiss(); presenter.openEntity(relation.sourceId) }) { Text("来源") }
                        TextButton(onClick = { remove = relation.id }) { Text("移除") }
                    }
                }
            }
            if (state.moreRelations) item { TextButton(onClick = { presenter.relations(more = true) }) { Text("更多关系") } }
            item { HorizontalDivider(); Text("字段、参与者、地点、来源及事件先后关系的反向引用", style = MaterialTheme.typography.labelMedium) }
            items(state.backlinks, key = { "backlink:${it.id}" }) { e -> TextButton(onClick = { dismiss(); presenter.openEntity(e.id) }) { Text(e.title) } }
            if (state.moreBacklinks) item { TextButton(onClick = { presenter.moreBacklinks() }) { Text("更多反向引用") } }
        }
    } }, confirmButton = { Row { TextButton(onClick = { type = true }) { Text("新建类型") }; TextButton(onClick = { add = true }, enabled = state.types.isNotEmpty()) { Text("添加关系") } } }, dismissButton = { TextButton(onClick = dismiss) { Text("关闭") } })
    if (add) AddRelationDialog(state, presenter) { add = false }
    if (type) RelationTypeDialog(presenter) { type = false }
    remove?.let { id -> AlertDialog(onDismissRequest = { remove = null }, title = { Text("移除此关系？") }, text = { Text("两端资料和来源记录会保留。") }, confirmButton = { TextButton(onClick = { presenter.removeRelation(id); remove = null }) { Text("移除") } }, dismissButton = { TextButton(onClick = { remove = null }) { Text("取消") } }) }
}

@Composable private fun AddRelationDialog(state: WorldState, presenter: WorldPresenter, dismiss: () -> Unit) {
    var target by remember { mutableStateOf("") }; var source by remember { mutableStateOf("") }; var note by remember { mutableStateOf("") }
    var type by remember { mutableStateOf(state.types.firstOrNull()?.id ?: "") }; var picker by remember { mutableStateOf("") }
    AlertDialog(onDismissRequest = dismiss, title = { Text("添加关系") }, text = { Column {
        ReferenceButton("另一端", target, presenter) { picker = "target" }
        ReferenceButton("来源（可选）", source, presenter) { picker = "source" }
        LazyColumn(Modifier.heightIn(max = 180.dp)) { items(state.types, key = { it.id }) { t -> FilterChip(type == t.id, { type = t.id }, label = { Text("${t.label} / ${t.inverseLabel}${if (t.directed) " · 有向" else " · 双向"}") }) } }
        OutlinedTextField(note, { note = it }, label = { Text("关系说明") })
    } }, confirmButton = { TextButton(onClick = { presenter.addRelation(target, type, source, note); dismiss() }, enabled = target.isNotEmpty() && type.isNotEmpty() && UnicodeText.isWellFormed(note)) { Text("保存") } }, dismissButton = { TextButton(onClick = dismiss) { Text("取消") } })
    if (picker.isNotEmpty()) EntityPicker(if (picker == "target") "选择关系另一端" else "选择来源资料", presenter, { picker = "" }) { id -> if (picker == "target") target = id else source = id; picker = "" }
}

@Composable private fun RelationTypeDialog(presenter: WorldPresenter, dismiss: () -> Unit) {
    var label by remember { mutableStateOf("") }; var inverse by remember { mutableStateOf("") }; var directed by remember { mutableStateOf(true) }
    AlertDialog(onDismissRequest = dismiss, title = { Text("新建关系类型") }, text = { Column {
        OutlinedTextField(label, { label = it }, label = { Text("正向标签，如“效忠”") })
        OutlinedTextField(inverse, { inverse = it }, label = { Text("反向标签，如“臣属”") })
        Row { Checkbox(directed, { directed = it }); Text("有向关系", Modifier.padding(top = 14.dp)) }
    } }, confirmButton = { TextButton(onClick = { presenter.addType(label, inverse, directed); dismiss() }, enabled = label.isNotBlank() && inverse.isNotBlank() && UnicodeText.isWellFormed(label + inverse)) { Text("创建") } }, dismissButton = { TextButton(onClick = dismiss) { Text("取消") } })
}
