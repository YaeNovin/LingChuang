// SPDX-License-Identifier: AGPL-3.0-only
package io.github.yeanovin.lingchuang.prototype

import android.graphics.Bitmap
import android.view.WindowInsets
import android.view.inputmethod.InputMethodManager
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.v2.createEmptyComposeRule
import androidx.test.platform.app.InstrumentationRegistry
import androidx.core.view.WindowCompat
import org.junit.After
import org.junit.Assert.*
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import java.io.File

class UiFoundationAvdTest {
    @get:Rule val compose = createEmptyComposeRule()
    private lateinit var scenario: PrototypeTestHost
    private val instrumentation get() = InstrumentationRegistry.getInstrumentation()

    @Before fun launch() {
        val previewScale = InstrumentationRegistry.getArguments().getString("prototype_font_scale")?.toFloatOrNull() ?: 0f
        scenario = PrototypeTestHost().also { it.launch(previewScale) }
        compose.onNodeWithTag("nav_workbench").assertIsDisplayed()
    }
    @After fun close() { scenario.close() }
    private fun openEditor() {
        compose.onNodeWithTag("nav_library").performClick()
        compose.onNodeWithTag("open_chapter").performClick()
        compose.onNodeWithTag("editor_body").assertIsDisplayed()
    }
    private fun hideKeyboard() {
        scenario.onActivity { it.getSystemService(InputMethodManager::class.java).hideSoftInputFromWindow(it.window.decorView.windowToken, 0) }
        compose.waitForIdle()
    }
    private fun screenshot(name: String) {
        compose.waitForIdle()
        val image = checkNotNull(instrumentation.uiAutomation.takeScreenshot())
        val destination = File(instrumentation.targetContext.getExternalFilesDir(null), "$name.png")
        destination.outputStream().use { assertTrue(image.compress(Bitmap.CompressFormat.PNG, 100, it)) }
        image.recycle()
    }
    private fun drag(sourceTag: String, targetTag: String, xOffset: Float = 0f) {
        val source = compose.onNodeWithTag(sourceTag).fetchSemanticsNode().boundsInRoot
        val target = compose.onNodeWithTag(targetTag).fetchSemanticsNode().boundsInRoot
        compose.onNodeWithTag(sourceTag).performTouchInput {
            down(center)
            advanceEventTime(650)
            moveTo(Offset(target.center.x - source.left + xOffset, target.center.y - source.top), delayMillis = 700)
            up()
        }
        compose.waitForIdle()
    }
    private fun checkChatHeader(withNewChat: Boolean) {
        val back = compose.onNodeWithTag("page_back").assertIsDisplayed().fetchSemanticsNode().boundsInRoot
        val title = compose.onNodeWithTag("page_title").assertIsDisplayed().fetchSemanticsNode().boundsInRoot
        assertTrue("Title follows back button", title.left >= back.right - 1f)
        assertTrue("Title shares back button row", title.center.y in back.top..back.bottom)
        if (withNewChat) {
            val action = compose.onNodeWithTag("new_chat").assertIsDisplayed().assertContentDescriptionEquals("新建对话").fetchSemanticsNode().boundsInRoot
            assertTrue("New chat follows title", action.left >= title.right - 1f)
            assertEquals("Header actions align", back.center.y, action.center.y, 1f)
        }
    }
    private fun checkIntegratedComposer() {
        val container = compose.onNodeWithTag("chat_composer").assertIsDisplayed().fetchSemanticsNode().boundsInRoot
        val input = compose.onNodeWithTag("chat_input").assertIsDisplayed().fetchSemanticsNode().boundsInRoot
        val send = compose.onNodeWithTag("chat_send").assertIsDisplayed().assertContentDescriptionEquals("发送").fetchSemanticsNode().boundsInRoot
        assertTrue("Input and send are inside one container", container.contains(input.topLeft) && container.contains(send.center))
        assertTrue("Send fits inside input area", send.right <= container.right && send.bottom <= container.bottom)
        assertTrue("Text does not overlap send", input.right <= send.left)
        val density = instrumentation.targetContext.resources.displayMetrics.density
        assertTrue("Send keeps 48dp target", send.width / density >= 47.9f && send.height / density >= 47.9f)
    }

