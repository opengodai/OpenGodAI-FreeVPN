import com.android.build.api.variant.ApplicationAndroidComponentsExtension
import com.android.build.api.variant.LibraryAndroidComponentsExtension

buildscript {
    repositories {
        google()
        mavenCentral()
    }
    dependencies {
        classpath("com.android.tools.build:gradle:9.5.1")
        classpath("org.jetbrains.kotlin:kotlin-gradle-plugin:2.4.21")
    }
}

allprojects {
    plugins.withId("com.android.application") {
        extensions.configure<ApplicationAndroidComponentsExtension> {
            finalizeDsl { android -> android.buildToolsVersion = "37.0.0" }
        }
    }
    plugins.withId("com.android.library") {
        extensions.configure<LibraryAndroidComponentsExtension> {
            finalizeDsl { android ->
                // Apply the app's SDK level to the Tauri bridge and VPN plugin.
                android.compileSdk { version = release(37) { minorApiLevel = 2 } }
                android.buildToolsVersion = "37.0.0"
            }
        }
    }
    // Align every Android module, including Tauri's bridge, on maintained Jackson.
    listOf("com.android.application", "com.android.library").forEach { pluginId ->
        plugins.withId(pluginId) {
            dependencies.add("implementation", dependencies.enforcedPlatform("com.fasterxml.jackson:jackson-bom:2.23.0"))
        }
    }
    repositories {
        google()
        mavenCentral()
        maven {
            url = uri("https://github.com/rustls/rustls-platform-verifier/raw/maven-archive/android-release-support/maven/")
            content { includeGroup("org.rustls") }
        }
    }
}

tasks.register("clean").configure {
    delete("build")
}

