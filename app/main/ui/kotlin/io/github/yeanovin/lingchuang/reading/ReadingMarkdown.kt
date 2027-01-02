package io.github.yeanovin.lingchuang

import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.platform.UriHandler
import com.mikepenz.markdown.m3.Markdown
import io.github.yeanovin.lingchuang.bridge.readingProjection
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.intellij.markdown.flavours.gfm.GFMFlavourDescriptor
import org.json.JSONObject
import java.net.URI

/** Display only. Persisted references and source offsets always come from Rust. */
@Composable internal fun ReadingMarkdown(source: String, footnotes: Boolean = false) {
    var projection by remember(source, footnotes) { mutableStateOf<JSONObject?>(null) }
    var failed by remember(source, footnotes) { mutableStateOf(false) }
    var destination by remember(source) { mutableStateOf<String?>(null) }
    val systemHandler = LocalUriHandler.current
    LaunchedEffect(source, footnotes) {
        try {
            UnicodeText.requireValid(source)
            projection = withContext(Dispatchers.Default) { JSONObject(readingProjection(source, footnotes)) }
        } catch (cancelled: kotlinx.coroutines.CancellationException) { throw cancelled }
        catch (_: Exception) { failed = true }
    }
    val data = projection
    // Extension fallback keeps source/visible mapping exact; styled footnote navigation is L02/L04.
    if (data == null) Text(if (failed) source else "正在准备阅读内容…")
    else {
        val segments = data.getJSONArray("segments")
        val fallback = remember(data, footnotes) {
            footnotes || (0 until segments.length()).any {
                val segment = segments.getJSONObject(it)
                val kind = segment.getString("kind")
                kind == "raw_html_literal" || kind == "image_blocked" ||
                    (kind == "link" && externalReadingUrl(segment.getString("destination")) == null)
            }
        }
        if (fallback) Text(data.getString("visible_text"))
        else CompositionLocalProvider(LocalUriHandler provides object : UriHandler {
            override fun openUri(uri: String) { externalReadingUrl(uri)?.let { destination = it } }
        }) { Markdown(source, flavour = remember { GFMFlavourDescriptor() }) }
    }
    destination?.let { uri ->
        var error by remember(uri) { mutableStateOf(false) }
        AlertDialog(onDismissRequest = { destination = null }, title = { Text("打开外部资料？") },
            text = { Text(if (error) "没有可用的浏览器，请复制资料地址后查看。" else uri) },
            confirmButton = { TextButton(onClick = { try { systemHandler.openUri(uri); destination = null } catch (_: Exception) { error = true } }) { Text("打开") } },
            dismissButton = { TextButton(onClick = { destination = null }) { Text("取消") } })
    }
}

/** Platform defense only; never parses or resolves a world reference. */
internal fun externalReadingUrl(raw: String): String? = runCatching {
    val uri = URI(raw)
    raw.takeIf { uri.scheme?.lowercase() in setOf("http", "https") && !uri.host.isNullOrEmpty() && uri.userInfo == null && raw.none { it.isISOControl() } }
}.getOrNull()
