package io.github.yeanovin.lingchuang

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import org.json.JSONArray
import org.json.JSONObject
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.CancellationException

@Composable internal fun CalendarDialog(p:AtlasPresenter,close:()->Unit) {
    var title by remember{mutableStateOf("")};var era by remember{mutableStateOf("")};var months by remember{mutableStateOf("30,30,30,30,30,30,30,30,30,30,30,30")}
    var leap by remember{mutableStateOf("0")};var leapMonth by remember{mutableStateOf("0")};var epoch by remember{mutableStateOf("")};var error by remember{mutableStateOf("")}
    AlertDialog(onDismissRequest=close,title={Text("自定义历法")},text={Column(Modifier.heightIn(max=450.dp).verticalScroll(rememberScrollState()),verticalArrangement=Arrangement.spacedBy(6.dp)){
        OutlinedTextField(title,{title=it},label={Text("历法名称")});OutlinedTextField(era,{era=it},label={Text("纪元名称")})
        OutlinedTextField(months,{months=it},label={Text("每月天数，以逗号分隔")})
        OutlinedTextField(leap,{leap=it},label={Text("每几年闰一次，0 为不置闰")});OutlinedTextField(leapMonth,{leapMonth=it},label={Text("闰年增加一天的月份，0 为无")})
        OutlinedTextField(epoch,{epoch=it},label={Text("共同时间轴起点（可空）")})
        Text("只有明确设置共同时间轴映射的历法才能换算；留空时不推测。现阶段采用规则年/月，不等同任意天文历法。",style=MaterialTheme.typography.bodySmall)
        if(error.isNotBlank())Text(error,color=MaterialTheme.colorScheme.error)
    }},confirmButton={TextButton(onClick={try{
        val days=months.replace('，',',').split(',').map{it.trim().toInt()};val v=fields("id" to "","world_id" to "","title" to title,"era" to era,"months" to JSONArray(days),"leap_every" to leap.toInt(),"leap_month" to leapMonth.toInt(),"epoch_day" to epoch.takeIf{it.isNotBlank()}?.toLong())
        p.mutate("calendar_create",fields("calendar" to v));close()
    }catch(_:Exception){error="请检查名称、天数和数字格式"}},enabled=title.isNotBlank()&&era.isNotBlank()&&UnicodeText.isWellFormed(title+era)){Text("创建")}},dismissButton={TextButton(onClick=close){Text("取消")}})
}

@Composable internal fun AtlasEntityPicker(state:AtlasState,p:AtlasPresenter,close:()->Unit,kind:String="",selected:(JSONObject)->Unit) {
    LaunchedEffect(state.branch,state.author){p.state.first{!it.busy};p.read("entities",fields("author" to state.author,"after" to ""),"entities")}
    val page=remember(state.entities){JSONObject(state.entities)}
    AlertDialog(onDismissRequest=close,title={Text("当前分支资料")},text={LazyColumn(Modifier.heightIn(max=360.dp)){
        items(page.rows("items").filter{kind.isBlank()||it.optString("kind")==kind},key={it.getString("id")}){e->TextButton(onClick={selected(e)}){Text("${e.getString("title")} · ${e.getString("kind")}")}}
        if(page.optBoolean("has_more"))item{TextButton(onClick={p.read("entities",fields("author" to state.author,"after" to page.optString("next")),"entities")},enabled=!state.busy){Text("下一页")}}
        if(page.rows("items").isEmpty())item{Text(if(state.busy)"正在读取…" else "没有可见资料。草案需开启作者视图。")}
    }},confirmButton={TextButton(onClick=close){Text("关闭")}})
}

@Composable internal fun CalendarConversionDialog(overview:JSONObject,p:AtlasPresenter,close:()->Unit){
    val calendars=overview.rows("calendars")
    var source by remember{mutableStateOf(calendars.first().getString("id"))};var target by remember{mutableStateOf(calendars.last().getString("id"))}
    var date by remember{mutableStateOf("1-1-1")};var result by remember{mutableStateOf("")};var busy by remember{mutableStateOf(false)}
    val scope=rememberCoroutineScope()
    AlertDialog(onDismissRequest=close,title={Text("历法换算")},text={Column(Modifier.heightIn(max=450.dp).verticalScroll(rememberScrollState())){
        Text("原历法");calendars.forEach{c->FilterChip(selected=source==c.getString("id"),onClick={source=c.getString("id");result=""},label={Text("${c.getString("title")} · ${c.getString("era")}")})}
        Text("目标历法");calendars.forEach{c->FilterChip(selected=target==c.getString("id"),onClick={target=c.getString("id");result=""},label={Text("${c.getString("title")} · ${c.getString("era")}")})}
        OutlinedTextField(date,{date=it;result=""},label={Text("原日期 年-月-日")},enabled=!busy)
        Text("仅使用明确登记的共同时间轴映射。")
        if(result.isNotBlank())Text(result)
    }},confirmButton={TextButton(enabled=!busy,onClick={busy=true;scope.launch{try{result=p.convertDate(source,target,date)}catch(e:CancellationException){throw e}catch(_:Exception){result="日期无效或换算失败"}finally{busy=false}}}){Text("换算")}},dismissButton={TextButton(onClick=close){Text("关闭")}})
}

