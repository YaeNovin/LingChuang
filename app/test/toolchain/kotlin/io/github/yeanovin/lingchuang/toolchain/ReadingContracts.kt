package io.github.yeanovin.lingchuang.toolchain

import io.github.yeanovin.lingchuang.bridge.*

fun readingContracts(core: AppClient) {
    val source = checkNotNull(object {}.javaClass.getResource("/reading-v1.md")).readText() + "\u0000"
    val off = readingProjection(source, false)
    val on = readingProjection(source, true)
    for (kind in listOf("table", "task", "strikethrough", "link", "raw_html_literal", "image_blocked")) check(on.contains("\"kind\":\"$kind\""))
    check(off.contains("\"footnotes\":[]")); check(on.contains("\"reference_segments\":[")); check(on.contains("\\u0000"))
    check(toolchainEcho(source) == source)
    val world=core.createWorld("引用契约");val b="continuity:${world.id}"
    val a=core.createEntity(world.id,"person","同名").let{core.saveEntity(it.copy(canonStatus="approved"))}
    val other=core.createEntity(world.id,"place","同名").let{core.saveEntity(it.copy(canonStatus="approved"))}
    fun uri(id:String)="lingchuang://v1/world/${world.id}/continuity/$b/entity/$id"
    val candidates=core.readingNameCandidates(world.id,b,"同名",false,"")
    check(candidates.contains(a.id)&&candidates.contains(other.id)&&candidates.contains("\"requires_selection\":true"))
    check(validateInternalReference(uri(a.id)));check(!validateInternalReference(uri(a.id)+"?author=true"))
    core.saveEntity(a.copy(title="改名"));check(core.resolveReadingReference(uri(a.id),false).contains("改名"))
    val hidden=core.createEntity(world.id,"note","秘密标题")
    check(core.resolveReadingReference(uri(hidden.id),false)=="{\"status\":\"unavailable\"}")
    check(core.resolveReadingReference(uri("missing"),true)=="{\"status\":\"unavailable\"}")
    val anchor="""{"route_token":7,"source_id":"chapter:1","revision":3,"start_utf16":2,"end_utf16":4,"item_index":2,"scroll_offset_px":12}"""
    check(validateReadingReturn(anchor,7u,"chapter:1",3,"𠮷e\u0301"))
    check(!validateReadingReturn(anchor,8u,"chapter:1",3,"𠮷e\u0301"))
    check(!validateReadingReturn(anchor,7u,"chapter:1",4,"𠮷e\u0301"))
    println("Host L01/L03 identity, candidates, visibility, return anchor and reading projection acceptance passed.")
}
