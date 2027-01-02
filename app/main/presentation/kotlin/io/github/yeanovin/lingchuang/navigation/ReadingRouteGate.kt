package io.github.yeanovin.lingchuang

internal data class ReadingScope(val world: String, val continuity: String, val author: Boolean)
internal data class ReadingTicket(val scope: ReadingScope, val generation: Long)

/** Main-thread navigation identity; does not resolve or infer reference destinations. */
internal class ReadingRouteGate {
    private var scope: ReadingScope? = null
    private var generation = 0L
    fun activate(value: ReadingScope) { scope = value; generation++ }
    fun request(): ReadingTicket? = scope?.let { ReadingTicket(it, ++generation) }
    fun accepts(ticket: ReadingTicket): Boolean = ticket.scope == scope && ticket.generation == generation
    fun leave() { scope = null; generation++ }
}
