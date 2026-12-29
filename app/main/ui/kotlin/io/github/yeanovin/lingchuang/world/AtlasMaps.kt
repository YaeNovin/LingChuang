package io.github.yeanovin.lingchuang

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.first
import org.json.JSONObject
import java.io.File

@Composable internal fun ColumnScope.AtlasMaps(state: AtlasState, p: AtlasPresenter) {
    val overview = remember(state.overview) { JSONObject(state.overview) }
    var map by remember(state.world) { mutableStateOf("") }
    var file by remember(map) { mutableStateOf<File?>(null) }
    var view by remember(map) { mutableStateOf<MapTileView?>(null) }
    var draftView by remember(map) { mutableStateOf<MapView?>(null) }
    var point by remember(map) { mutableStateOf<MapPoint?>(null) }
    var selecting by remember(map, state.branch) { mutableStateOf(false) }
    var error by remember(map) { mutableStateOf("") }
    var deletion by remember(map) { mutableStateOf(false) }
    var activeLayer by remember(map) { mutableStateOf("") }
    var layerDialog by remember(map) { mutableStateOf(false) }
    val info = remember(state.content) { runCatching { JSONObject(state.content) }.getOrElse { JSONObject() } }
    val current = state.contentKind == "map" && info.optString("id") == map
    val pins = if (current) info.rows("markers").map {
        MapPin(it.getString("entity_id"), it.getDouble("x"), it.getDouble("y"), it.optString("title"))
    } else emptyList()
    val initial = info.optJSONObject("viewport") ?: JSONObject()
    fun viewport() = view?.current() ?: draftView ?: MapView(
        initial.optDouble("x", 0.5), initial.optDouble("y", 0.5),
        initial.optDouble("zoom", 1.0), initial.optInt("rotation", 0),
    )
    fun show(value: MapView) { draftView = value; view?.setViewport(value) }
    fun select(pin: MapPin?, position: MapPoint) {
        if (pin != null) p.read("entity", fields("id" to pin.id, "author" to state.author), "preview")
        else if (position.x in 0.0..1.0 && position.y in 0.0..1.0) { point = position; selecting = true }
    }
    val importer = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { it?.let(p::importMap) }
    LaunchedEffect(map, state.branch, state.author, state.version) {
        p.state.first { !it.busy }
        if (map.isNotBlank()) p.read("map", fields("id" to map, "author" to state.author, "after" to ""))
    }
    LaunchedEffect(map) {
        if (map.isNotBlank()) try {
            val loaded = p.mapFile(state.world, map)
            if (!currentCoroutineContext().isActive) { loaded.delete(); return@LaunchedEffect }
            file = loaded
        } catch (e: CancellationException) { throw e }
        catch (_: Exception) { error = "无法读取地图原图" }
    }
    // The panel owns the file; virtualized views own only their decoder and bitmap.
    DisposableEffect(file) { val owned = file; onDispose { owned?.delete() } }
    LaunchedEffect(state.overview) {
        if (map.isNotBlank() && overview.rows("maps").none { it.optString("id") == map }) map = ""
    }
    LazyColumn(Modifier.fillMaxWidth().weight(1f).testTag("atlas_map_scroll"), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        item(key = "map-selector") {
            LazyRow {
                items(overview.rows("maps"), key = { it.getString("id") }) { image ->
                    FilterChip(selected = map == image.getString("id"), onClick = { map = image.getString("id") }, label = { Text(image.getString("title")) })
                }
                item { TextButton(onClick = { importer.launch(arrayOf("image/png", "image/jpeg")) }, enabled = !state.busy) { Text("导入图片地图") } }
            }
        }
        if (map.isBlank()) item { Text("可导入不超过 32 MiB、32768×32768 的 PNG/JPEG；显示时按可见区域采样。原图方向可通过旋转调整。") }
        if (error.isNotBlank()) item { Text(error, color = MaterialTheme.colorScheme.error) }
        if (current) {
            item(key = "map-controls") {
                Row {
                    TextButton(onClick = { show(viewport().let { it.copy(zoom = (it.zoom * 1.5).coerceIn(1.0, 32.0)) }) }) { Text("放大") }
                    TextButton(onClick = { show(viewport().let { it.copy(zoom = (it.zoom / 1.5).coerceIn(1.0, 32.0)) }) }) { Text("缩小") }
                    TextButton(onClick = { show(viewport().let { it.copy(rotation = (it.rotation + 90) % 360) }) }) { Text("旋转") }
                    TextButton(onClick = {
                        val value = viewport()
                        p.mutate("viewport", fields("map" to map, "revision" to info.getLong("revision"), "viewport" to fields("x" to value.x, "y" to value.y, "zoom" to value.zoom, "rotation" to value.rotation)))
                    }, enabled = !state.busy) { Text("保存视图") }
                }
            }
            item(key = "map-viewer") {
                file?.let { source ->
                    key(map, source.absolutePath) {
                        AndroidView(factory = { context ->
                            MapTileView(context).apply {
                                source(source, viewport()); changed = { draftView = it }; selected = ::select
                                failure = { error = it }; view = this
                            }
                        }, update = { tile ->
                            tile.pins(pins); tile.selected = ::select; tile.changed = { draftView = it }
                        }, onRelease = { tile ->
                            if (view === tile) { draftView = tile.current(); view = null }
                            tile.release()
                        }, modifier = Modifier.fillMaxWidth().height(260.dp).testTag("atlas_map"))
                    }
                }
            }
            item(key = "map-layers") {
                LazyRow {
                    items(info.rows("layers"), key = { it.getString("id") }) { layer ->
                        FilterChip(selected = layer.getBoolean("visible"), enabled = !state.busy, onClick = {
                            p.mutate("layer", fields("map" to map, "id" to layer.getString("id"), "title" to layer.getString("title"), "visible" to !layer.getBoolean("visible")))
                        }, label = { Text(layer.getString("title")) })
                    }
                    item { TextButton(onClick = { layerDialog = true }, enabled = !state.busy) { Text("新增图层") } }
                }
            }
            item(key = "map-target-layer") {
                LazyRow {
                    items(info.rows("layers"), key = { it.getString("id") }) { layer ->
                        FilterChip(selected = activeLayer == layer.getString("id"), onClick = { activeLayer = layer.getString("id") }, label = { Text("添加到：${layer.getString("title")}") })
                    }
                }
            }
            item { Text("点击地图空白位置添加标记；也可在下方通过列表查看资料。坐标固定在原图，旋转和缩放不修改它。", style = MaterialTheme.typography.bodySmall) }
            items(info.rows("markers"), key = { it.getString("id") }) { marker ->
                Row {
                    TextButton(onClick = { p.read("entity", fields("id" to marker.getString("entity_id"), "author" to state.author), "preview") }) { Text(marker.optString("title")) }
                    TextButton(onClick = { p.mutate("marker_delete", fields("map" to map, "id" to marker.getString("id"))) }, enabled = !state.busy) { Text("移除标记") }
                }
            }
            if (info.optBoolean("has_more")) item {
                TextButton(onClick = { p.read("map", fields("id" to map, "author" to state.author, "after" to info.optString("next"))) }, enabled = !state.busy) { Text("下一页标记") }
            }
            item { TextButton(onClick = { deletion = true }, enabled = !state.busy) { Text("删除地图及标记") } }
        }
    }
    if (current && selecting) AtlasEntityPicker(state, p, { selecting = false }) { entity ->
        point?.let { position ->
            (info.rows("layers").firstOrNull { it.getString("id") == activeLayer } ?: info.rows("layers").firstOrNull { it.optBoolean("visible") })?.let { layer ->
                p.mutate("marker", fields("map" to map, "layer" to layer.getString("id"), "entity" to entity.getString("id"), "x" to position.x, "y" to position.y))
            }
        }
        selecting = false
    }
    if (current && deletion) AlertDialog(onDismissRequest = { deletion = false }, title = { Text("删除此地图？") }, text = { Text("原图、图层和标记将一并移除；实体资料会保留。") }, confirmButton = {
        TextButton(onClick = { p.mutate("map_delete", fields("map" to map, "revision" to info.getLong("revision"))); deletion = false }) { Text("删除") }
    }, dismissButton = { TextButton(onClick = { deletion = false }) { Text("取消") } })
    if (current && layerDialog) NameDialog("新增地图图层", { layerDialog = false }) { title ->
        p.mutate("layer", fields("map" to map, "id" to "", "title" to title, "visible" to true))
    }
}
