package io.github.yeanovin.lingchuang

/** Java strings can contain lone UTF-16 surrogates; reject before UniFFI encodes UTF-8. */
object UnicodeText {
    fun isWellFormed(text: String): Boolean {
        var index = 0
        while (index < text.length) {
            val ch = text[index]
            if (Character.isHighSurrogate(ch)) {
                if (index + 1 >= text.length || !Character.isLowSurrogate(text[index + 1])) return false
                index += 2
            } else {
                if (Character.isLowSurrogate(ch)) return false
                index++
            }
        }
        return true
    }
    fun requireValid(text: String): String = text.also { require(isWellFormed(it)) { "文本包含未完成的 UTF-16 字符，请完成输入后重试" } }
}
