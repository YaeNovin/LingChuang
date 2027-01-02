import org.jetbrains.kotlin.gradle.dsl.JvmTarget
import groovy.json.JsonSlurper
import java.util.zip.ZipFile

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.compose)
}

val projectRoot = rootProject.layout.projectDirectory.asFile
val nativeTarget = rootProject.layout.buildDirectory.dir("rust").get().asFile
val generatedKotlin = rootProject.layout.buildDirectory.dir("generated/app/kotlin").get().asFile
val generatedAssets = rootProject.layout.buildDirectory.dir("generated/app/assets").get().asFile
val kotlinFolders = listOf("main/ui/kotlin", "main/presentation/kotlin", "main/platform/kotlin", "main/text/kotlin") + generatedKotlin.path
val windows = System.getProperty("os.name").startsWith("Windows")
val releaseStoreFile = providers.environmentVariable("LINGCHUANG_RELEASE_STORE_FILE").orNull
val releaseStorePassword = providers.environmentVariable("LINGCHUANG_RELEASE_STORE_PASSWORD").orNull
val releaseKeyPassword = providers.environmentVariable("LINGCHUANG_RELEASE_KEY_PASSWORD").orNull
val releaseKeyAlias = providers.environmentVariable("LINGCHUANG_RELEASE_KEY_ALIAS").orElse("Linghe").get()
val releaseSigningAvailable = listOf(releaseStoreFile, releaseStorePassword, releaseKeyPassword).all { !it.isNullOrBlank() }
check(!providers.gradleProperty("lingchuang.requireReleaseSigning").orElse("false").get().toBoolean() || releaseSigningAvailable) {
    "Release signing is required. Run toolchain/windows/Initialize-ReleaseSigning.ps1, then build.ps1."
}
val cargoOffline = if (gradle.startParameter.isOffline) listOf("--offline") else emptyList()
val nativeSources = rootProject.files(rootProject.fileTree("app") { include("**/*.rs", "**/Cargo.toml", "**/*.sql", "**/uniffi.toml") }, rootProject.fileTree("ai") { include("**/*.rs", "**/Cargo.toml") }, rootProject.file("Cargo.toml"), rootProject.file("Cargo.lock"), rootProject.file(".cargo/config.toml"), rootProject.file("toolchain/versions.json"))

