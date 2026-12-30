plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
}

val universalApk = providers.gradleProperty("dayplifyUniversal").orNull.toBoolean()
val licenseAssets = "build/generated/dayplifyLicense"
val copyDayplifyLicense = tasks.register<Sync>("copyDayplifyLicense") {
    from(rootProject.file("../../LICENSE"))
    into(licenseAssets)
}
tasks.named("preBuild") { dependsOn(copyDayplifyLicense) }

android {
    namespace = "com.wxriw.dayplify"
    compileSdk {
        version = release(37) { minorApiLevel = 1 }
    }

    defaultConfig {
        applicationId = "com.wxriw.dayplify"
        manifestPlaceholders["appLabel"] = "@string/app_name"
        resValue("string", "shortcut_package", "com.wxriw.dayplify")
        minSdk = 26
        targetSdk = 37
        versionCode = 2
        versionName = "0.1.1"
        testInstrumentationRunner = "com.wxriw.dayplify.DayplifyTestRunner"
        ndk {
            abiFilters += if (universalApk) listOf("arm64-v8a", "x86_64") else listOf("arm64-v8a")
        }
    }
    // Keep the regular app and its test data untouched on a development phone.
    if (providers.gradleProperty("dayplifyIsolated").isPresent) {
        buildTypes.create("qa") {
            initWith(buildTypes.getByName("debug"))
            matchingFallbacks += "debug"
            applicationIdSuffix = ".qa"
            manifestPlaceholders["appLabel"] = "Dayplify QA"
            resValue("string", "shortcut_package", "com.wxriw.dayplify.qa")
        }
        testBuildType = "qa"
    }
    buildFeatures { compose = true; buildConfig = true; resValues = true }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    // The PowerShell packager and the Gradle preBuild task share this directory.
    sourceSets["main"].jniLibs.directories.add("build/generated/jniLibs")
    sourceSets["main"].assets.directories.add(licenseAssets)
    packaging.jniLibs.keepDebugSymbols += "**/libdayplify*.so"
}

// Build both Rust and JNI for every selected ABI, including after "clean".
// The Windows packaging script already builds them before invoking Gradle.
if (!providers.gradleProperty("dayplifyNativeBuilt").isPresent) {
    val repo = rootProject.file("../..")
    val nativeAbis = android.defaultConfig.ndk.abiFilters.toList()
    val nativeBuild = tasks.register<Exec>("buildDayplifyNative") {
        val script = repo.resolve("scripts/build-android.ps1")
        inputs.files(script, repo.resolve("Cargo.toml"), repo.resolve("Cargo.lock"), repo.resolve("crates/core/Cargo.toml"))
        inputs.dir(repo.resolve("crates/core/src"))
        inputs.dir(repo.resolve("crates/core/include"))
        inputs.dir("src/main/cpp")
        inputs.property("abis", nativeAbis)
        nativeAbis.forEach { abi -> outputs.dir(layout.buildDirectory.dir("generated/jniLibs/$abi")) }
        workingDir = repo
        commandLine("pwsh.exe", "-NoProfile", "-File", script.absolutePath, "-NativeOnly")
        if (universalApk) args("-Universal")
        if (gradle.startParameter.isOffline) args("-Offline")
    }
    tasks.named("preBuild") { dependsOn(nativeBuild) }
}

dependencies {
    val composeBom = platform("androidx.compose:compose-bom:2026.12.00")
    implementation(composeBom)
    implementation("androidx.activity:activity-compose:1.13.1")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.material:material-icons-extended")
    implementation("androidx.lifecycle:lifecycle-viewmodel-compose:2.11.1")
    implementation("androidx.lifecycle:lifecycle-runtime-compose:2.11.1")
    implementation("androidx.work:work-runtime:2.12.0")
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.json:json:20261213")
    androidTestImplementation(composeBom)
    androidTestImplementation("androidx.test:runner:1.7.0")
    androidTestImplementation("androidx.compose.ui:ui-test-junit4")
}
