package io.github.yeanovin.lingchuang

import org.intellij.markdown.ast.ASTNode
import org.intellij.markdown.flavours.gfm.GFMFlavourDescriptor
import org.intellij.markdown.parser.MarkdownParser
import org.intellij.markdown.parser.CancellationToken
import org.junit.Assert.*
import org.junit.Test

class ReadingRendererTest {
    @Test fun currentRendererParsesTheSelectedGfmSubset() {
        val source = checkNotNull(javaClass.getResource("/reading-v1.md")).readText()
        val tree = MarkdownParser(flavour = GFMFlavourDescriptor(), cancellationToken = CancellationToken.NonCancellable).buildMarkdownTreeFromString(source as CharSequence)
        fun types(node: ASTNode): List<String> = listOf(node.type.toString().removePrefix("Markdown:")) + node.children.flatMap(::types)
        val types = types(tree).toSet()
        for (type in listOf("TABLE", "CHECK_BOX", "STRIKETHROUGH", "INLINE_LINK")) assertTrue("$type absent: $types", types.contains(type))
        assertFalse(types.any { it.contains("FOOTNOTE") })
    }
    @Test fun linksUseAnExplicitExternalSchemeAllowlist() {
        assertEquals("https://example.org/a?q=1", externalReadingUrl("https://example.org/a?q=1"))
        for (uri in listOf("javascript:alert(1)", "file:///sdcard/a", "content://a/b", "intent://a", "data:text/html,a", "lingchuang://v1/world/w", "//example.org", "https://user:pass@example.org", "https://example.org/\n")) assertNull(uri, externalReadingUrl(uri))
    }
}
