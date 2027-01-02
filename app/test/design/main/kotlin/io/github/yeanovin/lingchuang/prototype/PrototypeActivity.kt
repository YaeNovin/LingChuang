// SPDX-License-Identifier: AGPL-3.0-only
package io.github.yeanovin.lingchuang.prototype

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.unit.Density
import kotlinx.coroutines.flow.drop
import androidx.core.view.WindowCompat

class PrototypeActivity : ComponentActivity() {
    var previewFontScale: Float = 1f
        private set
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        previewFontScale = intent.getFloatExtra("prototype_font_scale", 0f).takeIf { it in 1f..2f } ?: resources.configuration.fontScale
        enableEdgeToEdge()
        setContent {
          val baseDensity = LocalDensity.current
          CompositionLocalProvider(LocalDensity provides Density(baseDensity.density, previewFontScale)) {
           FoundationPrototype { dark ->
            WindowCompat.getInsetsController(window, window.decorView).apply {
                isAppearanceLightStatusBars = !dark
                isAppearanceLightNavigationBars = !dark
            }
           }
          }
        }
    }
}

internal val ToolLabels = linkedMapOf(
    "chat" to "对话", "proofread" to "校对", "save" to "保存", "undo" to "撤销", "redo" to "重做",
    "find" to "查找替换", "format" to "排版", "names" to "取名", "statistics" to "统计",
    "references" to "引用", "revisions" to "修订", "attachments" to "附件", "reading" to "阅读模式",
)
internal val DefaultPinned = listOf("chat", "proofread", "save")

