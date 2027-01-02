package io.github.yeanovin.lingchuang

import android.graphics.Bitmap
import android.graphics.Color
import android.view.View
import android.view.ViewGroup
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.v2.createEmptyComposeRule
import androidx.lifecycle.ViewModelProvider
import androidx.compose.ui.semantics.SemanticsActions
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.runner.lifecycle.ActivityLifecycleMonitorRegistry
import androidx.test.runner.lifecycle.Stage
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import java.util.UUID

class AtlasUiDeviceTest {
    @get:Rule val compose = createEmptyComposeRule()
    private val instrument get() = InstrumentationRegistry.getInstrumentation()
    private fun activity() = ActivityLifecycleMonitorRegistry.getInstance().getActivitiesInStage(Stage.RESUMED).filterIsInstance<MainActivity>().single()
    private lateinit var vm: AppViewModel

    private fun settled(kind: String) {
        compose.waitUntil(15000) { vm.atlas.state.value.let { !it.busy && it.contentKind == kind } }
        assertNull(vm.atlas.state.value.error)
    }
    private fun mode(title: String) {
        compose.onAllNodes(isDialog()).assertCountEquals(0)
        compose.onNodeWithTag("atlas_sections").performClick()
        compose.onNodeWithText(title, substring = false).performClick()
    }
    private fun mapText(title:String):SemanticsNodeInteraction {
        val list=compose.onNodeWithTag("atlas_map_scroll")
        list.performScrollToNode(hasText(title,substring=false))
        val node=compose.onNodeWithText(title,substring=false)
        // LazyRow can be composed when only its top edge intersects the viewport.
        // Bring the text itself fully into the vertical viewport before tapping.
        val viewport=list.fetchSemanticsNode().boundsInRoot
        val target=node.getUnclippedBoundsInRoot()
        val density=instrument.targetContext.resources.displayMetrics.density
        val top=target.top.value*density;val bottom=target.bottom.value*density
        val delta=when{bottom>viewport.bottom->bottom-viewport.bottom+28f;top<viewport.top->top-viewport.top-28f;else->0f}
        if(delta!=0f)list.performSemanticsAction(SemanticsActions.ScrollBy){it(0f,delta)}
        compose.waitForIdle()
        return node.assertIsDisplayed()
    }
    private fun mapView(): MapTileView {
        var result: MapTileView? = null
        compose.runOnIdle {
            fun find(view: View): MapTileView? {
                if (view is MapTileView) return view
                if (view is ViewGroup) for (i in 0 until view.childCount) find(view.getChildAt(i))?.let { return it }
                return null
            }
            result = find(activity().window.decorView)
        }
        return checkNotNull(result)
    }
    private fun pinMatchesRenderedImage() {
        compose.onNodeWithTag("atlas_map_scroll").performScrollToNode(hasTestTag("atlas_map"))
        val tile = mapView()
        var evidence = ""
        var saved = false
        compose.waitUntil(10000) {
            var x = 0; var y = 0; var middleX=0;var middleY=0
            compose.runOnIdle {
                val where = IntArray(2); tile.getLocationOnScreen(where)
                val point = MapGeometry(32, 32, tile.width, tile.height, tile.current()).screen(0.25, 0.75)
                x = where[0] + point.x.toInt(); y = where[1] + point.y.toInt()
                middleX=where[0]+tile.width/2;middleY=where[1]+tile.height/2
            }
            val screenshot = instrument.uiAutomation.takeScreenshot() ?: return@waitUntil false
            val blueOffset = (6 * instrument.targetContext.resources.displayMetrics.density).toInt()
            try {
                val inside=x in 0 until screenshot.width-blueOffset && y in 0 until screenshot.height
                evidence="point=$x,$y view=${tile.width}x${tile.height} screen=${screenshot.width}x${screenshot.height} display=${tile.display?.displayId} colors="+if(inside)"${screenshot.getPixel(x,y)},${screenshot.getPixel(x+blueOffset,y)}" else "outside"
                val matches=inside&&screenshot.getPixel(x,y)==Color.WHITE&&screenshot.getPixel(x+blueOffset,y)==Color.rgb(35,89,170)&&screenshot.getPixel(middleX,middleY)==Color.rgb(120,180,80)
                if(!matches&&!saved){instrument.targetContext.cacheDir.resolve("atlas-ui-render.png").outputStream().use{screenshot.compress(Bitmap.CompressFormat.PNG,100,it)};saved=true}
                instrument.targetContext.cacheDir.resolve("atlas-ui-render.txt").writeText(evidence)
                if(matches){instrument.targetContext.cacheDir.resolve("atlas-ui-render.png").delete();instrument.targetContext.cacheDir.resolve("atlas-ui-render.txt").delete()};matches
            }
            finally { screenshot.recycle() }
        }
    }

