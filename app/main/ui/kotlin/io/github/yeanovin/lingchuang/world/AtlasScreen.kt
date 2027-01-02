package io.github.yeanovin.lingchuang

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import org.json.JSONArray
import org.json.JSONObject
import kotlin.math.hypot
import kotlinx.coroutines.flow.first
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.toArgb

internal fun JSONArray.objects(): List<JSONObject> = (0 until length()).map { getJSONObject(it) }
internal fun JSONObject.rows(name: String): List<JSONObject> = optJSONArray(name)?.objects() ?: emptyList()
internal fun fields(vararg pairs: Pair<String, Any?>) = JSONObject().apply { pairs.forEach { (k,v) -> put(k,v ?: JSONObject.NULL) } }

@Composable fun ColumnScope.AtlasScreen(world: String, author: Boolean, vm: AppViewModel) {
    val p=vm.atlas;val state by p.state.collectAsStateWithLifecycle()
    LaunchedEffect(world,author) { p.open(world,author) }
    DisposableEffect(world) { onDispose { p.clear() } }
    if(state.world!=world || state.author!=author) return
    val overview=remember(state.overview){JSONObject(state.overview)}
    var mode by remember(world){mutableStateOf("time")}
    val content=remember(state.content,state.contentKind,mode){if(state.contentKind!=mode)JSONObject()else if(state.content.startsWith("["))fields("items" to JSONArray(state.content))else JSONObject(state.content)}
    var calendar by remember(world){mutableStateOf("")}
    var from by remember(world){mutableStateOf("")};var to by remember(world){mutableStateOf("")}
    var center by remember(state.branch){mutableStateOf("")};var centerTitle by remember(state.branch){mutableStateOf("全部资料")}
    var choose by remember(state.branch,author,mode){mutableStateOf(false)};var calendarDialog by remember(state.branch,author,mode){mutableStateOf(false)}
    var record by remember(state.branch,author,mode){mutableStateOf<String?>(null)};var fork by remember(state.branch,author,mode){mutableStateOf(false)}
    var type by remember{mutableStateOf("")};var conversion by remember(state.branch,author,mode){mutableStateOf(false)}
    val types by vm.world.state.collectAsStateWithLifecycle()
    fun query(after:String="") { if(mode=="graph"&&center.isBlank())choose=true else p.query(mode,calendar,from,to,center,after,type) }
    LaunchedEffect(state.branch,state.author,state.version,mode){p.state.first{!it.busy};if(mode!="map")query()}
    Column(Modifier.fillMaxWidth().weight(1f),verticalArrangement=Arrangement.spacedBy(6.dp)) {
        SectionDrawer("视图目录", mode, listOf("time" to "历法与事件", "history" to "历史状态", "map" to "图片地图", "graph" to "局部关系图", "checks" to "一致性提示"), world to author, "atlas_sections",
            select = { mode = it }, actions = {
                MoreActions("atlas_more", buildList {
                    add(SecondaryAction("创建分支快照", !state.busy) { fork = true })
                    add(SecondaryAction("新建历法", !state.busy) { calendarDialog = true })
                    if (mode == "time") {
                        add(SecondaryAction("历法换算", !state.busy && overview.rows("calendars").size >= 2) { conversion = true })
                        add(SecondaryAction("登记事件时间", !state.busy) { record = "event" })
                    }
                    if (mode == "history") add(SecondaryAction("新增历史状态/关系", !state.busy) { record = "assertion" })
                }, Triple(state.branch, author, mode))
            }) {
            LazyRow(Modifier.testTag("atlas_branches"),horizontalArrangement=Arrangement.spacedBy(6.dp)) {items(overview.rows("branches"),key={it.getString("id")}){b->FilterChip(selected=state.branch==b.getString("id"),onClick={p.branch(b.getString("id"))},label={Text(b.getString("title")+if(b.getBoolean("frozen"))" · 快照" else "")})}}
            Text("快照保留分叉时的资料与关系；时间和状态记录可在分支中独立维护。",style=MaterialTheme.typography.bodySmall)
            if(state.busy)LinearProgressIndicator(Modifier.fillMaxWidth())
            state.error?.let{Text(it,color=MaterialTheme.colorScheme.error);TextButton(onClick=p::dismissError){Text("关闭提示")}}
            if(mode=="map") { AtlasMaps(state,p);return@SectionDrawer }
            if(mode!="checks") {
                LazyRow(horizontalArrangement=Arrangement.spacedBy(6.dp)) {item{FilterChip(selected=calendar.isBlank(),onClick={calendar=""},label={Text("所有历法")})};items(overview.rows("calendars"),key={it.getString("id")}){c->FilterChip(selected=calendar==c.getString("id"),onClick={calendar=c.getString("id")},label={Text(c.getString("title")+" · "+c.getString("era"))})}}
                Row(horizontalArrangement=Arrangement.spacedBy(8.dp)) {
                    OutlinedTextField(from,{from=it},label={Text(if(mode=="time")"起始日期 年-月-日" else "指定日期（可空）")},singleLine=true,modifier=Modifier.weight(1f))
                    if(mode=="time")OutlinedTextField(to,{to=it},label={Text("末日（含）")},singleLine=true,modifier=Modifier.weight(1f))
                }
                if(mode=="history"||mode=="graph")TextButton(onClick={choose=true},enabled=!state.busy){Text("选择中心：$centerTitle")}
            }
            Row {
                TextButton(onClick={query()},enabled=!state.busy){Text("查询")}
            }
            if(mode=="graph") {
                LazyRow {item{FilterChip(selected=type.isBlank(),onClick={type=""},label={Text("全部关系")})};items(types.types,key={it.id}){t->FilterChip(selected=type==t.id,onClick={type=t.id},label={Text(t.label)})}}
                Text("仅加载中心的一层邻域，最多 101 个节点/200 条边；指定日期时仅显示有明确有效区间的关系。",style=MaterialTheme.typography.bodySmall)
                AtlasGraph(content){id->p.read("entity",fields("id" to id,"author" to author),"preview")}
            }
            if(mode=="checks")Text("确定性提示按页检查，带来源记录；可能并存的设定、传闻及不确定时间需要人工判断。不会发送 AI 请求。",style=MaterialTheme.typography.bodySmall)
            val rows=if(mode=="graph")content.rows("nodes")else content.rows("items")
            LazyColumn(Modifier.weight(1f).testTag("atlas_items"),verticalArrangement=Arrangement.spacedBy(6.dp)) {
                items(rows,key={it.optString("id",it.toString())}){row->
                    ElevatedCard(Modifier.fillMaxWidth()) {Column(Modifier.padding(12.dp)) {
                        when(mode) {
                            "time" -> {Text(row.optString("title"));Text(row.optString("date_label"));TextButton(onClick={p.read("entity",fields("id" to row.getString("id"),"author" to author),"preview")}){Text("查看事件")};TextButton(onClick={record=row.toString()}){Text("修改时间")}}
                            "history" -> {Text("${row.optString("key")}：${row.optString("value")}");Text(row.optString("date_label"));Text("${if(row.optString("canon_status")=="approved")"正式" else "草案"} · ${if(row.optString("fact_kind")=="rumor")"传闻" else "事实"}${if(row.optBoolean("author_secret"))" · 作者秘密" else ""}",style=MaterialTheme.typography.labelSmall);Row{TextButton(onClick={p.read("entity",fields("id" to row.getString("subject_id"),"author" to author),"preview")}){Text("查看主体")};TextButton(onClick={p.mutate("assertion_delete",fields("id" to row.getString("id"),"revision" to row.getLong("revision")))}){Text("移除记录")};TextButton(onClick={record=row.toString()}){Text("编辑")}}}
                            "graph" -> TextButton(onClick={p.read("entity",fields("id" to row.getString("id"),"author" to author),"preview")}){Text(row.optString("title"))}
                            else -> {Text(row.optString("detail"));Text("${row.optString("severity")} · ${row.optString("rule")}",style=MaterialTheme.typography.labelSmall);Text(row.optString("date_label"));Text("来源记录：${row.optString("source_id")}",style=MaterialTheme.typography.labelSmall);TextButton(onClick={p.read("entity",fields("id" to row.getString("subject_id"),"author" to author),"preview")}){Text("查看资料")}}
                        }
                    }}
                }
                if(rows.isEmpty()&&!state.busy)item{Text("没有当前条件下的记录。未登记时间的旧事件仍可在事件列表查看。")}
                if(content.optBoolean("has_more")||(mode=="history"&&rows.size==50))item{TextButton(onClick={query(if(mode=="history")rows.lastOrNull()?.optString("id")?:"" else content.optString("next"))},enabled=!state.busy){Text("下一页")}}
                if(content.optBoolean("truncated"))item{Text(if(mode=="checks")"提示已达到本页预算；可翻页或按主体缩小范围。" else "邻域已达到显示预算；可从其它节点继续查看。")}
            }
        }
    }
    if(calendarDialog)CalendarDialog(p){calendarDialog=false}
    if(conversion)CalendarConversionDialog(overview,p){conversion=false}
    if(fork)NameDialog("创建独立分支快照",{fork=false}){title->p.mutate("fork",fields("parent" to state.branch,"title" to title))}
    if(choose)AtlasEntityPicker(state,p,{choose=false}){e->center=e.getString("id");centerTitle=e.getString("title");choose=false}
    record?.let{raw->RecordDialog(raw,state,overview,p){record=null}}
    state.preview?.let{raw->val e=remember(raw){JSONObject(raw)};AlertDialog(onDismissRequest=p::dismissPreview,title={Text(e.optString("title"))},text={LazyColumn(Modifier.heightIn(max=400.dp)){item{Text("${e.optString("kind")} · r${e.optLong("revision")}${if(e.optBoolean("frozen"))" · 分支快照" else ""}");Text(e.optString("summary"));Text(e.optString("body"))}}},confirmButton={TextButton(onClick={center=e.getString("id");centerTitle=e.getString("title");mode="graph";p.dismissPreview();p.query("graph",calendar,from,"",center,type=type)}){Text("查看关联")}},dismissButton={TextButton(onClick=p::dismissPreview){Text("返回原位置")}})}
}

