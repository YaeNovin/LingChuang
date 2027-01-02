// SPDX-License-Identifier: AGPL-3.0-only
package io.github.yeanovin.lingchuang.prototype

import android.content.pm.ActivityInfo
import android.content.res.Configuration
import android.graphics.Bitmap
import android.graphics.RectF
import android.view.WindowInsets
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.v2.createEmptyComposeRule
import androidx.test.platform.app.InstrumentationRegistry
import org.json.JSONArray
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.*
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import java.io.File
import kotlin.math.abs

class UiFoundationLayoutDeviceTest {
    @get:Rule val compose = createEmptyComposeRule()
    private lateinit var scenario: PrototypeTestHost
    private val instrumentation get() = InstrumentationRegistry.getInstrumentation()
    private val targets = listOf("editor_back", "tool_chat", "tool_proofread", "tool_save", "more_tools")

    @Before fun launch() { launchWithScale(0f) }
    @After fun close() { scenario.close() }

    private fun launchWithScale(scale: Float) {
        scenario = PrototypeTestHost().also { it.launch(scale) }
        rotate(false)
    }
    private fun rotate(landscape: Boolean) {
        scenario.onActivity { it.requestedOrientation = if (landscape) ActivityInfo.SCREEN_ORIENTATION_LANDSCAPE else ActivityInfo.SCREEN_ORIENTATION_PORTRAIT }
        compose.waitUntil(15000) {
            var matches = false
            scenario.onActivity { matches = it.resources.configuration.orientation == if (landscape) Configuration.ORIENTATION_LANDSCAPE else Configuration.ORIENTATION_PORTRAIT }
            matches
        }
        compose.waitForIdle()
    }
    private fun openEditor() {
        compose.onNodeWithTag("nav_library").performClick()
        compose.onNodeWithTag("open_chapter").performClick()
    }
    private fun snapshot(name: String) {
        val destination = File(instrumentation.targetContext.getExternalFilesDir(null), "layout-$name.png")
        val image = checkNotNull(instrumentation.uiAutomation.takeScreenshot())
        try { destination.outputStream().use { assertTrue(image.compress(Bitmap.CompressFormat.PNG, 100, it)) } } finally { image.recycle() }
    }
    private fun inspectToolbar(name: String) {
        compose.waitForIdle()
        val report = JSONObject()
        val cutouts = mutableListOf<android.graphics.Rect>()
        var width = 0
        var height = 0
        var safe = android.graphics.Insets.NONE
        var density = 1f
        scenario.onActivity { activity ->
            val decor = activity.window.decorView
            width = decor.width; height = decor.height
            density = activity.resources.displayMetrics.density
            val insets = checkNotNull(decor.rootWindowInsets)
            safe = insets.getInsets(WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout())
            cutouts += insets.displayCutout?.boundingRects.orEmpty()
            report.put("orientation", activity.resources.configuration.orientation)
            report.put("fontScale", activity.previewFontScale)
            report.put("systemFontScale", activity.resources.configuration.fontScale)
        }
        report.put("widthPx", width).put("heightPx", height).put("density", density)
        report.put("safeInsets", JSONArray(listOf(safe.left, safe.top, safe.right, safe.bottom)))
        report.put("cutoutRects", JSONArray(cutouts.map { JSONArray(listOf(it.left, it.top, it.right, it.bottom)) }))
        val frames = targets.map { id ->
            val bounds = compose.onNodeWithTag(id).assertIsDisplayed().fetchSemanticsNode().boundsInWindow
            assertTrue("$id left safe", bounds.left >= safe.left - 1)
            assertTrue("$id right safe", bounds.right <= width - safe.right + 1)
            assertTrue("$id top safe", bounds.top >= safe.top - 1)
            assertTrue("$id bottom safe", bounds.bottom <= height - safe.bottom + 1)
            assertTrue("$id width >=48dp", bounds.width / density >= 47.9f)
            assertTrue("$id height >=48dp", bounds.height / density >= 47.9f)
            val frame = RectF(bounds.left, bounds.top, bounds.right, bounds.bottom)
            cutouts.forEach { assertFalse("$id intersects camera cutout", RectF.intersects(frame, RectF(it))) }
            report.put(id, JSONArray(listOf(bounds.left, bounds.top, bounds.right, bounds.bottom)))
            bounds
        }
        val gaps = frames.map { it.center.x }.sorted().zipWithNext { a, b -> b - a }
        val average = gaps.average()
        gaps.forEach { assertTrue("Toolbar distributed evenly: $gaps", abs(it - average) <= 2f * density) }
        report.put("centerGapsPx", JSONArray(gaps))
        File(instrumentation.targetContext.getExternalFilesDir(null), "layout-$name.json").writeText(report.toString(2))
        snapshot(name)
    }

    @Test fun portraitAndLandscapeAvoidCameraAndDistributeActions() {
        openEditor()
        inspectToolbar("portrait-100")
        rotate(true)
        inspectToolbar("landscape-100")
        compose.onNodeWithTag("editor_body").assertExists()
    }

    @Test fun activityScopedLargeTextKeepsCameraSafeActions() {
        scenario.close()
        launchWithScale(2f)
        scenario.onActivity { assertEquals(2f, it.previewFontScale, .01f) }
        openEditor()
        inspectToolbar("portrait-200")
        rotate(true)
        inspectToolbar("landscape-200")
    }

    @Test fun crowdedToolbarKeepsMoreAndNamedIconActionsAvailable() {
        openEditor()
        compose.onNodeWithTag("tool_save").assertContentDescriptionEquals("保存")
        compose.onNodeWithText("保存", substring = false).assertDoesNotExist()
        listOf("undo", "redo", "find", "format", "names").forEach { id ->
            compose.onNodeWithTag("more_tools").performClick()
            compose.onNodeWithTag("pin_$id").performScrollTo().performClick()
        }
        compose.onNodeWithTag("tool_names").performScrollTo().assertIsDisplayed()
        compose.onNodeWithTag("more_tools").assertIsDisplayed()
        compose.onNodeWithTag("editor_back").assertIsDisplayed()
        snapshot("crowded-toolbar")
    }
}
