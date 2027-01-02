// SPDX-License-Identifier: AGPL-3.0-only
package io.github.yeanovin.lingchuang.prototype

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp

@Composable internal fun PrototypeList(content: @Composable ColumnScope.() -> Unit) {
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp), content = content)
}

@Composable internal fun PageHeader(
    title: String,
    back: (() -> Unit)?,
    backLabel: String = "返回",
    backIcon: String = "back",
    actions: @Composable RowScope.() -> Unit = {},
) {
    Row(Modifier.fillMaxWidth().heightIn(min = 56.dp).padding(end = 4.dp).testTag("page_header"), verticalAlignment = androidx.compose.ui.Alignment.CenterVertically) {
        if (back != null) IconButton(back, Modifier.size(48.dp).testTag("page_back").semantics { contentDescription = backLabel }) { LineIcon(backIcon) }
        Text(title, Modifier.weight(1f).padding(start = if (back == null) 16.dp else 0.dp, top = 8.dp, bottom = 8.dp).testTag("page_title"),
            style = MaterialTheme.typography.titleMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
        actions()
    }
}

@Composable internal fun SettingChoice(label: String, selected: Boolean, tag: String, select: () -> Unit) {
    OutlinedButton(select, modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp).testTag(tag)) { Text("${if (selected) "已选 · " else ""}$label") }
}

@Composable internal fun StatusExample(state: String) {
    val label = when (state) {
        "空内容" -> "空内容样例：可以新建，不强制先建书。"
        "加载中" -> "加载样例：保留当前页面与返回入口。"
        "离线" -> "离线样例：本地阅读、编辑与保存仍可用。"
        "请求失败" -> "失败样例：保留输入，明确重试，不自动重发。"
        "生成中" -> "生成样例：可停止，返回不等于取消。"
        "已取消" -> "取消样例：保留已生成内容。"
        "保存冲突" -> "冲突样例：保留当前修改，不覆盖新版本。"
        else -> "目标不可用样例：返回原位置，不显示隐藏正文。"
    }
    Surface(color = MaterialTheme.colorScheme.surfaceContainer) {
        Text(label, Modifier.fillMaxWidth().padding(12.dp).testTag("state_banner"), style = MaterialTheme.typography.bodyMedium)
    }
}

