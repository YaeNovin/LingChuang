package io.github.yeanovin.lingchuang

class EditHistory(initial: String, private val maxBytes: Int = 4 * 1024 * 1024, private val maxCommands: Int = 100) {
    private data class Edit(val start: Int, val removed: String, val inserted: String, val beforeStart: Int, val beforeEnd: Int, val afterStart: Int, val afterEnd: Int) {
        val bytes get() = 2 * (removed.length + inserted.length)
    }
    data class Value(val text: String, val start: Int, val end: Int)
    private val undo = ArrayDeque<Edit>()
    private val redo = ArrayDeque<Edit>()
    private var current = initial
    private var selectionStart = initial.length
    private var selectionEnd = initial.length
    val canUndo get() = undo.isNotEmpty()
    val canRedo get() = redo.isNotEmpty()
    val retainedBytes get() = undo.sumOf { it.bytes } + redo.sumOf { it.bytes }
    fun record(next: String, start: Int = next.length, end: Int = start) {
        if (current == next) { selectionStart = start; selectionEnd = end; return }
        var prefix = 0
        while (prefix < current.length && prefix < next.length && current[prefix] == next[prefix]) prefix++
        if (prefix > 0 && prefix < current.length && current[prefix].isLowSurrogate() && current[prefix - 1].isHighSurrogate()) prefix--
        var suffix = 0
        while (suffix < current.length - prefix && suffix < next.length - prefix && current[current.length - suffix - 1] == next[next.length - suffix - 1]) suffix++
        val cut = current.length - suffix
        if (cut > 0 && cut < current.length && current[cut].isLowSurrogate() && current[cut - 1].isHighSurrogate()) suffix--
        undo.addLast(Edit(prefix, current.substring(prefix, current.length - suffix), next.substring(prefix, next.length - suffix), selectionStart, selectionEnd, start, end))
        redo.clear(); current = next; selectionStart = start; selectionEnd = end
        while (undo.size > 1 && (undo.size > maxCommands || retainedBytes > maxBytes)) undo.removeFirst()
    }
    fun undo(): Value? {
        val edit = undo.removeLastOrNull() ?: return null
        current = current.replaceRange(edit.start, edit.start + edit.inserted.length, edit.removed)
        redo.addLast(edit); selectionStart = edit.beforeStart.coerceIn(0, current.length); selectionEnd = edit.beforeEnd.coerceIn(0, current.length)
        return Value(current, selectionStart, selectionEnd)
    }
    fun redo(): Value? {
        val edit = redo.removeLastOrNull() ?: return null
        current = current.replaceRange(edit.start, edit.start + edit.removed.length, edit.inserted)
        undo.addLast(edit); selectionStart = edit.afterStart.coerceIn(0, current.length); selectionEnd = edit.afterEnd.coerceIn(0, current.length)
        return Value(current, selectionStart, selectionEnd)
    }
}
