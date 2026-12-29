package io.github.yeanovin.lingchuang

import android.net.Uri
import io.github.yeanovin.lingchuang.bridge.AppClient
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.*
import org.json.JSONObject
import java.io.File
import java.util.UUID

data class AtlasState(
    val world: String = "", val branch: String = "", val author: Boolean = false,
    val overview: String = "{}", val entities: String = "{}", val content: String = "{}", val contentKind: String = "",
    val preview: String? = null, val busy: Boolean = false, val error: String? = null,
    val version: Long = 0,
)
class AtlasPresenter(private val core: () -> AppClient, private val scope: CoroutineScope, private val app: FoundationApplication) {
    private val mutable = MutableStateFlow(AtlasState())
    val state = mutable.asStateFlow()
    private var route = 0L
    private var operation: Job? = null
    fun clear() { route++; operation?.cancel(); mutable.value = AtlasState() }
    fun dismissPreview() { mutable.update { it.copy(preview = null) } }
    fun dismissError() { mutable.update { it.copy(error = null) } }
    private suspend fun call(op: String, fields: JSONObject, before: AtlasState): String = withContext(Dispatchers.IO) {
        fields.put("op", op).put("world", before.world)
        if (op !in listOf("overview", "calendar_create", "date_ordinal", "date_convert", "fork", "layer", "marker_delete", "map_delete", "viewport")) fields.put("branch", before.branch)
        core().worldView(UnicodeText.requireValid(fields.toString()))
    }
    private fun launch(block: suspend (AtlasState, Long) -> Unit): Job? {
        if (state.value.busy) return null
        val before = state.value; val expected = route
        mutable.update { it.copy(busy = true, error = null) }
        return scope.launch {
            if (route != expected) return@launch
            try { block(before, expected) }
            catch (e: CancellationException) { throw e }
            catch (e: Exception) { if (expected == route) mutable.update { it.copy(error = e.message ?: "世界视图操作失败") } }
            finally { if (expected == route) mutable.update { it.copy(busy = false) } }
        }.also { operation = it }
    }
    fun open(world: String, author: Boolean) {
        if (state.value.world == world && state.value.author == author) return
        clear(); mutable.value = AtlasState(world = world, branch = "continuity:$world", author = author)
        refresh()
    }
    fun branch(id: String) {
        route++; operation?.cancel()
        mutable.update { it.copy(branch = id, content = "{}", entities = "{}", preview = null, busy = false, version = it.version + 1) }
        refresh()
    }
    private suspend fun overview(before: AtlasState, expected: Long) {
        val result = call("overview", JSONObject(), before)
        if (route == expected) mutable.update { it.copy(overview = result) }
    }
    fun refresh() = launch { before, expected -> overview(before, expected) }
    fun read(op: String, fields: JSONObject, slot: String = "content") = launch { before, expected ->
        val result = call(op, fields, before)
        if (route == expected) mutable.update { when (slot) {
            "entities" -> it.copy(entities = result)
            "preview" -> it.copy(preview = result)
            else -> it.copy(content = result, contentKind = op)
        } }
    }
    fun mutate(op: String, fields: JSONObject) = launch { before, expected ->
        call(op, fields, before)
        if (route == expected) { overview(before, expected); mutable.update { it.copy(version = it.version + 1) } }
    }
    private fun parsedDate(date: String): JSONObject {
        val parts = date.trim().split('-').map { it.toIntOrNull() ?: error("日期格式为 年-月-日") }
        require(parts.size == 3) { "日期格式为 年-月-日" }
        return JSONObject().put("year", parts[0]).put("month", parts[1]).put("day", parts[2])
    }
    suspend fun convertDate(calendar: String, target: String, date: String): String {
        val before=state.value;val expected=route
        val result=JSONObject(call("date_convert",JSONObject().put("calendar",calendar).put("target",target).put("date",parsedDate(date)),before))
        check(route==expected){"世界或分支已切换"}
        val converted=result.optJSONObject("date") ?: return "没有可用映射或日期超出目标历法范围，无法换算。"
        return "${converted.getInt("year")}-${converted.getInt("month")}-${converted.getInt("day")}"
    }
    private suspend fun ordinal(before: AtlasState, calendar: String, date: String): Long {
        val fields = JSONObject().put("calendar", calendar).put("date", parsedDate(date))
        return JSONObject(call("date_ordinal", fields, before)).getLong("day")
    }
    fun saveRecord(event: String, revision: Long, calendar: String, start: String, end: String, precision: String, subject: String, key: String, value: String, target: String, source: String, secret: Boolean, approved: Boolean, rumor: Boolean, assertionId: String) = launch { before, expected ->
        val span = JSONObject().put("calendar_id", calendar).put("precision", precision)
        if (precision == "unknown") span.put("start", JSONObject.NULL).put("end", JSONObject.NULL)
        else span.put("start", ordinal(before, calendar, start)).put("end", ordinal(before, calendar, end) + 1)
        if (event.isNotBlank()) call("date_save", JSONObject().put("event", event).put("revision", revision).put("span", span), before)
        else {
            val record = JSONObject().put("id", assertionId).put("subject_id", subject).put("object_id", target).put("key", key).put("value", value).put("span", span).put("source_id", source).put("canon_status", if (approved) "approved" else "draft").put("fact_kind", if(rumor) "rumor" else "fact").put("author_secret", secret).put("revision", if(assertionId.isBlank())0 else revision)
            call("assertion_save", JSONObject().put("assertion", record), before)
        }
        if (route == expected) mutable.update { it.copy(version = it.version + 1) }
    }
    fun query(mode: String, calendar: String, from: String, to: String, center: String, after: String = "", type: String = "") = launch { before, expected ->
        val request = JSONObject().put("author", before.author)
        val result = when (mode) {
            "time" -> {
                request.put("calendar", calendar).put("unknown", true).put("after", after)
                request.put("from", if (from.isBlank()) JSONObject.NULL else ordinal(before, calendar, from))
                request.put("to", if (to.isBlank()) JSONObject.NULL else ordinal(before, calendar, to) + 1)
                call("timeline", request, before)
            }
            "history" -> call("assertions", request.put("subject", center).put("calendar", calendar).put("day", if (from.isBlank()) JSONObject.NULL else ordinal(before, calendar, from)).put("after", after), before)
            "graph" -> call("graph", request.put("center", center).put("filter", type).put("calendar", calendar).put("day", if (from.isBlank()) JSONObject.NULL else ordinal(before, calendar, from)), before)
            else -> call("checks", request.put("after", after), before)
        }
        if (route == expected) mutable.update { it.copy(content = result, contentKind = mode) }
    }
    fun importMap(uri: Uri) = launch { before, expected ->
        withContext(Dispatchers.IO) {
            val file = app.cacheDir.resolve("atlas-import-${UUID.randomUUID()}.tmp")
            try {
                app.contentResolver.openInputStream(uri)?.use { BoundedFiles.copy(it, file, 32L * 1024 * 1024) } ?: error("无法读取地图")
                MapImages.validate(file)
                core().importWorldMap(before.world, BoundedFiles.name(app.contentResolver, uri), file.absolutePath)
            } finally { file.delete() }
        }
        if (route == expected) { overview(before, expected); mutable.update { it.copy(version = it.version + 1) } }
    }
    suspend fun mapFile(world: String, id: String): File {
        val file = app.cacheDir.resolve("atlas-view-${UUID.randomUUID()}.img")
        try { withContext(Dispatchers.IO) { core().exportWorldMap(world, id, file.absolutePath) }; return file }
        catch (e: Exception) { withContext(NonCancellable + Dispatchers.IO) { file.delete() }; throw e }
    }
}
