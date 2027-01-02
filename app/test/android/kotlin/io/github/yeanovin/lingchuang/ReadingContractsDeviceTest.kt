package io.github.yeanovin.lingchuang

import androidx.activity.compose.setContent
import androidx.compose.foundation.layout.*
import androidx.compose.material3.MaterialTheme
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.v2.createEmptyComposeRule
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.runner.lifecycle.ActivityLifecycleMonitorRegistry
import androidx.test.runner.lifecycle.Stage
import io.github.yeanovin.lingchuang.bridge.*
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test
import org.junit.Rule
import java.util.UUID

class ReadingContractsDeviceTest {
    @get:Rule val compose = createEmptyComposeRule()
    @Test fun composeRendererShowsGfmAndConfirmsExternalLinksWithSafeExtensionFallback() {
        val instrument = InstrumentationRegistry.getInstrumentation()
        val context = instrument.targetContext
        instrument.uiAutomation.executeShellCommand("am start -W -n ${context.packageName}/io.github.yeanovin.lingchuang.MainActivity").use { descriptor ->
            android.os.ParcelFileDescriptor.AutoCloseInputStream(descriptor).bufferedReader().use { check("Error:" !in it.readText()) }
        }
        fun content(source: String, footnotes: Boolean = false) = compose.runOnUiThread {
            val activity = ActivityLifecycleMonitorRegistry.getInstance().getActivitiesInStage(Stage.RESUMED).filterIsInstance<MainActivity>().single()
            activity.setContent { MaterialTheme { Column(Modifier.fillMaxSize().systemBarsPadding().padding(16.dp)) { ReadingMarkdown(source, footnotes) } } }
        }
        content("| 名称 |\n| --- |\n| 港口 |\n\n- [x] 完成任务\n\n~~旧名~~\n\n[外部资料](https://example.org/source)")
        compose.waitUntil(10000) { compose.onAllNodesWithText("港口", substring = true).fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithText("港口", substring = true).assertIsDisplayed()
        compose.onNodeWithText("完成任务", substring = true).assertIsDisplayed()
        compose.onNodeWithText("旧名", substring = true).assertIsDisplayed()
        compose.onNodeWithText("外部资料").performTouchInput { click(center) }
        compose.onNodeWithText("打开外部资料？").assertIsDisplayed()
        compose.onNodeWithText("取消").performClick()
        val source = "原文[^a]与再次[^a]。\n\n[^a]: 解释𠮷\n\n<script>alert(1)</script>\n\n[危险](javascript:alert%281%29) [[同名]]"
        content(source, true)
        compose.waitUntil(10000) { compose.onAllNodesWithText("解释𠮷", substring = true).fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithText("原文[1]与再次[1]。", substring = true).assertIsDisplayed()
        compose.onNodeWithText("<script>alert(1)</script>", substring = true).assertIsDisplayed()
        compose.onNodeWithText("[[同名]]", substring = true).assertIsDisplayed()
        instrument.uiAutomation.takeScreenshot()?.let { image ->
            try { context.cacheDir.resolve("reading-extension-fallback.png").outputStream().use { image.compress(android.graphics.Bitmap.CompressFormat.PNG, 100, it) } }
            finally { image.recycle() }
        }
    }
    @Test fun nativeProjectionKeepsOriginalAndExplicitCoordinateUnits() {
        val source = InstrumentationRegistry.getInstrumentation().context.assets.open("reading-v1.md").bufferedReader().use { it.readText() } + "\u0000"
        for (enabled in listOf(false, true)) {
            val p = JSONObject(readingProjection(UnicodeText.requireValid(source), enabled))
            assertEquals("lc-reading-v1", p.getString("profile")); assertEquals(source, p.getString("source"))
            val visible = p.getString("visible_text"); val segments = p.getJSONArray("segments")
            for (i in 0 until segments.length()) {
                val segment = segments.getJSONObject(i)
                assertEquals(segment.getString("text"), visible.substring(segment.getInt("visible_start_utf16"), segment.getInt("visible_end_utf16")))
                for (end in listOf("start", "end")) assertEquals(segment.getLong("source_${end}_utf16").toULong(), utf8ToUtf16(source, segment.getLong("source_${end}_utf8").toULong()))
            }
            assertEquals(if (enabled) 1 else 0, p.getJSONArray("footnotes").length())
            if (enabled) assertEquals(2, p.getJSONArray("footnotes").getJSONObject(0).getJSONArray("reference_segments").length())
        }
    }
    @Test fun nativeReferencesDisambiguateWithoutLeakingUnavailableTargets() {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val directory = context.cacheDir.resolve("reading-qa-${UUID.randomUUID()}").apply { mkdirs() }
        try {
            AppClient.open(directory.resolve("app.db").absolutePath).use { core ->
                val w = core.createWorld("引用世界"); val b = "continuity:${w.id}"
                val a = core.createEntity(w.id, "person", "同名").let { core.saveEntity(it.copy(canonStatus = "approved")) }
                val c = core.createEntity(w.id, "place", "同名").let { core.saveEntity(it.copy(canonStatus = "approved")) }
                val hidden = core.createEntity(w.id, "note", "秘密标题")
                val candidates = JSONObject(core.readingNameCandidates(w.id, b, "同名", false, "")).getJSONArray("items")
                assertEquals(setOf(a.id, c.id), (0 until candidates.length()).map { candidates.getJSONObject(it).getJSONObject("target").getString("entity_id") }.toSet())
                fun uri(id: String) = "lingchuang://v1/world/${w.id}/continuity/$b/entity/$id"
                core.saveEntity(a.copy(title = "新名"))
                assertEquals("新名", JSONObject(core.resolveReadingReference(uri(a.id), false)).getJSONObject("entity").getString("title"))
                assertEquals(core.resolveReadingReference(uri("missing"), false), core.resolveReadingReference(uri(hidden.id), false))
                assertFalse(validateInternalReference(uri(a.id) + "?author=true"))
                val anchor = """{"route_token":7,"source_id":"chapter:1","revision":3,"start_utf16":2,"end_utf16":4,"item_index":0,"scroll_offset_px":0}"""
                assertTrue(validateReadingReturn(anchor, 7u, "chapter:1", 3, "𠮷e\u0301"))
                assertFalse(validateReadingReturn(anchor, 8u, "chapter:1", 3, "𠮷e\u0301"))
            }
        } finally { directory.deleteRecursively() }
    }
}
