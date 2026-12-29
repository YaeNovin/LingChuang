package io.github.yeanovin.lingchuang.toolchain

import io.github.yeanovin.lingchuang.bridge.AppClient
import java.awt.image.BufferedImage
import java.io.File
import javax.imageio.ImageIO

// Only extracts a known top-level identifier from Rust's closed response contract.
private fun identifier(json: String): String = Regex("\"id\":\"([^\"]+)\"").find(json)!!.groupValues[1]

fun fourthBatchAcceptance(core: AppClient, directory: File) {
    val world=core.createWorld("第四批宿主世界");val w=world.id;val b="continuity:$w"
    val person=core.createEntity(w,"person","人物𠮷").let{core.saveEntity(it.copy(canonStatus="approved",body="e\u0301👨‍👩‍👧‍👦\u0000原文"))}
    val event=core.createEntity(w,"event","登基事件").let{core.saveEntity(it.copy(canonStatus="approved"))}
    fun calendar(title:String,months:String,epoch:String)=identifier(core.worldView("""{"op":"calendar_create","world":"$w","calendar":{"id":"","world_id":"","title":"$title","era":"星元","months":[$months],"leap_every":0,"leap_month":0,"epoch_day":$epoch}}"""))
    val a=calendar("星历","30,30,30,30,30,30,30,30,30,30,30,30","0")
    val c=calendar("月历","36,36,36,36,36,36,36,36,36,36","null")
    check(core.worldView("""{"op":"date_convert","world":"$w","calendar":"$a","target":"$c","date":{"year":1,"month":1,"day":1}}""")=="""{"date":null}""")
    val span="""{"calendar_id":"$a","precision":"exact","start":0,"end":10}"""
    core.worldView("""{"op":"date_save","world":"$w","branch":"$b","event":"${event.id}","revision":-1,"span":$span}""")
    check(core.worldView("""{"op":"timeline","world":"$w","branch":"$b","calendar":"$a","from":0,"to":10,"unknown":true,"author":false,"after":""}""").contains("\"start_date\":{\"day\":1,\"month\":1,\"year\":1}"))
    val assertion="""{"id":"","subject_id":"${person.id}","object_id":"${event.id}","key":"职务","value":"国王","span":$span,"source_id":"","canon_status":"approved","fact_kind":"fact","author_secret":false,"revision":0}"""
    val saved=identifier(core.worldView("""{"op":"assertion_save","world":"$w","branch":"$b","assertion":$assertion}"""))
    val branch=identifier(core.worldView("""{"op":"fork","world":"$w","parent":"$b","title":"平行线"}"""))
    core.worldView("""{"op":"assertion_delete","world":"$w","branch":"$b","id":"$saved","revision":0}""")
    core.saveEntity(person.copy(title="主线改名"))
    check(core.worldView("""{"op":"entity","world":"$w","branch":"$branch","id":"${person.id}","author":false}""").contains("人物𠮷"))
    val graph=core.worldView("""{"op":"graph","world":"$w","branch":"$branch","center":"${event.id}","filter":"","calendar":"$a","day":5,"author":false}""")
    check(graph.contains(person.id)&&graph.contains("\"timed\":true"))
    val checks=core.worldView("""{"op":"checks","world":"$w","branch":"$branch","author":false,"after":""}""")
    check(checks.contains("missing_source")&&checks.contains("date_label")&&checks.contains("\"ai_used\":false"))
    val image=directory.resolve("atlas.png");ImageIO.write(BufferedImage(32,32,BufferedImage.TYPE_INT_RGB),"png",image)
    val map=core.importWorldMap(w,"地图",image.absolutePath)
    val exported=directory.resolve("atlas-export.png");core.exportWorldMap(w,map,exported.absolutePath)
    check(image.readBytes().contentEquals(exported.readBytes()))
    val backup=directory.resolve("fourth-batch-backup.db");core.backup(backup.absolutePath);core.restore(backup.absolutePath)
    check(core.worldView("""{"op":"entity","world":"$w","branch":"$branch","id":"${person.id}","author":false}""").contains("人物𠮷"))
    check(runCatching{core.worldView("""{"op":"overview","world":"$w","sql":"DELETE"}""")}.isFailure)
    core.worldView("""{"op":"map_delete","world":"$w","map":"$map","revision":0}""")
    check(runCatching{core.exportWorldMap(w,map,exported.absolutePath)}.isFailure)
    println("Host fourth-batch calendars/history/branch/graph/checks/map/backup acceptance passed.")
}
