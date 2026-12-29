package io.github.yeanovin.lingchuang

import org.junit.Assert.*
import org.junit.Test

class EditHistoryTest {
    @Test fun unicodeTypingFormattingAndAiUseOneHistory() {
        val raw = "中文𠮷 é 👨‍👩‍👧‍👦\r\n尾"
        val history = EditHistory(raw)
        history.record(raw, 2, 4)
        val replaced = raw.replace("𠮷", "𠮶")
        history.record(replaced, 4)
        val formatted = "　　" + replaced
        history.record(formatted, 6)
        assertEquals(replaced, history.undo()!!.text)
        val original = history.undo()!!
        assertEquals(raw, original.text); assertEquals(2, original.start); assertEquals(4, original.end)
        assertEquals(replaced, history.redo()!!.text)
        assertEquals(formatted, history.redo()!!.text)
        assertNull(history.redo())
        history.undo(); history.record("新内容")
        assertFalse(history.canRedo); assertEquals(replaced, history.undo()!!.text)
    }
    @Test fun historyBoundsCommandsAndRetainsAnAtomicLargeEdit() {
        val history = EditHistory("", maxBytes = 1024, maxCommands = 5)
        repeat(20) { history.record("a".repeat(it * 20)) }
        assertTrue(history.retainedBytes <= 1024)
        var count = 0; while (history.undo() != null) count++
        assertTrue(count <= 5)
        val before = "中𠮷é".repeat(200)
        val whole = EditHistory(before, maxBytes = 16)
        whole.record("排版后的整段")
        assertEquals(before, whole.undo()!!.text)
        assertEquals("排版后的整段", whole.redo()!!.text)
    }
}
