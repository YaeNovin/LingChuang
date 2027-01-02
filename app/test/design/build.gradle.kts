import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.compose)
}

android {
    namespace = "io.github.yeanovin.lingchuang.prototype"
    compileSdk { version = release(37) { minorApiLevel = 1 } }
    buildToolsVersion = "36.0.0"
    defaultConfig {
        applicationId = "io.github.yeanovin.lingchuang.prototype"
        minSdk = 26
        targetSdk = 36
        versionCode = 1
        versionName = "0.1-design"
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
    }
    sourceSets {
        getByName("main") {
            manifest.srcFile("main/AndroidManifest.xml")
            java.directories.clear(); java.directories.add("main/kotlin")
            kotlin.directories.clear(); kotlin.directories.add("main/kotlin")
        }
        getByName("androidTest") {
            java.directories.clear(); java.directories.add("android/kotlin")
            kotlin.directories.clear(); kotlin.directories.add("android/kotlin")
        }
    }
    buildFeatures { compose = true }
    compileOptions { sourceCompatibility = JavaVersion.VERSION_17; targetCompatibility = JavaVersion.VERSION_17 }
}
kotlin {
    jvmToolchain { languageVersion.set(JavaLanguageVersion.of(21)); vendor.set(JvmVendorSpec.ADOPTIUM) }
    compilerOptions { jvmTarget.set(JvmTarget.JVM_17) }
}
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
    androidTestImplementation(platform(libs.compose.bom))
    androidTestImplementation(libs.compose.ui.test)
    androidTestImplementation("androidx.test:runner:1.7.0")
    androidTestImplementation("androidx.test.ext:junit:1.3.0")
}