val verifyRustCore = tasks.register<Exec>("verifyRustCore") {
    doFirst {
        val actual = providers.exec { commandLine("rustc", "--version") }.standardOutput.asText.get()
        check(actual.startsWith("rustc 1.100.1 ")) { "Expected Rust 1.100.1; install/select the version in toolchain/versions.json." }
    }
    workingDir(projectRoot)
    commandLine(listOf("cargo", "test", "--workspace", "--locked", "--target-dir", nativeTarget.absolutePath) + cargoOffline)
    inputs.files(nativeSources)
    outputs.file(rootProject.layout.buildDirectory.file("checks/rust-core.ok"))
    doLast { rootProject.layout.buildDirectory.file("checks/rust-core.ok").get().asFile.apply { parentFile.mkdirs(); writeText("passed") } }
}
val buildRustHost = tasks.register<Exec>("buildRustHost") {
    dependsOn(verifyRustCore)
    workingDir(projectRoot)
    commandLine(listOf("cargo", "build", "-p", "lingchuang-ffi", "-p", "lingchuang-bindgen", "--locked", "--target-dir", nativeTarget.absolutePath) + cargoOffline)
    inputs.files(nativeSources)
    outputs.file(nativeTarget.resolve("debug/" + if (windows) "lingchuang_ffi.dll" else "liblingchuang_ffi.so"))
    outputs.file(nativeTarget.resolve("debug/lingchuang-bindgen" + if (windows) ".exe" else ""))
}
val generateRustBindings = tasks.register<Exec>("generateRustBindings") {
    dependsOn(buildRustHost)
    workingDir(projectRoot)
    val library = nativeTarget.resolve("debug/" + if (windows) "lingchuang_ffi.dll" else "liblingchuang_ffi.so")
    doFirst { generatedKotlin.deleteRecursively() }
    commandLine(nativeTarget.resolve("debug/lingchuang-bindgen" + if (windows) ".exe" else "").absolutePath, "generate", library.absolutePath, "--language", "kotlin", "--out-dir", generatedKotlin.absolutePath, "--no-format")
    inputs.files(nativeSources, library)
    outputs.dir(generatedKotlin)
}
val buildRustAndroid = tasks.register<Exec>("buildRustAndroid") {
    dependsOn(verifyRustCore)
    workingDir(projectRoot)
    val sdkRoot = System.getenv("ANDROID_HOME") ?: System.getenv("ANDROID_SDK_ROOT") ?: error("ANDROID_HOME is required")
    environment("ANDROID_NDK_HOME", "$sdkRoot/ndk/28.2.13676358")
    commandLine(listOf("cargo", "ndk", "-t", "arm64-v8a", "--platform", "26", "-o", projectRoot.resolve("app/jniLibs").absolutePath, "build", "--release", "-p", "lingchuang-ffi", "--locked", "--target-dir", nativeTarget.absolutePath) + cargoOffline)
    inputs.files(nativeSources)
    outputs.file(layout.projectDirectory.file("jniLibs/arm64-v8a/liblingchuang_ffi.so"))
}
val copyLegalNotices = tasks.register<Copy>("copyLegalNotices") {
    from(projectRoot.resolve("app/design/icons")) { include("LICENSE-*.txt", "NOTICE.md"); into("icon-licenses") }
    from(projectRoot) { include("LICENSE", "NOTICE", "THIRD_PARTY_NOTICES.md") }
    doFirst { generatedAssets.resolve("LICENSES").deleteRecursively() }
    into(generatedAssets)
}
val dependencyNotices = tasks.register("dependencyNotices") {
    dependsOn(verifyRustCore)
    inputs.files(nativeSources)
    inputs.files(rootProject.file("gradle/libs.versions.toml"), layout.projectDirectory.file("gradle.lockfile"))
    outputs.file(generatedAssets.resolve("DEPENDENCY_LICENSES.txt"))
    doLast {
        val metadata = providers.exec {
            workingDir(projectRoot)
            commandLine("cargo", "metadata", "--format-version", "1", "--locked", "--offline", "--filter-platform", "aarch64-linux-android")
        }.standardOutput.asText.get()
        val packages = (JsonSlurper().parseText(metadata) as Map<*, *>)["packages"] as List<*>
        val notice = StringBuilder("Locked Rust dependencies and upstream notices\n\n")
        for (item in packages) {
            val p = item as Map<*, *>
            if (p["source"] == null) continue
            notice.append("\n===== ${p["name"]} ${p["version"]} | ${p["license"]} =====\n${p["repository"] ?: ""}\n")
            val base = file(p["manifest_path"]!!).parentFile
            fileTree(base).matching { include("LICENSE*", "COPYING*", "NOTICE*", "license/**", "licenses/**") }.files.sorted().forEach {
                if (it.length() < 2_000_000) notice.append("\n--- ${it.relativeTo(base)} ---\n${it.readText()}\n")
            }
        }
        notice.append("\nAndroid runtime artifacts (legal files embedded by upstream)\n")
        configurations.getByName("debugRuntimeClasspath").resolvedConfiguration.resolvedArtifacts.sortedBy { it.moduleVersion.id.toString() }.forEach { artifact ->
            notice.append("\n===== ${artifact.moduleVersion.id} =====\n")
            if (artifact.file.extension in listOf("jar", "aar")) ZipFile(artifact.file).use { zip ->
                zip.entries().asSequence().filter { !it.isDirectory && it.name.uppercase().let { n -> "LICENSE" in n || "NOTICE" in n || "COPYING" in n } }.forEach { e ->
                    if (e.size in 0..2_000_000) notice.append("--- ${e.name} ---\n${zip.getInputStream(e).bufferedReader().use { it.readText() }}\n")
                }
            }
        }
        generatedAssets.mkdirs()
        generatedAssets.resolve("DEPENDENCY_LICENSES.txt").writeText(notice.toString())
    }
}

