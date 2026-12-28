package io.github.yeanovin.lingchuang

import org.junit.Assert.*
import org.junit.Test

class UnicodeTextTest {
    @Test fun rejectsLoneSurrogatesBeforeUtf8Conversion() {
        for (text in listOf("\uD800", "\uDC00", "a\uD800b")) assertFalse(UnicodeText.isWellFormed(text))
        for (text in listOf("中文𠮷", "e\u0301", "👨‍👩‍👧‍👦", "\r\n", "a\u0000b")) assertTrue(UnicodeText.isWellFormed(text))
    }
}