    @Test fun independentChatAndSettingsHavePredictableBackPaths() {
        screenshot("01-workbench")
        compose.onNodeWithTag("open_conversations").performClick()
        checkChatHeader(withNewChat = true)
        screenshot("11-conversations-header")
        compose.onNodeWithTag("new_chat").performClick()
        checkChatHeader(withNewChat = false)
        checkIntegratedComposer()
        compose.onNodeWithTag("chat_send").assertIsNotEnabled()
        compose.onNodeWithTag("chat_input").performTextInput("  ")
        compose.onNodeWithTag("chat_send").assertIsNotEnabled()
        compose.onNodeWithTag("chat_input").performTextClearance()
        compose.onNodeWithTag("shared_chat").assertIsDisplayed()
        compose.onNodeWithText("未附加资料 · 本地交互示例").assertIsDisplayed()
        compose.onNodeWithTag("chat_input").performTextInput("独立询问𠮷")
        compose.onNodeWithTag("chat_send").performClick()
        hideKeyboard()
        checkIntegratedComposer()
        screenshot("12-chat-composer")
        compose.onNodeWithTag("chat_messages").performScrollToNode(hasText("你：独立询问𠮷"))
        compose.onNodeWithText("你：独立询问𠮷").assertExists()
        compose.onNodeWithTag("page_back").performClick()
        compose.onNodeWithTag("conversation_row").assertExists()
        compose.onNodeWithTag("page_back").performClick()
        compose.onNodeWithTag("nav_mine").performClick()
        compose.onNodeWithTag("open_settings").performClick()
        compose.onNodeWithTag("settings_appearance").assertIsDisplayed()
        compose.onNodeWithTag("settings_editing").assertIsDisplayed()
        compose.onNodeWithTag("settings_providers").assertIsDisplayed()
        compose.onNodeWithTag("settings_backup").assertIsDisplayed()
        compose.onNodeWithTag("settings_about").assertExists()
        screenshot("02-settings")
    }

    @Test fun editorStartsWithoutImeAndSharesChatDraftAcrossPageAndOverlay() {
        openEditor()
        scenario.onActivity { assertFalse(it.window.decorView.rootWindowInsets.isVisible(WindowInsets.Type.ime())) }
        val text = "原型正文𠮷 e\u0301 👨‍👩‍👧‍👦"
        compose.onNodeWithTag("editor_body").performTextReplacement(text)
        compose.onNodeWithTag("tool_chat").performClick()
        compose.onNodeWithTag("chat_input").performTextInput("保留草稿")
        screenshot("03-chat-page")
        compose.onNodeWithTag("page_back").performClick()
        compose.onNodeWithTag("editor_body").assertTextEquals(text)
        compose.onNodeWithTag("tool_save").performClick()
        compose.onNodeWithTag("save_status").assertTextEquals("已保存")
        compose.onNodeWithTag("editor_back").performClick()
        compose.onNodeWithTag("nav_mine").performClick()
        compose.onNodeWithTag("open_settings").performClick()
        compose.onNodeWithTag("settings_editing").performClick()
        compose.onNodeWithTag("chat_mode_overlay").performClick()
        compose.onNodeWithTag("page_back").performClick()
        compose.onNodeWithTag("page_back").performClick()
        openEditor()
        compose.onNodeWithTag("tool_chat").performTouchInput { click() }
        compose.onNodeWithTag("chat_overlay").assertIsDisplayed()
        compose.onNodeWithTag("chat_input").assertTextContains("保留草稿")
        screenshot("04-chat-overlay")
        compose.onNodeWithTag("chat_input").performClick()
        compose.onNodeWithTag("tool_chat").performTouchInput { click() }
        compose.onNodeWithTag("chat_overlay").assertDoesNotExist()
        compose.onNodeWithTag("editor_body").assertTextEquals(text)
        scenario.recreate()
        compose.onNodeWithTag("editor_body").assertTextEquals(text)
        compose.onNodeWithTag("tool_chat").performClick()
        compose.onNodeWithTag("chat_overlay").assertExists()
    }

    @Test fun longPressReordersAndMovesToolsIntoAndOutOfMore() {
        openEditor()
        drag("tool_chat", "tool_proofread", 8f)
        assertTrue(compose.onNodeWithTag("tool_proofread").fetchSemanticsNode().boundsInRoot.left < compose.onNodeWithTag("tool_chat").fetchSemanticsNode().boundsInRoot.left)
        drag("tool_proofread", "more_tools")
        compose.onNodeWithTag("tool_proofread").assertDoesNotExist()
        compose.onNodeWithTag("more_tools").assertIsDisplayed().performClick()
        compose.onNodeWithTag("menu_tool_proofread").assertIsDisplayed()
        drag("menu_tool_proofread", "tool_chat", -8f)
        compose.onNodeWithTag("tool_proofread").assertIsDisplayed()
        compose.onNodeWithTag("more_tools").assertIsDisplayed()
        screenshot("05-toolbar-drag")
        scenario.recreate()
        compose.onNodeWithTag("tool_proofread").assertIsDisplayed()
    }

