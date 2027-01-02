package io.github.yeanovin.lingchuang

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.yeanovin.lingchuang.bridge.*

@Composable fun WorldScreen(appState: AppState, vm: AppViewModel) {
    val presenter = vm.world; val state by presenter.state.collectAsStateWithLifecycle()
    LaunchedEffect(appState.scopeId) { appState.scopeId?.let(presenter::openWorld) }
    var create by remember { mutableStateOf(false) }
    Column(Modifier.fillMaxSize().padding(horizontal = 16.dp)) {
        state.error?.let { Row { Text(it, Modifier.weight(1f), color = MaterialTheme.colorScheme.error); TextButton(onClick = presenter::dismissError) { Text("关闭") } } }
        if (state.entity != null) {
            WorldEntityEditor(state, presenter, appState, vm)
        } else {
            SectionDrawer("世界目录", state.view, listOf("entities" to "资料", "timeline" to "事件列表", "atlas" to "世界视图", "trash" to "回收站"), state.worldId, "world_sections",
                select = { presenter.configure(view = it) }, actions = {
                    MoreActions("world_more", listOf(SecondaryAction("重建全文索引", !state.loading, presenter::rebuild)), state.worldId to state.view)
                }) {
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                    TextButton(onClick = { create = true }) { Text("新建资料") }
                    if (state.view != "trash") Row { Text("含草案与秘密", Modifier.padding(top = 14.dp)); Switch(checked = state.authorMode, onCheckedChange = { presenter.configure(author = it) }, modifier = Modifier.testTag("world_author_mode")) }
                    else Text("作者回收站", Modifier.padding(top = 14.dp))
                }
                if (state.view == "atlas") {
                    AtlasScreen(state.worldId, state.authorMode, vm)
                    return@SectionDrawer
                }
                if (state.view == "entities") {
                    OutlinedTextField(state.query, { presenter.configure(query = it) }, label = { Text("当前世界：名称、别名与正文") }, modifier = Modifier.fillMaxWidth().testTag("world_query"), singleLine = true)
                    LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        items(listOf("full" to "全文", "name" to "名称/别名", "exact" to "名称精确匹配")) { (mode, label) -> FilterChip(selected = state.mode == mode, onClick = { presenter.configure(mode = mode) }, label = { Text(label) }) }
                    }
                }
                if (state.loading) LinearProgressIndicator(Modifier.fillMaxWidth())
                LazyColumn(Modifier.weight(1f).testTag("world_list"), verticalArrangement = Arrangement.spacedBy(8.dp), contentPadding = PaddingValues(vertical = 12.dp)) {
                    if (state.view == "timeline") {
                        item { Text("日期由作者填写；未知日期独立保留，排序值不来自资料录入时间。") }
                        items(state.events, key = { it.entityId }) { event -> ElevatedCard(Modifier.fillMaxWidth().clickable { presenter.openEntity(event.entityId) }) { Column(Modifier.padding(16.dp)) { Text(event.title, style = MaterialTheme.typography.titleMedium); Text(eventLabel(event)); Text("参与者 ${event.participants.size} · 前置事件 ${event.predecessors.size}", style = MaterialTheme.typography.labelSmall) } } }
                        if (state.events.isEmpty() && !state.loading) item { Text("还没有可见事件。可通过“新建资料”创建事件；草案需开启作者视图或标为正式。") }
                    } else {
                        items(state.entities, key = { it.id }) { entity -> EntityCard(entity, state.templates) { presenter.openEntity(entity.id) } }
                        if (state.entities.isEmpty() && !state.loading) item { Text(if (state.view == "trash") "回收站为空" else "暂无匹配的正式资料。新建资料默认为草案，可开启“含草案与秘密”查看。") }
                    }
                    if (state.hasMore) item { TextButton(onClick = { presenter.refresh(true) }, enabled = !state.loading) { Text("加载更多") } }
                    if (state.info.isNotEmpty()) item { Text(state.info) }
                }
            }
        }
    }
    if (create) CreateWorldEntityDialog(state.templates, { create = false }) { kind, title -> presenter.create(kind, title); create = false }
    if (state.confirmLeave) AlertDialog(onDismissRequest = presenter::keepEditing, title = { Text("放弃未保存的资料编辑？") }, text = { Text("已保存的正文和修订记录会保留。") }, confirmButton = { TextButton(onClick = presenter::closeEntity) { Text("放弃并返回") } }, dismissButton = { TextButton(onClick = presenter::keepEditing) { Text("继续编辑") } })
}

@Composable internal fun EntityCard(entity: WorldEntity, templates: List<TemplateItem>, click: () -> Unit) {
    ElevatedCard(Modifier.fillMaxWidth().clickable(onClick = click)) { Column(Modifier.padding(16.dp)) {
        Text(entity.title, style = MaterialTheme.typography.titleMedium)
        Text("${templates.firstOrNull { it.kind == entity.kind }?.label ?: entity.kind} · ${if (entity.canonStatus == "approved") "正式" else "草案"} · ${if (entity.factKind == "rumor") "传闻" else "事实"}${if (entity.authorSecret) " · 作者秘密" else ""}", style = MaterialTheme.typography.labelMedium)
        if (entity.aliases.isNotEmpty()) Text("别名：${entity.aliases.joinToString("、")}", maxLines = 2)
        Text(entity.summary.ifBlank { entity.body }, maxLines = 2)
    } }
}

@Composable private fun CreateWorldEntityDialog(templates: List<TemplateItem>, dismiss: () -> Unit, create: (String, String) -> Unit) {
    var title by remember { mutableStateOf("") }; var kind by remember { mutableStateOf("person") }
    AlertDialog(onDismissRequest = dismiss, title = { Text("新建世界资料") }, text = { Column {
        OutlinedTextField(title, { title = it }, label = { Text("名称") }, singleLine = true)
        LazyColumn(Modifier.heightIn(max = 280.dp)) { items(templates, key = { it.kind }) { t -> FilterChip(selected = kind == t.kind, onClick = { kind = t.kind }, label = { Text(t.label) }) } }
        Text("新资料作为草案保存，不会进入默认检索或普通对话。")
    } }, confirmButton = { TextButton(onClick = { create(kind, title) }, enabled = title.isNotBlank() && UnicodeText.isWellFormed(title)) { Text("创建") } }, dismissButton = { TextButton(onClick = dismiss) { Text("取消") } })
}

internal fun eventLabel(event: EventItem): String = when (event.precision) { "unknown" -> "时间未知" + if (event.dateLabel.isBlank()) "" else " · ${event.dateLabel}"; "approximate" -> "约略：${event.dateLabel}"; else -> event.dateLabel }
