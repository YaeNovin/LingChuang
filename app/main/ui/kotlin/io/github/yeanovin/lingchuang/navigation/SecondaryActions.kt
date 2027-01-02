package io.github.yeanovin.lingchuang

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch

internal data class SecondaryAction(val title: String, val enabled: Boolean = true, val run: () -> Unit)

/** Dismiss before invoking an action so dialogs never stack on an open menu. */
@Composable internal fun MoreActions(tag: String, actions: List<SecondaryAction>, scope: Any? = Unit) {
    var expanded by remember(scope) { mutableStateOf(false) }
    Box {
        IconButton(onClick = { expanded = true }, modifier = Modifier.size(48.dp).testTag(tag).semantics { contentDescription = "更多操作" }) {
            val color = MaterialTheme.colorScheme.onSurfaceVariant
            Canvas(Modifier.size(24.dp)) { for (y in listOf(5f, 12f, 19f)) drawCircle(color, 1.7.dp.toPx(), Offset(size.width / 2, size.height * y / 24)) }
        }
        DropdownMenu(expanded = expanded, onDismissRequest = { expanded = false }) {
            actions.forEach { action -> DropdownMenuItem(text = { Text(action.title) }, enabled = action.enabled, onClick = { expanded = false; action.run() }) }
        }
    }
}

/** Explicit button only: edge gestures must not compete with editing/map gestures. */
@Composable internal fun SectionDrawer(
    title: String, selected: String, entries: List<Pair<String, String>>, scope: Any?, tag: String,
    select: (String) -> Unit, actions: @Composable RowScope.() -> Unit = {},
    content: @Composable ColumnScope.() -> Unit,
) {
    key(scope) {
        val drawer = rememberDrawerState(DrawerValue.Closed)
        val coroutine = rememberCoroutineScope()
        BackHandler(drawer.isOpen) { coroutine.launch { drawer.close() } }
        ModalNavigationDrawer(drawerState = drawer, gesturesEnabled = false, drawerContent = {
            ModalDrawerSheet(Modifier.widthIn(max = 320.dp).fillMaxWidth(.9f)) {
                Column(Modifier.verticalScroll(rememberScrollState()).padding(12.dp).testTag("${tag}_items")) {
                    Text(title, Modifier.padding(16.dp), style = MaterialTheme.typography.titleMedium)
                    entries.forEach { (id, label) -> NavigationDrawerItem(label = { Text(label) }, selected = id == selected, onClick = {
                        coroutine.launch { drawer.close(); select(id) }
                    }) }
                    TextButton(onClick = { coroutine.launch { drawer.close() } }) { Text("关闭菜单") }
                }
            }
        }) {
            Column(Modifier.fillMaxSize()) {
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    TextButton(onClick = { coroutine.launch { drawer.open() } }, modifier = Modifier.testTag(tag)) { Text("$title ▾") }
                    Text(entries.firstOrNull { it.first == selected }?.second.orEmpty(), Modifier.weight(1f), style = MaterialTheme.typography.titleSmall, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    actions()
                }
                content()
            }
        }
    }
}