android {
    namespace = "io.github.yeanovin.lingchuang"
    compileSdk { version = release(37) { minorApiLevel = 1 } }
    buildToolsVersion = "36.0.0"
    defaultConfig {
        applicationId = "io.github.yeanovin.lingchuang"
        minSdk = 26
        targetSdk = 36
        versionCode = 2
        versionName = "0.2.0"
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
        ndk { abiFilters += "arm64-v8a" }
    }
    signingConfigs {
        if (releaseSigningAvailable) create("release") {
            storeFile = rootProject.file(releaseStoreFile!!)
            storeType = "PKCS12"
            storePassword = releaseStorePassword
            keyAlias = releaseKeyAlias
            keyPassword = releaseKeyPassword
            enableV1Signing = true
            enableV2Signing = true
            enableV3Signing = true
            enableV4Signing = false
        }
    }
    buildTypes {
        debug { applicationIdSuffix = ".debug" }
        release {
            if (releaseSigningAvailable) signingConfig = signingConfigs.getByName("release")
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            ndk { debugSymbolLevel = "FULL" }
        }
    }
    sourceSets {
        getByName("main") {
            manifest.srcFile("main/AndroidManifest.xml")
            java.directories.clear(); java.directories.addAll(kotlinFolders)
            kotlin.directories.clear(); kotlin.directories.addAll(kotlinFolders)
            res.directories.clear(); res.directories.add("res")
            jniLibs.directories.clear(); jniLibs.directories.add("jniLibs")
            assets.directories.clear(); assets.directories.add(generatedAssets.path)
        }
        getByName("androidTest").java.directories.apply { clear(); add("test/android/kotlin") }
        getByName("test").java.directories.apply { clear(); add("test/unit/kotlin") }
        getByName("androidTest").kotlin.directories.apply { clear(); add("test/android/kotlin") }
        getByName("test").kotlin.directories.apply { clear(); add("test/unit/kotlin") }
        getByName("test").resources.directories.add("test/fixtures")
        getByName("androidTest").assets.directories.add("test/fixtures")
    }
    buildFeatures { compose = true; buildConfig = true }
    compileOptions { sourceCompatibility = JavaVersion.VERSION_17; targetCompatibility = JavaVersion.VERSION_17 }
    packaging { resources.excludes += setOf("META-INF/AL2.0", "META-INF/LGPL2.1") }
}
kotlin {
    jvmToolchain { languageVersion.set(JavaLanguageVersion.of(21)); vendor.set(JvmVendorSpec.ADOPTIUM) }
    compilerOptions { jvmTarget.set(JvmTarget.JVM_17) }
}
tasks.named("preBuild") { dependsOn(generateRustBindings, buildRustAndroid, copyLegalNotices, dependencyNotices) }

dependencyLocking { lockAllConfigurations() }
dependencies {
    implementation(platform(libs.compose.bom))
    implementation(libs.compose.ui)
    implementation(libs.compose.foundation)
    implementation(libs.compose.material3)
    implementation(libs.activity.compose)
    implementation(libs.lifecycle.viewmodel.compose)
    implementation(libs.lifecycle.runtime.compose)
    implementation(libs.coroutines.core)
    implementation(libs.markdown)
    implementation("net.java.dev.jna:jna:5.19.1@aar")
    testImplementation("junit:junit:4.13.2")
    androidTestImplementation(platform(libs.compose.bom))
    androidTestImplementation(libs.compose.ui.test)
    androidTestImplementation("androidx.test:runner:1.7.0")
    androidTestImplementation("androidx.test.ext:junit:1.3.0")
    debugImplementation(libs.compose.ui.test.manifest)
}
