pluginManagement {
    repositories {
        mavenCentral()
        gradlePluginPortal()
        google()
    }
}

dependencyResolutionManagement {
    repositories {
        mavenCentral()
        google()
    }
}

val expectedJdkRuntime = providers.gradleProperty("lingchuang.jdk.runtime").get()
check(System.getProperty("java.vendor") == "Eclipse Adoptium" && System.getProperty("java.runtime.version") == expectedJdkRuntime) {
    "Use the pinned OpenJDK via build.ps1 ($expectedJdkRuntime)."
}

rootProject.name = "LingChuang"
include(":app-toolchain")
project(":app-toolchain").projectDir = file("app/test/toolchain")
include(":app")
include(":ui-prototype")
project(":ui-prototype").projectDir = file("app/test/design")
