// SPDX-License-Identifier: AGPL-3.0-only
package io.github.yeanovin.lingchuang.prototype

import androidx.compose.foundation.gestures.detectDragGesturesAfterLongPress
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp

@Composable internal fun PrototypeToolbar(pinned: List<String>, updatePinned: (List<String>) -> Unit, back: () -> Unit, overlay: Boolean, onTool: (String) -> Unit) {
    var moreOpen by rememberSaveable { mutableStateOf(false) }
    var organize by rememberSaveable { mutableStateOf(false) }
    var dragged by remember { mutableStateOf<String?>(null) }
    var pointer by remember { mutableStateOf(Offset.Zero) }
    var toolbarBounds by remember { mutableStateOf(Rect.Zero) }
    var moreBounds by remember { mutableStateOf(Rect.Zero) }
    val bounds = remember { mutableStateMapOf<String, Rect>() }
    val currentPinned by rememberUpdatedState(pinned)
    val currentUpdate by rememberUpdatedState(updatePinned)
    val currentRtl by rememberUpdatedState(LocalLayoutDirection.current == LayoutDirection.Rtl)
    val move: (String, Int) -> Unit = { id, delta ->
        val from = pinned.indexOf(id)
        if (from >= 0) {
            val target = (from + delta).coerceIn(0, pinned.lastIndex)
            updatePinned(pinned.toMutableList().apply { removeAt(from); add(target, id) })
        }
    }
    fun dragModifier(id: String, source: String): Modifier = Modifier.onGloballyPositioned { bounds["$source:$id"] = it.boundsInRoot() }
        .pointerInput(id, source) {
            detectDragGesturesAfterLongPress(
                onDragStart = { local -> dragged = id; pointer = (bounds["$source:$id"]?.topLeft ?: Offset.Zero) + local },
                onDrag = { change, amount -> pointer += amount; change.consume() },
                onDragCancel = { dragged = null },
                onDragEnd = {
                    val available = currentPinned.filterNot { it == id }.toMutableList()
                    when {
                        moreBounds.contains(pointer) -> currentUpdate(available)
                        toolbarBounds.contains(pointer) -> {
                            val insertion = available.indexOfFirst {
                                bounds["bar:$it"]?.center?.x?.let { x -> if (currentRtl) x < pointer.x else x > pointer.x } ?: true
                            }.let { if (it < 0) available.size else it }
                            available.add(insertion, id); currentUpdate(available); moreOpen = false
                        }
                    }
                    dragged = null
                },
            )
        }
    androidx.activity.compose.BackHandler(moreOpen) { moreOpen = false }
    Column {
        Row(Modifier.fillMaxWidth().heightIn(min = 56.dp), verticalAlignment = Alignment.CenterVertically) {
            IconButton(back, Modifier.size(48.dp).testTag("editor_back").semantics { contentDescription = "返回章节列表" }) { LineIcon("back") }
            BoxWithConstraints(Modifier.weight(1f).onGloballyPositioned { toolbarBounds = it.boundsInRoot() }.testTag("pinned_tools")) {
              Row(Modifier.horizontalScroll(rememberScrollState()).widthIn(min = maxWidth),
                  horizontalArrangement = Arrangement.SpaceEvenly, verticalAlignment = Alignment.CenterVertically) {
                pinned.forEach { id ->
                    val label = ToolLabels.getValue(id)
                    val modifier = Modifier.testTag("tool_$id").then(dragModifier(id, "bar")).semantics {
                        contentDescription = label
                        stateDescription = if (id == "chat" && overlay) "已展开，再次点击收起" else "工具栏快捷操作"
                        customActions = listOf(
                            CustomAccessibilityAction("前移") { move(id, -1); true },
                            CustomAccessibilityAction("后移") { move(id, 1); true },
                            CustomAccessibilityAction("放入更多工具") { updatePinned(pinned - id); true },
                        )
                    }
                    IconButton({ onTool(id) }, modifier.size(48.dp)) { LineIcon(id) }
                }
              }
            }
            IconButton({ moreOpen = !moreOpen }, Modifier.size(48.dp).onGloballyPositioned { moreBounds = it.boundsInRoot() }.testTag("more_tools")
                .semantics { contentDescription = "更多工具"; stateDescription = if (dragged != null) "拖到这里放回菜单" else if (moreOpen) "已展开" else "已收起" }) { LineIcon("more") }
        }
        if (dragged != null) Text("正在移动${ToolLabels[dragged]}：放到工具栏排序，或放到更多入口收纳。", Modifier.padding(horizontal = 12.dp), style = MaterialTheme.typography.labelSmall)
        if (moreOpen) Surface(color = MaterialTheme.colorScheme.surfaceContainer) {
            Column(Modifier.fillMaxWidth().heightIn(max = 320.dp).verticalScroll(rememberScrollState()).padding(8.dp).testTag("tools_menu")) {
                Text("更多工具", style = MaterialTheme.typography.titleMedium)
                TextButton({ organize = !organize }, Modifier.testTag("organize_tools")) { Text(if (organize) "结束整理" else "整理工具栏") }
                if (organize) pinned.forEach { id ->
                    Column(Modifier.fillMaxWidth().padding(vertical = 4.dp)) {
                        Text(ToolLabels.getValue(id))
                        FlowRow(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                            IconButton({ move(id, -1) }, Modifier.size(48.dp).testTag("move_left_$id").semantics { contentDescription = "前移${ToolLabels[id]}" }) { LineIcon("previous") }
                            IconButton({ move(id, 1) }, Modifier.size(48.dp).testTag("move_right_$id").semantics { contentDescription = "后移${ToolLabels[id]}" }) { LineIcon("next") }
                            IconButton({ updatePinned(pinned - id) }, Modifier.size(48.dp).testTag("unpin_$id").semantics { contentDescription = "将${ToolLabels[id]}放入更多" }) { LineIcon("unpin") }
                        }
                    }
                }
                ToolLabels.filterKeys { it !in pinned }.forEach { (id, label) ->
                    Column(Modifier.fillMaxWidth().then(dragModifier(id, "menu")).testTag("menu_tool_$id")) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            TextButton({ moreOpen = false; onTool(id) }, Modifier.weight(1f).heightIn(min = 48.dp)) { Text(label) }
                            IconButton({ updatePinned((pinned + id).distinct()); moreOpen = false }, Modifier.size(48.dp).testTag("pin_$id").semantics { contentDescription = "将${label}固定到工具栏" }) { LineIcon("pin") }
                        }
                    }
                }
            }
        }
    }
}