@Composable internal fun RecordDialog(raw:String,state:AtlasState,overview:JSONObject,p:AtlasPresenter,close:()->Unit) {
    val existing=remember(raw){if(raw.startsWith("{"))JSONObject(raw)else null};val eventMode=raw=="event"||(existing!=null&&!existing.has("subject_id"))
    var subject by remember{mutableStateOf(existing?.optString(if(eventMode)"id" else "subject_id")?:"")};var subjectTitle by remember{mutableStateOf(existing?.optString(if(eventMode)"title" else "subject_title")?:"")}
    var calendar by remember{mutableStateOf(existing?.optJSONObject("span")?.optString("calendar_id")?:overview.rows("calendars").firstOrNull()?.optString("id")?:"")}
    fun dateText(key:String):String=existing?.optJSONObject(key)?.let{"${it.getInt("year")}-${it.getInt("month")}-${it.getInt("day")}"}?:"1-1-1"
    var start by remember{mutableStateOf(dateText("start_date"))};var end by remember{mutableStateOf(dateText("end_date"))}
    var precision by remember{mutableStateOf(existing?.optJSONObject("span")?.optString("precision")?:"exact")};var key by remember{mutableStateOf(existing?.optString("key")?:"")};var value by remember{mutableStateOf(existing?.optString("value")?:"")}
    var target by remember{mutableStateOf(existing?.optString("object_id")?:"")};var targetTitle by remember{mutableStateOf(existing?.optString("object_title")?:"")};var source by remember{mutableStateOf(existing?.optString("source_id")?:"")};var sourceTitle by remember{mutableStateOf(existing?.optString("source_title")?:"")}
    var secret by remember{mutableStateOf(existing?.optBoolean("author_secret")?:false)};var approved by remember{mutableStateOf(existing?.optString("canon_status")=="approved")};var rumor by remember{mutableStateOf(existing?.optString("fact_kind")=="rumor")};var picker by remember{mutableStateOf("")}
    AlertDialog(onDismissRequest=close,title={Text(if(eventMode)"事件时间" else "历史状态或关系")},text={Column(Modifier.heightIn(max=450.dp).verticalScroll(rememberScrollState()),verticalArrangement=Arrangement.spacedBy(6.dp)){
        TextButton(onClick={picker="subject"}){Text("${if(eventMode)"事件" else "主体"}：${subjectTitle.ifBlank{"选择资料"}}")}
        if(existing!=null)Text("当前：${existing.optString("date_label")}；保存会替换此分支的时间登记。")
        overview.rows("calendars").forEach{c->FilterChip(selected=calendar==c.getString("id"),onClick={calendar=c.getString("id")},label={Text(c.getString("title"))})}
        Row{listOf("exact" to "明确","approximate" to "约略","unknown" to "未知").forEach{(id,label)->FilterChip(selected=precision==id,onClick={precision=id},label={Text(label)})}}
        if(precision!="unknown"){OutlinedTextField(start,{start=it},label={Text("首日 年-月-日")});OutlinedTextField(end,{end=it},label={Text("末日（含） 年-月-日")})}
        if(!eventMode){OutlinedTextField(key,{key=it},label={Text("属性/关系，如职务、效忠")});OutlinedTextField(value,{value=it},label={Text("状态值或关系说明")});TextButton(onClick={picker="target"}){Text("关联对象（可选）：${targetTitle.ifBlank{"未选择"}}")};TextButton(onClick={picker="source"}){Text("来源（可选）：${sourceTitle.ifBlank{"未选择"}}")};Row{Checkbox(approved,{approved=it});Text("正式");Checkbox(secret,{secret=it});Text("作者秘密")};Row{Checkbox(rumor,{rumor=it});Text("传闻")}}
        Text("时间为所选历法中的日期；未知时间不参与确定性先后比较。",style=MaterialTheme.typography.bodySmall)
    }},confirmButton={TextButton(onClick={p.saveRecord(if(eventMode)subject else "",existing?.optLong("revision",-1)?:-1,calendar,start,end,precision,subject,key,value,target,source,secret,approved,rumor,if(eventMode)"" else existing?.optString("id")?:"");close()},enabled=!state.busy&&subject.isNotBlank()&&(precision=="unknown"||calendar.isNotBlank())&&(eventMode||key.isNotBlank()&&value.isNotBlank())&&UnicodeText.isWellFormed(key+value)){Text("保存")}},dismissButton={TextButton(onClick=close){Text("取消")}})
    if(picker.isNotEmpty())AtlasEntityPicker(state,p,{picker=""},selected={e->when(picker){"subject"->{subject=e.getString("id");subjectTitle=e.getString("title")};"target"->{target=e.getString("id");targetTitle=e.getString("title")};else->{source=e.getString("id");sourceTitle=e.getString("title")}};picker=""},kind=if(eventMode&&picker=="subject")"event" else "")
}