@Composable internal fun AtlasGraph(data:JSONObject,open:(String)->Unit) {
    val nodes=data.rows("nodes");val edges=data.rows("edges");val color=MaterialTheme.colorScheme.primary;val line=MaterialTheme.colorScheme.outline
    Canvas(Modifier.fillMaxWidth().height(220.dp).testTag("atlas_graph").pointerInput(data.toString()){detectTapGestures{tap->nodes.minByOrNull{n->hypot(n.getDouble("x")*size.width-tap.x,n.getDouble("y")*size.height-tap.y)}?.let{n->if(hypot(n.getDouble("x")*size.width-tap.x,n.getDouble("y")*size.height-tap.y)<32.dp.toPx())open(n.getString("id"))}}}) {
        val positions=nodes.associate{it.getString("id") to Offset((it.getDouble("x")*size.width).toFloat(),(it.getDouble("y")*size.height).toFloat())}
        for(e in edges){val a=positions[e.optString("from")];val b=positions[e.optString("to")];if(a!=null&&b!=null)drawLine(line,a,b,2.dp.toPx())}
        val label=android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG).apply{this.color=color.toArgb();textSize=12.dp.toPx();textAlign=android.graphics.Paint.Align.CENTER}
        for(n in nodes){positions[n.getString("id")]?.let{position->drawCircle(color,7.dp.toPx(),position);if(nodes.size<=24)drawIntoCanvas{it.nativeCanvas.drawText(n.optString("title").let{t->if(t.codePointCount(0,t.length)>8)t.substring(0,t.offsetByCodePoints(0,8))+"…" else t},position.x,position.y+22.dp.toPx(),label)}}}
    }
}
