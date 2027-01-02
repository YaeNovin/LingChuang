package io.github.yeanovin.lingchuang

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import io.github.yeanovin.lingchuang.bridge.*
import org.json.JSONArray
import org.json.JSONObject

private fun fieldValues(raw: String): Map<String, String> {
    val value = JSONObject(raw)
    return value.keys().asSequence().associateWith { value.get(it).toString() }
}
private fun definitions(template: TemplateItem?): List<JSONObject> {
    val array = JSONArray(template?.fieldsJson ?: "[]")
    return (0 until array.length()).map { array.getJSONObject(it) }
}
private fun encodeFields(template: TemplateItem?, values: Map<String, String>): String {
    val output = JSONObject()
    definitions(template).forEach { field ->
        val key = field.getString("key"); val raw = values[key] ?: ""
        if (raw.isNotBlank()) {
            UnicodeText.requireValid(raw)
            output.put(key, when (field.getString("value_type")) {
                "number" -> raw.toBigDecimalOrNull() ?: error("${field.getString("label")}需要填写数字")
                "boolean" -> raw.toBooleanStrictOrNull() ?: error("布尔字段无效")
                else -> raw
            })
        }
    }
    return output.toString()
}

@Composable fun WorldEntityEditor(state: WorldState, presenter: WorldPresenter, appState: AppState, vm: AppViewModel) {
    val entity = state.entity ?: return
    key(entity.id) {
        var draft by remember { mutableStateOf(entity) }; var baseline by remember { mutableStateOf(entity) }
        var inputs by remember { mutableStateOf(fieldValues(entity.fieldsJson)) }
        var attachments by remember { mutableStateOf(false) }; var relations by remember { mutableStateOf(false) }
        var event by remember { mutableStateOf(false) }; var revisions by remember { mutableStateOf(false) }
        var pickerField by remember { mutableStateOf<String?>(null) }; var feedback by remember { mutableStateOf("") }
        var confirmTrash by remember { mutableStateOf(false) }; var confirmReload by remember { mutableStateOf(false) }
        val template = state.templates.firstOrNull { it.kind == entity.kind }
        val dirty = draft != baseline || inputs != fieldValues(baseline.fieldsJson)
        SideEffect { presenter.setUnsaved(dirty) }
        LaunchedEffect(entity.revision) { if (!dirty) { draft = entity; baseline = entity; inputs = fieldValues(entity.fieldsJson) } }
        LazyColumn(Modifier.fillMaxSize().testTag("world_editor"), verticalArrangement = Arrangement.spacedBy(10.dp), contentPadding = PaddingValues(bottom = 24.dp)) {
            item { Text("${template?.label ?: entity.kind} · 字段版本 ${entity.templateVersion} · 修订 ${entity.revision}", style = MaterialTheme.typography.labelMedium) }
            if (entity.trashed) {
                item { Text("此资料位于回收站。还原后可继续编辑。"); Text(entity.body, maxLines = 15); TextButton(onClick = { presenter.trash(entity, false) }) { Text("还原条目") } }
            } else {
                item { OutlinedTextField(draft.title, { draft = draft.copy(title = it) }, label = { Text("名称") }, modifier = Modifier.fillMaxWidth().testTag("world_title")) }
                item { OutlinedTextField(draft.aliases.joinToString("\n"), { draft = draft.copy(aliases = it.split('\n')) }, label = { Text("别名，每行一个") }, modifier = Modifier.fillMaxWidth().testTag("world_aliases")) }
                item { OutlinedTextField(draft.tags.joinToString("\n"), { draft = draft.copy(tags = it.split('\n')) }, label = { Text("标签，每行一个") }, modifier = Modifier.fillMaxWidth()) }
                item { OutlinedTextField(draft.summary, { draft = draft.copy(summary = it) }, label = { Text("简介与说明") }, modifier = Modifier.fillMaxWidth(), minLines = 2) }
                item { Row { FilterChip(draft.canonStatus == "approved", { draft = draft.copy(canonStatus = "approved") }, label = { Text("正式") }); Spacer(Modifier.width(8.dp)); FilterChip(draft.canonStatus == "draft", { draft = draft.copy(canonStatus = "draft") }, label = { Text("草案") }) } }
                item { Row { FilterChip(draft.factKind == "fact", { draft = draft.copy(factKind = "fact") }, label = { Text("事实") }); Spacer(Modifier.width(8.dp)); FilterChip(draft.factKind == "rumor", { draft = draft.copy(factKind = "rumor") }, label = { Text("传闻") }); Spacer(Modifier.width(12.dp)); Checkbox(draft.authorSecret, { draft = draft.copy(authorSecret = it) }); Text("作者秘密", Modifier.padding(top = 14.dp)) } }
                items(definitions(template), key = { it.getString("key") }) { field ->
                    val fieldKey = field.getString("key"); val label = field.getString("label"); val type = field.getString("value_type"); val value = inputs[fieldKey] ?: ""
                    when (type) {
                        "boolean" -> Row { Text("$label：${if (value.isEmpty()) "未填写" else if (value == "true") "是" else "否"}", Modifier.padding(top = 14.dp)); TextButton(onClick = { inputs = inputs + (fieldKey to "true") }) { Text("是") }; TextButton(onClick = { inputs = inputs + (fieldKey to "false") }) { Text("否") }; TextButton(onClick = { inputs = inputs - fieldKey }) { Text("清除") } }
                        "entity" -> ReferenceButton(label.removeSuffix(" ID"), value, presenter) { pickerField = fieldKey }
                        else -> OutlinedTextField(value, { inputs = inputs + (fieldKey to it) }, label = { Text(label + if (type == "number") "（数字）" else "") }, modifier = Modifier.fillMaxWidth())
                    }
                }
                item { OutlinedTextField(draft.body, { draft = draft.copy(body = it) }, label = { Text("资料正文") }, modifier = Modifier.fillMaxWidth().testTag("world_body"), minLines = 6) }
                if (entity.revision != baseline.revision) item { Text("资料版本已更新。当前未保存编辑会保留；请重新载入后继续。", color = MaterialTheme.colorScheme.error); TextButton(onClick = { confirmReload = true }) { Text("重新载入") } }
                if (feedback.isNotEmpty()) item { Text(feedback, color = MaterialTheme.colorScheme.error) }
                item { Row {
                    Button(modifier = Modifier.testTag("world_save"), enabled = !state.saving && entity.revision == baseline.revision && draft.title.isNotBlank(), onClick = {
                        try {
                            val clean = draft.copy(title = UnicodeText.requireValid(draft.title), body = UnicodeText.requireValid(draft.body), summary = UnicodeText.requireValid(draft.summary), aliases = draft.aliases.map { UnicodeText.requireValid(it.trim()) }.filter { it.isNotBlank() }, tags = draft.tags.map { UnicodeText.requireValid(it.trim()) }.filter { it.isNotBlank() }, fieldsJson = encodeFields(template, inputs))
                            presenter.save(clean) { saved -> draft = saved; baseline = saved; inputs = fieldValues(saved.fieldsJson); feedback = "" }
                        } catch (e: Exception) { feedback = e.message ?: "填写内容无效" }
                    }) { Text(if (dirty) "保存修改" else "已保存") }
                    Spacer(Modifier.weight(1f))
                    MoreActions("world_entity_more", buildList {
                        add(SecondaryAction("附件 ${state.assets.size}", !dirty && !state.saving) { attachments = true })
                        add(SecondaryAction("关系与反向引用", !dirty && !state.saving) { relations = true })
                        if (state.event != null) add(SecondaryAction("事件时间与参与者", !dirty && !state.saving) { event = true })
                        add(SecondaryAction("修订记录", !dirty && !state.saving) { revisions = true })
                        add(SecondaryAction("移入回收站", !state.saving) { confirmTrash = true })
                    }, entity.id)
                } }
                item { Text("请先保存修改，再管理关系、附件和事件。普通对话不会自动附加此条目。", style = MaterialTheme.typography.labelSmall); Text("稳定 ID：${entity.id}", style = MaterialTheme.typography.labelSmall) }
            }
        }
        if (attachments) AttachmentDialog(appState.copy(assets = state.assets), vm) { attachments = false }
        if (relations) WorldRelationsDialog(state, presenter) { relations = false }
        if (event && state.event != null) WorldEventDialog(state.event, presenter) { event = false }
        if (revisions) RevisionDialog(state, presenter) { revisions = false }
        pickerField?.let { field -> EntityPicker("选择引用资料", presenter, { pickerField = null }) { id -> inputs = if (id.isEmpty()) inputs - field else inputs + (field to id); pickerField = null } }
        if (confirmTrash) AlertDialog(onDismissRequest = { confirmTrash = false }, title = { Text("移入回收站？") }, text = { Text("未保存的编辑不会提交。仍被关系或事件引用的资料需要先处理引用。附件和修订记录会保留。") }, confirmButton = { TextButton(onClick = { presenter.trash(entity, true); confirmTrash = false }) { Text("移入") } }, dismissButton = { TextButton(onClick = { confirmTrash = false }) { Text("取消") } })
        if (confirmReload) AlertDialog(onDismissRequest = { confirmReload = false }, title = { Text("放弃当前未保存编辑并载入最新资料？") }, confirmButton = { TextButton(onClick = { draft = entity; baseline = entity; inputs = fieldValues(entity.fieldsJson); confirmReload = false }) { Text("载入") } }, dismissButton = { TextButton(onClick = { confirmReload = false }) { Text("取消") } })
    }
}

