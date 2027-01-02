package io.github.yeanovin.lingchuang

import android.view.inputmethod.InputMethodManager
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.v2.createEmptyComposeRule
import androidx.lifecycle.ViewModelProvider
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.runner.lifecycle.ActivityLifecycleMonitorRegistry
import androidx.test.runner.lifecycle.Stage
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test

class WorldUiDeviceTest {
    @get:Rule val compose = createEmptyComposeRule()
    private val instrument get() = InstrumentationRegistry.getInstrumentation()
    private val context get() = instrument.targetContext
    private fun activity(): MainActivity = ActivityLifecycleMonitorRegistry.getInstance().getActivitiesInStage(Stage.RESUMED).filterIsInstance<MainActivity>().single()
    private fun hideKeyboard() = compose.runOnIdle { val a = activity(); a.getSystemService(InputMethodManager::class.java).hideSoftInputFromWindow(a.window.decorView.windowToken, 0) }

    @Test fun worldPagesSaveFilterRelationsEventAndUnsavedChanges() {
        instrument.uiAutomation.executeShellCommand("am start -W -n ${context.packageName}/io.github.yeanovin.lingchuang.MainActivity").use { descriptor ->
            android.os.ParcelFileDescriptor.AutoCloseInputStream(descriptor).bufferedReader().use { check("Error:" !in it.readText()) }
        }
        val app = context.applicationContext as FoundationApplication
        lateinit var vm: AppViewModel
        compose.runOnIdle { vm = ViewModelProvider(activity())[AppViewModel::class.java]; vm.navigate(1) }
        compose.waitUntil(15000) { compose.onAllNodesWithText("新建世界").fetchSemanticsNodes().isNotEmpty() }
        val title = "页面验收${System.currentTimeMillis()}"
        compose.onNodeWithText("新建世界").performClick()
        compose.onNode(hasSetTextAction() and hasAnyAncestor(isDialog())).performTextInput(title)
        compose.onNodeWithText("创建").performClick()
        compose.waitUntil(15000) { compose.onAllNodesWithText("新建资料").fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithTag("world_sections").performClick()
        compose.onNodeWithText("回收站", substring = false).assertIsDisplayed()
        instrument.sendKeyDownUpSync(android.view.KeyEvent.KEYCODE_BACK)
        compose.onNodeWithText("新建资料").assertIsDisplayed()
        assertNotNull(vm.state.value.scopeId)
        compose.onNodeWithText("新建资料").performClick()
        compose.onNode(hasSetTextAction() and hasAnyAncestor(isDialog())).performTextInput("原始角色𠮷")
        compose.onNodeWithText("创建").performClick()
        compose.waitUntil(15000) { compose.onAllNodesWithTag("world_title").fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithTag("world_title").performTextReplacement("已保存角色𠮷")
        compose.onNodeWithTag("world_aliases").performScrollTo().performTextInput("长安𠮷\ncafe\u0301")
        hideKeyboard()
        compose.onNodeWithTag("world_editor").performScrollToNode(hasText("正式", substring = false))
        compose.onNodeWithText("正式", substring = false).performClick()
        compose.onNodeWithTag("world_editor").performScrollToNode(hasTestTag("world_body"))
        compose.onNodeWithTag("world_body").performTextInput("原文𠮷 e\u0301 👨‍👩‍👧‍👦")
        hideKeyboard()
        compose.onNodeWithTag("world_editor").performScrollToNode(hasTestTag("world_save"))
        compose.onNodeWithTag("world_save").performClick()
        compose.waitUntil(15000) { vm.world.state.value.entity?.let { it.title == "已保存角色𠮷" && it.body.contains("👨‍👩‍👧‍👦") && it.canonStatus == "approved" } == true }
        val entity = checkNotNull(vm.world.state.value.entity)
        assertEquals("cafe\u0301", app.core.entity(entity.id).aliases.last())
        compose.onNodeWithTag("world_editor").performScrollToNode(hasTestTag("world_title"))
        compose.onNodeWithTag("world_title").performTextReplacement("不应被保存")
        hideKeyboard()
        compose.onNodeWithTag("world_editor").performScrollToNode(hasTestTag("world_entity_more"))
        compose.onNodeWithTag("world_entity_more").performClick()
        compose.onNodeWithText("关系与反向引用").assertIsNotEnabled()
        instrument.sendKeyDownUpSync(android.view.KeyEvent.KEYCODE_BACK)
        compose.onNodeWithTag("world_save").assertIsDisplayed()
        compose.onNodeWithText("返回").performClick()
        compose.onNodeWithText("继续编辑").assertExists().performClick()
        compose.onNodeWithText("返回").performClick()
        compose.onNodeWithText("放弃并返回").performClick()
        compose.waitUntil(15000) { vm.world.state.value.entity == null && !vm.world.state.value.loading }
        assertEquals("已保存角色𠮷", app.core.entity(entity.id).title)
        compose.onNodeWithTag("world_query").performTextInput("长安𠮷")
        compose.waitUntil(15000) { compose.onAllNodesWithText("已保存角色𠮷", substring = false).fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithText("已保存角色𠮷", substring = false).performClick()
        compose.waitUntil(15000) { vm.world.state.value.entity?.id == entity.id }
        val organization = app.core.createEntity(entity.worldId, "organization", "验收组织").let { app.core.saveEntity(it.copy(canonStatus = "approved")) }
        val type = app.core.relationTypes(entity.worldId).first()
        app.core.createRelation(entity.id, organization.id, type.id, "", "真机关系来源")
        compose.runOnIdle { vm.world.reloadDetails() }
        compose.waitUntil(15000) { vm.world.state.value.relations.isNotEmpty() }
        compose.onNodeWithTag("world_editor").performScrollToNode(hasTestTag("world_entity_more"))
        compose.onNodeWithTag("world_entity_more").performClick()
        compose.onNodeWithText("关系与反向引用").performClick()
        compose.onNodeWithText("真机关系来源").assertExists()
        compose.onNodeWithText("关闭", substring = false).performClick()
        compose.onNodeWithText("返回").performClick()
        val event = app.core.createEntity(entity.worldId, "event", "约略事件").let { app.core.saveEntity(it.copy(canonStatus = "approved")) }
        app.core.saveWorldEvent(app.core.worldEvent(event.id).copy(precision = "approximate", dateLabel = "约在星历三百年", chronology = 300, participants = listOf(entity.id)), event.revision)
        compose.onNodeWithTag("world_sections").performClick()
        compose.onNodeWithText("事件列表", substring = false).performClick()
        compose.waitUntil(15000) { compose.onAllNodesWithText("约略事件", substring = false).fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithText("约略事件", substring = false).performClick()
        compose.waitUntil(15000) { vm.world.state.value.entity?.id == event.id }
        compose.onNodeWithTag("world_editor").performScrollToNode(hasTestTag("world_entity_more"))
        compose.onNodeWithTag("world_entity_more").performClick()
        compose.onNodeWithText("事件时间与参与者").performClick()
        compose.onNodeWithText("约在星历三百年", substring = false).assertExists()
        compose.onNodeWithText("取消", substring = false).performClick()
        compose.runOnIdle { vm.world.closeEntity(); vm.navigate(1) }
        assertTrue(app.core.worlds().any { it.id == entity.worldId })
    }
}
