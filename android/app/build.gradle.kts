plugins {
    alias(libs.plugins.android.application)
}

// The release tag's version (`-PappVersion=1.2.3` from `android-v1.2.3`); versionCode 1.2.3 is 1002003, so each part stays
// under 1000 to keep codes rising.
val appVersion = providers.gradleProperty("appVersion").getOrElse("0.0.1")
val (major, minor, patch) = requireNotNull(Regex("""(\d{1,3})\.(\d{1,3})\.(\d{1,3})""").matchEntire(appVersion)) {
    "appVersion is major.minor.patch, each under 1000: $appVersion"
}.destructured.toList().map(String::toInt)
val env = { name: String -> providers.environmentVariable(name).orNull }

android {
    namespace = "tweakforme.impulse"
    compileSdk = 37

    defaultConfig {
        applicationId = "tweakforme.impulse"
        minSdk = 26
        targetSdk = 37
        versionName = appVersion
        versionCode = major * 1_000_000 + minor * 1_000 + patch
        buildConfigField("String", "FEED", "\"https://api.github.com/repos/tweak-for-me/impulse\"")
    }

    buildFeatures {
        buildConfig = true
    }

    signingConfigs {
        // CI's keystore; a local release build stays unsigned.
        env("ANDROID_KEYSTORE_FILE")?.let { path ->
            create("release") {
                storeFile = file(path)
                storePassword = env("ANDROID_KEYSTORE_PASSWORD")
                keyAlias = env("ANDROID_KEY_ALIAS")
                keyPassword = env("ANDROID_KEY_PASSWORD")
            }
        }
    }

    buildTypes {
        // A local copy of the releases' API to test an update between two debug builds (`-PupdateFeed=http://10.0.2.2:8000`).
        debug {
            providers.gradleProperty("updateFeed").orNull?.let { buildConfigField("String", "FEED", "\"$it\"") }
        }
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"))
            signingConfig = signingConfigs.findByName("release")
        }
    }

    lint {
        warningsAsErrors = true
        // New releases of a dependency are not this build's failure.
        disable += setOf("GradleDependency", "NewerVersionAvailable", "AndroidGradlePluginVersion")
    }
}

dependencies {
    implementation(libs.activity)
    implementation(libs.webkit)
    implementation(libs.zxing)
    testImplementation(libs.junit)
    // Android's own org.json is a stub in JVM tests.
    testImplementation(libs.json)
}
