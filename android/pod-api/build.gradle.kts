plugins {
    alias(libs.plugins.android.library)
    alias(libs.plugins.kotlin.android)
    alias(libs.plugins.kotlin.compose)
    alias(libs.plugins.zl.detekt)
}

android {
    namespace = "dev.zlauncher.pod.api"
    compileSdk = 35

    defaultConfig {
        minSdk = 29
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    buildFeatures {
        compose = true
    }
}

kotlin {
    compilerOptions {
        jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17)
        // The bodies of the interface methods are JVM default methods: a Pod built before a method was added
        // (Pod.slots(Context)) gets its body instead of failing with AbstractMethodError. DefaultImpls stays for the
        // Pods built when the API had none.
        freeCompilerArgs.add("-Xjvm-default=all-compatibility")
    }
}

dependencies {
    api(project(":core:native"))
    api(project(":pod-ui"))

    implementation(platform(project(":pod-platform")))
    implementation(libs.compose.ui)
    implementation(libs.compose.foundation)
    implementation(libs.compose.material3)
    implementation(libs.kotlinx.coroutines.android)
    implementation(libs.androidx.core.ktx)
}
