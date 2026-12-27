package dev.lingchuang.toolchain

import com.sun.jna.Native
import dev.lingchuang.core.toolchainEcho

fun main() {
    check(System.getProperty("java.vendor") == "Eclipse Adoptium") { "Unexpected Java vendor" }
    check(System.getProperty("java.runtime.version") == "21.0.13.1+2-LTS") { "Unexpected Java runtime version" }
    check(Native.VERSION == "5.19.1") { "Unexpected JNA version: ${Native.VERSION}" }
    val samples = listOf(
        "",
        "中文𠮷e\u0301👨‍👩‍👧‍👦",
        "first line\nsecond line",
        "before\u0000after",
    )
    samples.forEachIndexed { index, sample ->
        check(toolchainEcho(sample) == sample) { "Rust/Kotlin round trip failed for sample $index" }
    }
    println("UniFFI/JNA host round trips passed: ${samples.size} cases; JNA ${Native.VERSION}")
    println("Pinned OpenJDK: ${System.getProperty("java.runtime.version")}; ${System.getProperty("java.vendor")}")
}
