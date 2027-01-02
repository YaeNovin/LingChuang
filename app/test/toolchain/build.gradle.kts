plugins {
    alias(libs.plugins.kotlin.jvm)
    application
}

kotlin {
    jvmToolchain {
        languageVersion.set(JavaLanguageVersion.of(21))
        vendor.set(JvmVendorSpec.ADOPTIUM)
    }
    sourceSets.main {
        kotlin.setSrcDirs(listOf("kotlin", rootProject.layout.buildDirectory.dir("generated/app/kotlin")))
        resources.srcDir("../fixtures")
    }
}

val jnaAndroid = configurations.create("jnaAndroid") {
    isCanBeConsumed = false
    isTransitive = false
}

dependencies {
    implementation(libs.jna.jvm)
    implementation(libs.coroutines.core)
    add(jnaAndroid.name, "net.java.dev.jna:jna:${libs.versions.jna.get()}@aar")
}

application {
    mainClass.set("io.github.yeanovin.lingchuang.toolchain.MainKt")
    applicationDefaultJvmArgs = listOf(
        "-Djna.library.path=${rootProject.layout.buildDirectory.dir("rust/debug").get().asFile.absolutePath}"
    )
}

tasks.register<Copy>("resolveJnaAndroid") {
    from(jnaAndroid)
    into(rootProject.layout.buildDirectory.dir("dependencies/jna"))
}

dependencyLocking {
    lockAllConfigurations()
}
tasks.named("compileKotlin") { dependsOn(":app:generateRustBindings") }
