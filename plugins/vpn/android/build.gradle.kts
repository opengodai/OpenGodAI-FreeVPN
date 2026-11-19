import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    id("com.android.library")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "ai.freevpn.engine"
    compileSdk = 36
    defaultConfig {
        minSdk = 24
        consumerProguardFiles("consumer-rules.pro")
    }
    sourceSets["main"].apply {
        java.srcDir("../../../native/android/src/main/kotlin")
        res.srcDir("../../../native/android/res")
        manifest.srcFile("../../../native/android/manifest-fragment.xml")
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_1_8
        targetCompatibility = JavaVersion.VERSION_1_8
    }
}
kotlin { compilerOptions { jvmTarget = JvmTarget.JVM_1_8 } }
repositories {
    google()
    mavenCentral()
    maven {
        url = uri("https://github.com/rustls/rustls-platform-verifier/raw/maven-archive/android-release-support/maven/")
        content { includeGroup("org.rustls") }
    }
}
val rustlsAndroidVersion = Regex("name = \"rustls-platform-verifier-android\"\\s+version = \"([^\"]+)\"")
    .find(file("../../../Cargo.lock").readText())?.groupValues?.get(1)
    ?: error("rustls-platform-verifier-android missing from Cargo.lock")
dependencies {
    implementation("org.rustls:rustls-platform-verifier:$rustlsAndroidVersion")
    implementation("androidx.webkit:webkit:1.14.0")
    implementation("com.journeyapps:zxing-android-embedded:4.3.0")
    implementation("androidx.appcompat:appcompat:1.8.0")
    implementation("androidx.activity:activity-ktx:1.13.0")
    implementation(project(":tauri-android"))
    implementation(files("../../../native/vendor/libxray-android/libxray-android/libXray.aar"))
}