    @Test fun calendarHistoryBranchGraphAndMapUiSurviveRecreation() {
        val context = instrument.targetContext
        instrument.uiAutomation.executeShellCommand("am start -W -n ${context.packageName}/io.github.yeanovin.lingchuang.MainActivity").use { descriptor ->
            android.os.ParcelFileDescriptor.AutoCloseInputStream(descriptor).bufferedReader().use { check("Error:" !in it.readText()) }
        }
        val app = context.applicationContext as FoundationApplication
        val core = app.core
        val world = core.createWorld("视图验收${System.currentTimeMillis()}")
        val person = core.createEntity(world.id, "person", "视图人物𠮷").let { core.saveEntity(it.copy(canonStatus = "approved", body = "资料e\u0301👨‍👩‍👧‍👦")) }
        val event = core.createEntity(world.id, "event", "视图登基事件").let { core.saveEntity(it.copy(canonStatus = "approved")) }
        val branch = "continuity:${world.id}"
        fun call(op: String, vararg values: Pair<String, Any?>): JSONObject {
            val request = JSONObject().put("op", op).put("world", world.id)
            values.forEach { (key, value) -> request.put(key, value ?: JSONObject.NULL) }
            return JSONObject(core.worldView(request.toString()))
        }
        val calendar = call("calendar_create", "calendar" to JSONObject("""{"id":"","world_id":"","title":"星历","era":"星元","months":[30,30,30,30,30,30,30,30,30,30,30,30],"leap_every":0,"leap_month":0,"epoch_day":0}""")).getString("id")
        val span = JSONObject().put("calendar_id", calendar).put("precision", "exact").put("start", 0).put("end", 10)
        call("date_save", "branch" to branch, "event" to event.id, "revision" to -1, "span" to span)
        call("assertion_save", "branch" to branch, "assertion" to JSONObject().put("id", "").put("subject_id", person.id).put("object_id", event.id).put("key", "职务").put("value", "国王").put("span", span).put("source_id", "").put("canon_status", "approved").put("fact_kind", "fact").put("author_secret", false).put("revision", 0))
        val image = context.cacheDir.resolve("atlas-ui-${UUID.randomUUID()}.png")
        val bitmap = Bitmap.createBitmap(32, 32, Bitmap.Config.ARGB_8888).apply { eraseColor(Color.rgb(120, 180, 80)) }
        try { image.outputStream().use { assertTrue(bitmap.compress(Bitmap.CompressFormat.PNG, 100, it)) } }
        finally { bitmap.recycle() }
        val map = try { core.importWorldMap(world.id, "验收地图", image.absolutePath) } finally { image.delete() }
        val info = call("map", "branch" to branch, "id" to map, "author" to false, "after" to "")
        call("marker", "branch" to branch, "map" to map, "layer" to info.getJSONArray("layers").getJSONObject(0).getString("id"), "entity" to person.id, "x" to 0.25, "y" to 0.75)
        compose.runOnIdle { vm = ViewModelProvider(activity())[AppViewModel::class.java]; vm.navigate(1) }
        compose.waitUntil(15000) { vm.state.value.tab == 1 && vm.state.value.scopeId == null }
        compose.runOnIdle { vm.openScope(world) }
        compose.waitUntil(15000) { compose.onAllNodesWithTag("world_sections").fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithTag("world_sections").performClick()
        compose.onNodeWithText("世界视图").performClick(); settled("time")
        compose.onNodeWithText("视图登基事件").assertExists()
        compose.onNodeWithText("修改时间").performClick()
        compose.onNodeWithText("1-1-10", substring = false).assertExists()
        compose.onNodeWithText("取消", substring = false).performClick()
        mode("历史状态"); settled("history")
        compose.onNodeWithText("职务：国王").assertExists()
        mode("一致性提示"); settled("checks")
        compose.onNodeWithText("职务 尚未填写资料来源").assertExists()
        mode("局部关系图")
        compose.waitUntil(10000) { compose.onAllNodesWithText("当前分支资料").fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithText("视图人物𠮷 · person").performClick()
        compose.onNodeWithText("查询", substring = false).performClick(); settled("graph")
        compose.onNodeWithTag("atlas_graph").performTouchInput { click(center) }
        compose.waitUntil(10000) { vm.atlas.state.value.preview != null }
        compose.onNodeWithText("返回原位置").performClick()
        compose.onNodeWithTag("atlas_more").performClick()
        compose.onNodeWithText("创建分支快照").performClick()
        compose.onNode(hasSetTextAction() and hasAnyAncestor(isDialog())).performTextInput("设备平行线")
        compose.onNodeWithText("创建", substring = false).performClick()
        compose.waitUntil(15000) { !vm.atlas.state.value.busy && vm.atlas.state.value.overview.contains("设备平行线") }
        compose.onNodeWithTag("atlas_branches").performScrollToNode(hasText("设备平行线 · 快照"))
        compose.onNodeWithText("设备平行线 · 快照").performClick()
        compose.waitUntil(15000) { !vm.atlas.state.value.busy && vm.atlas.state.value.branch != branch }
        compose.waitUntil(10000) { compose.onAllNodesWithText("当前分支资料").fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithText("关闭",substring=false).performClick()
        mode("图片地图")
        compose.onNodeWithText("验收地图", substring = false).performClick(); settled("map")
        compose.waitUntil(10000) { runCatching { mapView() }.isSuccess }
        pinMatchesRenderedImage()
        val label=compose.onNodeWithText("图片地图",substring=false).captureToImage()
        val labelPixels=IntArray(label.width*label.height);label.readPixels(labelPixels)
        assertTrue("Map drawing covered the mode label",labelPixels.toSet().size>8)
        compose.onNodeWithText("放大", substring = false).performScrollTo().performClick()
        compose.onNodeWithText("旋转", substring = false).performScrollTo().performClick()
        pinMatchesRenderedImage()
        compose.onNodeWithText("保存视图", substring = false).performScrollTo().performClick()
        compose.waitUntil(10000) { !vm.atlas.state.value.busy && JSONObject(vm.atlas.state.value.content).optLong("revision") == 1L }
        mapText("默认标记").assertIsEnabled().performClick()
        compose.waitUntil(10000){assertNull(vm.atlas.state.value.error);!vm.atlas.state.value.busy&&JSONObject(vm.atlas.state.value.content).optJSONArray("markers")?.length()==0}
        mapText("默认标记").assertIsEnabled().performClick()
        compose.waitUntil(10000){assertNull(vm.atlas.state.value.error);!vm.atlas.state.value.busy&&JSONObject(vm.atlas.state.value.content).optJSONArray("markers")?.length()==1}
        mapText("移除标记").assertIsDisplayed()
        compose.runOnIdle { activity().recreate() }
        compose.waitUntil(15000) { compose.onAllNodesWithTag("atlas_sections").fetchSemanticsNodes().isNotEmpty() }
        mode("图片地图")
        compose.onNodeWithText("验收地图", substring = false).performClick(); settled("map")
        pinMatchesRenderedImage()
        val restored = mapView()
        compose.runOnIdle { assertEquals(90, restored.current().rotation); assertEquals(1.5, restored.current().zoom, 0.0001) }
        instrument.uiAutomation.takeScreenshot()?.let{screen->try{instrument.targetContext.cacheDir.resolve("atlas-ui-success.png").outputStream().use{screen.compress(Bitmap.CompressFormat.PNG,100,it)}}finally{screen.recycle()}}
        compose.runOnIdle { vm.navigate(1) }
    }
}
