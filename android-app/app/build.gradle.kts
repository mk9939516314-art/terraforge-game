plugins {
    id("com.android.application")
}

android {
    namespace = "com.terraforge.game"
    compileSdk = 36

    defaultConfig {
        applicationId = "com.terraforge.game"
        minSdk = 28
        targetSdk = 36
        versionCode = 1
        versionName = "0.1.0"

        ndk {
            abiFilters += listOf("arm64-v8a", "armeabi-v7a", "x86_64")
        }
    }

    signingConfigs {
        create("release") {
            val ksPath = System.getenv("TERRAFORGE_KEYSTORE")
            if (ksPath != null) {
                storeFile = file(ksPath)
                storePassword = System.getenv("TERRAFORGE_KEYSTORE_PASS") ?: ""
                keyAlias = System.getenv("TERRAFORGE_KEY_ALIAS") ?: "terraforge"
                keyPassword = System.getenv("TERRAFORGE_KEY_PASS") ?: ""
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            if (System.getenv("TERRAFORGE_KEYSTORE") != null) {
                signingConfig = signingConfigs.getByName("release")
            }
        }
    }

    packaging {
        jniLibs {
            useLegacyPackaging = false
        }
    }

    androidResources {
        noCompress += listOf("wav", "rgba", "bin")
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

dependencies {
    implementation(platform("org.jetbrains.kotlin:kotlin-bom:1.8.22"))
    implementation("androidx.appcompat:appcompat:1.7.0")
    implementation("androidx.core:core:1.13.1")
    implementation("androidx.games:games-activity:3.0.5")
}
