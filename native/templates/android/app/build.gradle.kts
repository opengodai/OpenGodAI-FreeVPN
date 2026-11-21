import java.util.Properties
import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("rust")
}

val tauriProperties = Properties().apply {
    val propFile = file("tauri.properties")
    if (propFile.exists()) {
        propFile.inputStream().use { load(it) }
    }
}

android {
    compileSdk { version = release(37) { minorApiLevel = 2 } }
    ndkVersion = "30.0.16248370"
    namespace = "ai.opengod.freevpn"
    defaultConfig {
        manifestPlaceholders["usesCleartextTraffic"] = "false"
        applicationId = "ai.opengod.freevpn"
        minSdk = 24
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
        targetSdk = 37
        versionCode = tauriProperties.getProperty("tauri.android.versionCode", "1").toInt()
        versionName = tauriProperties.getProperty("tauri.android.versionName", "1.0")
    }
    val formalDistribution = System.getenv("OPENGODAI_BUILD_PROFILE") == "formal"
    val distributionSigning = if (formalDistribution) signingConfigs.create("distribution") {
        fun required(name: String) = System.getenv(name)?.takeIf { it.isNotBlank() }
            ?: error("Formal signing configuration missing: $name")
        storeFile = file(required("OPENGODAI_ANDROID_KEYSTORE"))
        storePassword = required("OPENGODAI_ANDROID_STORE_PASSWORD")
        keyAlias = required("OPENGODAI_ANDROID_KEY_ALIAS")
        keyPassword = required("OPENGODAI_ANDROID_KEY_PASSWORD")
    } else null
    testBuildType = "release"
    buildTypes {
        getByName("debug") {
            manifestPlaceholders["usesCleartextTraffic"] = "true"
            isDebuggable = true
            isJniDebuggable = true
            isMinifyEnabled = false
            packaging {
                jniLibs.keepDebugSymbols.add("*/arm64-v8a/*.so")
                jniLibs.keepDebugSymbols.add("*/armeabi-v7a/*.so")
                jniLibs.keepDebugSymbols.add("*/x86/*.so")
                jniLibs.keepDebugSymbols.add("*/x86_64/*.so")
            }
        }
        getByName("release") {
            packaging {
                // Compress native libraries in the APK; Android extracts them at install time.
                jniLibs.useLegacyPackaging = true
            }
            // Preserve the existing development upgrade identity; formal builds require explicit keys.
            signingConfig = distributionSigning ?: signingConfigs.getByName("debug")
            optimization {
               enable = true
            }
            proguardFiles(
                *fileTree(".") {
                  include("**/*.pro")
                  exclude("build/**")
                }.files.toTypedArray()
            )
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_1_8
        targetCompatibility = JavaVersion.VERSION_1_8
    }
    buildFeatures {
        buildConfig = true
    }
}

kotlin {
    compilerOptions {
        jvmTarget = JvmTarget.JVM_1_8
    }
}

rust {
    rootDirRel = "../../../"
}

dependencies {
    implementation("androidx.webkit:webkit:1.14.0")
    implementation("androidx.appcompat:appcompat:1.8.0")
    implementation("androidx.activity:activity-ktx:1.13.0")
    implementation("com.google.android.material:material:1.12.0")
    implementation("androidx.lifecycle:lifecycle-process:2.10.0")
    testImplementation("junit:junit:4.13.2")
    androidTestImplementation("androidx.test.ext:junit:1.3.0")
    androidTestImplementation("androidx.test:runner:1.7.0")
    androidTestImplementation("androidx.test.uiautomator:uiautomator:2.3.0")
}

apply(from = file("tauri.build.gradle.kts"))

// Resolve actual runtime versions for vulnerability queries; never inspect user configuration.
tasks.register("dependencyAuditInventory") {
    doLast {
        val components = configurations.getByName("arm64ReleaseRuntimeClasspath")
            .incoming.resolutionResult.allComponents.mapNotNull {
                val id = it.id as? org.gradle.api.artifacts.component.ModuleComponentIdentifier
                id?.let { mapOf("ecosystem" to "Maven", "name" to (id.group + ":" + id.module), "version" to id.version) }
            }.sortedBy { it["name"] }
        val report = layout.buildDirectory.file("reports/dependency-inventory.json").get().asFile
        report.parentFile.mkdirs()
        report.writeText(groovy.json.JsonOutput.toJson(components))
    }
}