    @Test fun nonDragAlternativesAndCancelledDragPreserveTools() {
        openEditor()
        compose.onNodeWithTag("tool_chat").performTouchInput {
            down(center); advanceEventTime(650); moveBy(Offset(0f, 180f)); cancel()
        }
        compose.onNodeWithTag("tool_chat").assertExists()
        compose.onNodeWithTag("more_tools").performClick()
        compose.onNodeWithTag("organize_tools").performClick()
        compose.onNodeWithTag("unpin_chat").performScrollTo().performClick()
        compose.onNodeWithTag("tool_chat").assertDoesNotExist()
        compose.onNodeWithTag("pin_chat").performScrollTo().performClick()
        compose.onNodeWithTag("tool_chat").assertIsDisplayed()
    }

    @Test fun worldDefaultsToReadingAndPreviewReturnsToSameEntity() {
        compose.onNodeWithTag("nav_world").performClick()
        compose.onNodeWithTag("open_entity").performClick()
        compose.onNodeWithTag("entity_mode").assertTextEquals("编辑资料")
        compose.onNodeWithTag("open_relation").performClick()
        compose.onNodeWithTag("close_preview").performClick()
        compose.onNodeWithTag("open_relation").assertExists()
        compose.onNodeWithTag("entity_mode").assertTextEquals("编辑资料")
        screenshot("06-world-reading")
    }

    @Test fun offlineLeavesLocalWritingAvailableAndConflictKeepsDraft() {
        compose.onNodeWithText("状态样例").performScrollTo().performClick()
        compose.onNodeWithTag("state_离线").performScrollTo().performClick()
        compose.onNodeWithTag("page_back").performClick()
        openEditor()
        compose.onNodeWithTag("editor_body").performTextReplacement("离线修改")
        compose.onNodeWithTag("tool_save").performClick()
        compose.onNodeWithTag("save_status").assertTextEquals("已保存")
        compose.onNodeWithTag("editor_body").assertTextEquals("离线修改")
        screenshot("07-offline-editor")
        compose.onNodeWithTag("editor_back").performClick()
        compose.onNodeWithTag("nav_workbench").performClick()
        compose.onNodeWithText("状态样例").performScrollTo().performClick()
        screenshot("10-conflict-picker")
        compose.onNodeWithTag("state_保存冲突").performScrollTo().performClick()
        compose.onNodeWithTag("page_back").performClick()
        openEditor()
        compose.onNodeWithTag("tool_save").performClick()
        compose.onNodeWithTag("save_status").assertTextEquals("保存冲突 · 保留当前修改")
        compose.onNodeWithTag("editor_body").assertTextEquals("离线修改")
        screenshot("09-conflict-editor")
    }

    @Test fun scaledTextAndDarkThemeKeepToolbarTargetsReachable() {
        compose.onNodeWithTag("nav_mine").performClick()
        compose.onNodeWithTag("open_settings").performClick()
        compose.onNodeWithTag("settings_appearance").performClick()
        compose.onNodeWithTag("dark_theme").performClick()
        compose.waitForIdle()
        scenario.onActivity {
            val controller = WindowCompat.getInsetsController(it.window, it.window.decorView)
            assertFalse(controller.isAppearanceLightStatusBars)
            assertFalse(controller.isAppearanceLightNavigationBars)
        }
        compose.onNodeWithTag("page_back").performClick()
        compose.onNodeWithTag("page_back").performClick()
        openEditor()
        val density = instrumentation.targetContext.resources.displayMetrics.density
        listOf("tool_chat", "tool_proofread", "tool_save", "more_tools", "editor_back").forEach { tag ->
            val node = compose.onNodeWithTag(tag).assertIsDisplayed().fetchSemanticsNode()
            assertTrue("$tag width", node.boundsInRoot.width / density >= 47.9f)
            assertTrue("$tag height", node.boundsInRoot.height / density >= 47.9f)
        }
        screenshot("08-dark-editor")
        compose.onNodeWithTag("tool_chat").performClick()
        checkChatHeader(withNewChat = false)
        checkIntegratedComposer()
        screenshot("13-dark-chat")
    }
}