@Composable private fun RevisionDialog(state: WorldState, presenter: WorldPresenter, dismiss: () -> Unit) {
    var selected by remember { mutableStateOf<Long?>(null) }
    AlertDialog(onDismissRequest = dismiss, title = { Text("修订记录") }, text = {
        LazyColumn(Modifier.heightIn(max = 360.dp)) {
            items(state.revisions, key = { it.revision }) { revision -> Row { Text("修订 ${revision.revision} · ${revision.title}", Modifier.weight(1f)); TextButton(onClick = { selected = revision.revision }) { Text("还原") } } }
            if (state.moreRevisions) item { TextButton(onClick = { presenter.moreRevisions() }) { Text("更早修订") } }
        }
    }, confirmButton = { TextButton(onClick = dismiss) { Text("关闭") } })
    selected?.let { revision -> AlertDialog(onDismissRequest = { selected = null }, title = { Text("还原修订 $revision？") }, text = { Text("将正文、字段和事件信息恢复为该版本，并创建新的修订；旧历史会保留。失效引用会阻止还原。") }, confirmButton = { TextButton(onClick = { presenter.restoreRevision(revision); selected = null; dismiss() }) { Text("还原") } }, dismissButton = { TextButton(onClick = { selected = null }) { Text("取消") } }) }
}
