package io.github.yeanovin.lingchuang

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.collectAsStateWithLifecycle

@OptIn(ExperimentalMaterial3Api::class)
@Composable fun AppShell(vm: AppViewModel) {
    val state by vm.state.collectAsStateWithLifecycle()
    val world by vm.world.state.collectAsStateWithLifecycle()
    val dark = state.theme == "dark" || state.theme == "system" && isSystemInDarkTheme()
    val colors = if (dark) darkColorScheme() else lightColorScheme()
    val lifecycle = LocalLifecycleOwner.current
    DisposableEffect(lifecycle) {
        val observer = LifecycleEventObserver { _, event -> if (event == Lifecycle.Event.ON_STOP) vm.saveNow() }
        lifecycle.lifecycle.addObserver(observer)
        onDispose { lifecycle.lifecycle.removeObserver(observer) }
    }
    val nested = state.providerPage || state.document != null || state.scopeId != null || state.conversationId != null
    BackHandler(nested) { vm.back() }
    MaterialTheme(colorScheme = colors) {
        Scaffold(
            topBar = { TopAppBar(title = { Text(if (state.providerPage) "供应商设置" else if (state.document != null) state.draftTitle else if (state.tab == 1 && world.entity != null) world.entity!!.title else if (state.scopeId != null) state.scopeTitle else listOf("创作", "世界", "对话", "设置")[state.tab]) }, navigationIcon = { if (nested) TextButton(onClick = vm::back) { Text("返回") } }) },
            bottomBar = {
                if (!state.providerPage && state.document == null && state.conversationId == null && !(state.tab == 1 && world.entity != null)) NavigationBar {
                    listOf(Triple(2, "对话", R.drawable.nav_chat), Triple(0, "创作", R.drawable.nav_library), Triple(1, "世界", R.drawable.nav_world), Triple(3, "设置", R.drawable.nav_settings)).forEach { (index, label, icon) -> NavigationBarItem(selected = state.tab == index, onClick = { vm.navigate(index) }, icon = { Icon(painterResource(icon), contentDescription = label, modifier = Modifier.size(24.dp)) }, label = { Text(label) }) }
                }
            },
        ) { padding ->
            Column(Modifier.fillMaxSize().padding(padding).imePadding()) {
                state.error?.let { message ->
                    Surface(color = MaterialTheme.colorScheme.errorContainer) { Row(Modifier.fillMaxWidth().padding(12.dp)) { Text(message, Modifier.weight(1f)); TextButton(onClick = vm::dismissError) { Text("关闭") } } }
                }
                if (!state.ready) { LinearProgressIndicator(Modifier.fillMaxWidth()); Text("正在打开本地资料…", Modifier.padding(24.dp)) }
                else if (state.providerPage) ProvidersScreen(state, vm)
                else if (state.document != null) EditorScreen(state, vm)
                else when (state.tab) {
                    0 -> LibraryScreen(state, vm)
                    1 -> if (state.scopeId == null) LibraryScreen(state, vm) else WorldScreen(state, vm)
                    2 -> ChatScreen(state, vm)
                    else -> SettingsScreen(state, vm)
                }
            }
        }
    }
}

@Composable fun NameDialog(title: String, onDismiss: () -> Unit, onConfirm: (String) -> Unit) {
    var value by remember { mutableStateOf("") }
    AlertDialog(onDismissRequest = onDismiss, title = { Text(title) }, text = { OutlinedTextField(value = value, onValueChange = { value = it }, label = { Text("名称") }, singleLine = true) }, confirmButton = { TextButton(onClick = { onConfirm(value); onDismiss() }, enabled = value.isNotBlank() && UnicodeText.isWellFormed(value)) { Text("创建") } }, dismissButton = { TextButton(onClick = onDismiss) { Text("取消") } })
}