@Composable internal fun FoundationPrototype(updateSystemBars: (Boolean) -> Unit) {
    var routes by rememberSaveable { mutableStateOf(listOf("workbench")) }
    var dark by rememberSaveable { mutableStateOf(false) }
    var floatingMode by rememberSaveable { mutableStateOf(false) }
    var overlay by rememberSaveable { mutableStateOf(false) }
    var pinned by rememberSaveable { mutableStateOf(DefaultPinned) }
    val editor = rememberTextFieldState("雾从港口升起。\n\n𠮷与 e\u0301、👨‍👩‍👧‍👦 是排版示例。")
    val chatDraft = rememberTextFieldState()
    var messages by rememberSaveable { mutableStateOf(listOf("示例回复：可以从人物动机与事件后果两个方向整理。")) }
    var saveState by rememberSaveable { mutableStateOf("已保存") }
    var reading by rememberSaveable { mutableStateOf(false) }
    var preview by rememberSaveable { mutableStateOf(false) }
    var worldEditing by rememberSaveable { mutableStateOf(false) }
    var sampleState by rememberSaveable { mutableStateOf("正常") }
    var feedback by rememberSaveable { mutableStateOf("") }
    LaunchedEffect(editor) { snapshotFlow { editor.text.toString() }.drop(1).collect { saveState = "待保存" } }
    val route = routes.last()
    SideEffect { updateSystemBars(dark) }
    val screenState = rememberSaveableStateHolder()
    val focus = LocalFocusManager.current
    val keyboard = LocalSoftwareKeyboardController.current
    val go: (String) -> Unit = { target -> focus.clearFocus(); keyboard?.hide(); routes = routes + target }
    val back: () -> Unit = {
        focus.clearFocus(); keyboard?.hide()
        when {
            preview -> preview = false
            overlay -> overlay = false
            routes.size > 1 -> routes = routes.dropLast(1)
        }
    }
    BackHandler(routes.size > 1 || overlay || preview, onBack = back)
    val send: () -> Unit = {
        if (chatDraft.text.isNotBlank() && chatDraft.composition == null) {
            messages = (messages + "你：${chatDraft.text}" + "本地示例回复：这是交互原型，没有连接模型服务。").takeLast(30)
            chatDraft.edit { replace(0, length, "") }
        }
    }
    PrototypeTheme(dark) {
        Surface(Modifier.fillMaxSize()) {
            Column(Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.systemBars.union(WindowInsets.displayCutout)).imePadding()) {
                val chatPage = route == "chat" || route == "conversations"
                if (chatPage) PageHeader(pageTitle(route), back, actions = {
                    if (route == "conversations") IconButton({ go("chat") }, Modifier.size(48.dp).testTag("new_chat")
                        .semantics { contentDescription = "新建对话" }) { LineIcon("new_chat") }
                })
                Text("灵创 · 交互原型 · 示例资料", Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 4.dp),
                    color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.labelSmall)
                if (route != "editor" && !chatPage) PageHeader(pageTitle(route), if (routes.size > 1) back else null)
                if (sampleState != "正常") StatusExample(sampleState)
                Box(Modifier.weight(1f).fillMaxWidth()) {
                    screenState.SaveableStateProvider(route) { when (route) {
                        "workbench" -> PrototypeList {
                            Text("从一次询问，或一个小工具开始。", style = MaterialTheme.typography.bodyLarge)
                            FilledTonalButton(onClick = { go("conversations") }, modifier = Modifier.fillMaxWidth().testTag("open_conversations")) { Text("对话") }
                            Text("最近会话", style = MaterialTheme.typography.titleMedium)
                            ListItem(headlineContent = { Text("人物动机的讨论") }, supportingContent = { Text("可以从人物动机与事件后果整理…") },
                                trailingContent = { Text("14:00") }, modifier = Modifier.clickable { go("chat") }.testTag("recent_chat"))
                            OutlinedButton(onClick = { go("states") }) { Text("状态样例") }
                        }
                        "conversations" -> PrototypeList {
                            ListItem(headlineContent = { Text("人物动机的讨论") }, supportingContent = { Text("示例会话 · 未附加作品或世界资料") },
                                modifier = Modifier.clickable { go("chat") }.testTag("conversation_row"))
                        }
                        "chat" -> ChatPane(chatDraft, messages, send)
                        "library" -> PrototypeList {
                            Text("作品", style = MaterialTheme.typography.titleLarge)
                            ListItem(headlineContent = { Text("雾港纪事") }, supportingContent = { Text("第二卷 · 章节") })
                            OutlinedButton(onClick = { reading = false; go("editor") }, modifier = Modifier.testTag("open_chapter")) { Text("第10章 首次危机") }
                        }
                        "editor" -> Column(Modifier.fillMaxSize()) {
                            PrototypeToolbar(pinned, { pinned = it }, back, overlay, onTool = { id ->
                                when (id) {
                                    "chat" -> {
                                        focus.clearFocus(); keyboard?.hide()
                                        if (floatingMode) overlay = !overlay else go("chat")
                                    }
                                    "save" -> saveState = if (sampleState == "保存冲突") "保存冲突 · 保留当前修改" else "已保存"
                                    "reading" -> { focus.clearFocus(); keyboard?.hide(); reading = !reading }
                                    "proofread" -> feedback = "校对入口原型：尚未连接校对引擎。"
                                    else -> feedback = "${ToolLabels[id]}：功能位置样例，未执行正文处理。"
                                }
                            })
                            Text(saveState, Modifier.padding(horizontal = 16.dp, vertical = 4.dp).testTag("save_status"),
                                color = if (saveState.startsWith("保存冲突")) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurfaceVariant,
                                style = MaterialTheme.typography.labelMedium)
                            Box(Modifier.weight(1f).fillMaxWidth()) {
                                Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp)) {
                                    Text("第10章 首次危机", style = MaterialTheme.typography.titleLarge)
                                    Text("第二卷 · ${if (reading) "阅读" else "编辑"}", Modifier.padding(vertical = 12.dp), color = MaterialTheme.colorScheme.onSurfaceVariant)
                                    if (reading) {
                                        Text(editor.text.toString(), style = TextStyle(fontSize = 18.sp, lineHeight = 30.sp), modifier = Modifier.testTag("reading_body"))
                                        TextButton(onClick = { preview = true }) { Text("查看关联人物：𠮷") }
                                    } else BasicTextField(state = editor,
                                        modifier = Modifier.fillMaxWidth().heightIn(min = 240.dp).testTag("editor_body"),
                                        textStyle = TextStyle(fontSize = 18.sp, lineHeight = 30.sp, color = MaterialTheme.colorScheme.onSurface))
                                }
                                if (overlay) {
                                    val keyboardVisible = WindowInsets.ime.getBottom(LocalDensity.current) > 0
                                    Surface(Modifier.align(Alignment.BottomCenter).fillMaxWidth().fillMaxHeight(if (keyboardVisible) 1f else .65f)
                                        .padding(8.dp).testTag("chat_overlay"), shape = MaterialTheme.shapes.large, tonalElevation = 4.dp, shadowElevation = 4.dp) {
                                        Column {
                                            PageHeader("对话", { overlay = false }, "收起对话", "collapse")
                                            ChatPane(chatDraft, messages, send, Modifier.weight(1f))
                                        }
                                    }
                                }
                            }
                        }
                        "world" -> PrototypeList {
                            Text("雾港世界 · 主线", style = MaterialTheme.typography.titleLarge)
                            Text("默认浏览正式、可见资料。")
                            OutlinedButton(onClick = { worldEditing = false; go("entity") }, modifier = Modifier.testTag("open_entity")) { Text("人物：𠮷") }
                        }
                        "entity" -> PrototypeList {
                            Text("雾港世界 · 主线 · 正式", color = MaterialTheme.colorScheme.onSurfaceVariant)
                            Text("𠮷", style = MaterialTheme.typography.headlineMedium)
                            if (worldEditing) OutlinedTextField("港口的记录员。", {}, label = { Text("正文位置样例") })
                            else Text("港口的记录员，参与了雾夜事件。")
                            TextButton(onClick = { worldEditing = !worldEditing }, modifier = Modifier.testTag("entity_mode")) { Text(if (worldEditing) "返回阅读" else "编辑资料") }
                            OutlinedButton(onClick = { preview = true }, modifier = Modifier.testTag("open_relation")) { Text("关联：雾夜事件") }
                        }
                        "mine" -> PrototypeList {
                            Text("本机创作空间", style = MaterialTheme.typography.titleLarge)
                            Text("管理偏好与资料，不需要账号。")
                            OutlinedButton(onClick = { go("settings") }, modifier = Modifier.testTag("open_settings")) { Text("设置") }
                        }
                        "settings" -> PrototypeList {
                            listOf("appearance" to "外观", "editing" to "编辑与阅读", "providers" to "供应商", "backup" to "数据与备份", "about" to "关于").forEach { (id, title) ->
                                ListItem(headlineContent = { Text(title) }, modifier = Modifier.clickable { go(id) }.testTag("settings_$id"))
                            }
                        }
                        "appearance" -> PrototypeList {
                            Text("主题", style = MaterialTheme.typography.titleMedium)
                            Row(verticalAlignment = Alignment.CenterVertically) { Switch(dark, { dark = it }, Modifier.testTag("dark_theme")); Text("深色模式") }
                            Text("字体、背景与动态取色的位置归入此页；原型使用系统字体。")
                        }
                        "editing" -> PrototypeList {
                            Text("写作对话显示方式", style = MaterialTheme.typography.titleMedium)
                            SettingChoice("页面", !floatingMode, "chat_mode_page") { floatingMode = false; overlay = false }
                            SettingChoice("浮层", floatingMode, "chat_mode_overlay") { floatingMode = true }
                            Text("默认进入共用对话页；浮层模式下，再点写作页的对话按钮即可收起。")
                            TextButton(onClick = { pinned = DefaultPinned }, modifier = Modifier.testTag("restore_toolbar")) { Text("恢复默认工具栏") }
                        }
                        "providers" -> PrototypeList { Text("OpenAI · Claude · Gemini · DeepSeek · 千问"); Text("连接、协议和模型配置归入此页。原型不保存密钥、不发送网络请求。") }
                        "backup" -> PrototypeList { Text("导出、恢复和存储管理的位置样例；原型不读写工作资料。") }
                        "about" -> PrototypeList { Text("灵创 · 软件信息、源码与许可证入口位置样例。") }
                        "states" -> PrototypeList {
                            listOf("正常", "空内容", "加载中", "离线", "请求失败", "生成中", "已取消", "保存冲突", "目标不可用").forEach { status ->
                                SettingChoice(status, sampleState == status, "state_$status") { sampleState = status }
                            }
                        }
                    } }
                }
                if (routes.size == 1) NavigationBar {
                    listOf("workbench" to "工作台", "library" to "创作", "world" to "世界", "mine" to "我的").forEach { (id, label) ->
                        NavigationBarItem(route == id, { focus.clearFocus(); routes = listOf(id) }, icon = { LineIcon(id) }, label = { Text(label) }, modifier = Modifier.testTag("nav_$id"))
                    }
                }
            }
            if (preview) AlertDialog(onDismissRequest = { preview = false }, title = { Text("雾夜事件") }, text = { Text("雾港世界 · 主线\n来源：原型示例。关闭后回到原资料。") },
                confirmButton = { TextButton(onClick = { preview = false }, modifier = Modifier.testTag("close_preview")) { Text("关闭预览") } })
            if (feedback.isNotBlank()) AlertDialog(onDismissRequest = { feedback = "" }, title = { Text("工具位置样例") }, text = { Text(feedback) }, confirmButton = { TextButton(onClick = { feedback = "" }) { Text("关闭") } })
        }
    }
}

private fun pageTitle(route: String) = mapOf(
    "workbench" to "工作台", "library" to "创作", "world" to "世界", "mine" to "我的", "conversations" to "对话",
    "chat" to "人物动机的讨论", "entity" to "资料", "settings" to "设置", "appearance" to "外观", "editing" to "编辑与阅读",
    "providers" to "供应商", "backup" to "数据与备份", "about" to "关于", "states" to "状态样例",
)[route] ?: "灵创"
