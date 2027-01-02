package io.github.yeanovin.lingchuang

import org.junit.Assert.*
import org.junit.Test

class ReadingRouteGateTest {
    @Test fun lateCallbacksCannotReopenOtherScopesOrPreviousPages() {
        val gate=ReadingRouteGate()
        assertNull(gate.request())
        gate.activate(ReadingScope("w","main",false))
        val first=checkNotNull(gate.request());assertTrue(gate.accepts(first))
        val second=checkNotNull(gate.request());assertFalse(gate.accepts(first));assertTrue(gate.accepts(second))
        gate.activate(ReadingScope("w","snapshot",false));assertFalse(gate.accepts(second))
        val snapshot=checkNotNull(gate.request());gate.activate(ReadingScope("w","snapshot",true));assertFalse(gate.accepts(snapshot))
        val author=checkNotNull(gate.request());gate.activate(ReadingScope("other","snapshot",true));assertFalse(gate.accepts(author))
        val last=checkNotNull(gate.request());gate.leave();assertFalse(gate.accepts(last))
    }
}