@Composable internal fun ChatPane(draft: TextFieldState, messages: List<String>, send: () -> Unit, modifier: Modifier = Modifier) {
    Column(modifier.fillMaxSize().padding(horizontal = 12.dp).testTag("shared_chat")) {
        Text("未附加资料 · 本地交互示例", style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
        LazyColumn(Modifier.weight(1f).fillMaxWidth().testTag("chat_messages"), verticalArrangement = Arrangement.spacedBy(8.dp), contentPadding = PaddingValues(vertical = 8.dp)) {
            itemsIndexed(messages, key = { index, _ -> index }) { _, message ->
                val mine = message.startsWith("你：")
                BoxWithConstraints(Modifier.fillMaxWidth()) {
                  val bubbleWidth = maxWidth * if (mine) .78f else .90f
                  Row(Modifier.fillMaxWidth(), horizontalArrangement = if (mine) Arrangement.End else Arrangement.Start) {
                    Surface(Modifier.widthIn(max = bubbleWidth), shape = MaterialTheme.shapes.medium,
                        color = if (mine) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.surfaceContainerLow,
                        contentColor = if (mine) MaterialTheme.colorScheme.onPrimary else MaterialTheme.colorScheme.onSurface) {
                        Text(message, Modifier.padding(horizontal = 12.dp, vertical = 8.dp), style = MaterialTheme.typography.bodyLarge)
                    }
                  }
                }
            }
        }
        Surface(Modifier.fillMaxWidth().padding(vertical = 8.dp).testTag("chat_composer"),
            shape = RoundedCornerShape(28.dp), color = MaterialTheme.colorScheme.surfaceContainerLow,
            border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant)) {
            Row(Modifier.fillMaxWidth().padding(start = 16.dp, end = 4.dp, top = 4.dp, bottom = 4.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = androidx.compose.ui.Alignment.Bottom) {
                BasicTextField(state = draft,
                    modifier = Modifier.weight(1f).heightIn(min = 48.dp).padding(vertical = 12.dp).testTag("chat_input")
                        .semantics { contentDescription = "输入问题" },
                    textStyle = MaterialTheme.typography.bodyLarge.copy(color = MaterialTheme.colorScheme.onSurface),
                    cursorBrush = androidx.compose.ui.graphics.SolidColor(MaterialTheme.colorScheme.primary),
                    lineLimits = TextFieldLineLimits.MultiLine(maxHeightInLines = 4),
                    decorator = { innerTextField ->
                        Box {
                            if (draft.text.isEmpty()) Text("输入问题…", color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyLarge)
                            innerTextField()
                        }
                    })
                FilledIconButton(send, Modifier.size(48.dp).testTag("chat_send").semantics { contentDescription = "发送" },
                    enabled = draft.text.isNotBlank() && draft.composition == null) { LineIcon("send") }
            }
        }
    }
}

// Deliberately simple original wireframe glyphs, not final artwork.
@Composable internal fun LineIcon(id: String) {
    val color = LocalContentColor.current
    Canvas(Modifier.size(24.dp)) {
        val stroke = 1.8.dp.toPx()
        fun line(x1: Float, y1: Float, x2: Float, y2: Float) = drawLine(color, Offset(size.width * x1, size.height * y1), Offset(size.width * x2, size.height * y2), stroke)
        when (id) {
            "back", "undo", "redo", "previous", "next" -> {
                val flip = id == "redo" || id == "next"
                fun x(v: Float) = if (flip) 1f - v else v
                line(x(.65f), .2f, x(.35f), .5f); line(x(.35f), .5f, x(.65f), .8f)
            }
            "more" -> listOf(.2f, .5f, .8f).forEach { drawCircle(color, stroke, Offset(size.width * it, size.height * .5f)) }
            "chat" -> {
                drawRoundRect(color, Offset(size.width * .1f, size.height * .15f), Size(size.width * .8f, size.height * .6f), style = Stroke(stroke))
                line(.3f, .75f, .25f, .93f); line(.25f, .93f, .5f, .75f)
            }
            "new_chat" -> {
                drawRoundRect(color, Offset(size.width * .1f, size.height * .15f), Size(size.width * .8f, size.height * .6f), style = Stroke(stroke))
                line(.3f, .75f, .25f, .93f); line(.25f, .93f, .5f, .75f)
                line(.5f, .28f, .5f, .62f); line(.33f, .45f, .67f, .45f)
            }
            "proofread" -> { drawCircle(color, size.width * .36f, center, style = Stroke(stroke)); line(.28f, .5f, .44f, .67f); line(.44f, .67f, .73f, .34f) }
            "save" -> {
                drawRect(color, Offset(size.width * .15f, size.height * .1f), Size(size.width * .7f, size.height * .8f), style = Stroke(stroke))
                drawRect(color, Offset(size.width * .3f, size.height * .1f), Size(size.width * .4f, size.height * .28f), style = Stroke(stroke))
                drawRect(color, Offset(size.width * .3f, size.height * .58f), Size(size.width * .4f, size.height * .32f), style = Stroke(stroke))
            }
            "send" -> { line(.12f, .15f, .9f, .5f); line(.9f, .5f, .12f, .85f); line(.12f, .85f, .26f, .5f); line(.26f, .5f, .12f, .15f); line(.26f, .5f, .9f, .5f) }
            "collapse" -> { line(.2f, .35f, .5f, .65f); line(.5f, .65f, .8f, .35f) }
            "pin" -> { line(.3f, .15f, .7f, .15f); line(.4f, .15f, .35f, .5f); line(.6f, .15f, .65f, .5f); line(.25f, .55f, .75f, .55f); line(.5f, .55f, .5f, .92f) }
            "unpin" -> { line(.2f, .65f, .2f, .9f); line(.2f, .9f, .8f, .9f); line(.8f, .9f, .8f, .65f); line(.5f, .1f, .5f, .65f); line(.3f, .45f, .5f, .65f); line(.5f, .65f, .7f, .45f) }
            "world" -> { drawCircle(color, size.width * .4f, center, style = Stroke(stroke)); line(.1f, .5f, .9f, .5f); line(.5f, .1f, .5f, .9f) }
            "mine" -> { drawCircle(color, size.width * .18f, Offset(size.width * .5f, size.height * .28f), style = Stroke(stroke)); drawArc(color, 180f, 180f, false, Offset(size.width * .15f, size.height * .56f), Size(size.width * .7f, size.height * .65f), style = Stroke(stroke)) }
            "workbench" -> { for (x in listOf(.12f, .56f)) for (y in listOf(.12f, .56f)) drawRect(color, Offset(size.width * x, size.height * y), Size(size.width * .31f, size.height * .31f), style = Stroke(stroke)) }
            else -> { drawRect(color, Offset(size.width * .2f, size.height * .1f), Size(size.width * .6f, size.height * .8f), style = Stroke(stroke)); line(.32f, .35f, .68f, .35f); line(.32f, .55f, .68f, .55f) }
        }
    }
}
