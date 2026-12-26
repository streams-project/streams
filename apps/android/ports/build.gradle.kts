// Plain Kotlin. Nothing here may know it runs on Android.
plugins {
    id("org.jetbrains.kotlin.jvm")
}

// The addresses and the two version constants, which are no wire type and so not in the schema:
// contract-gen writes them as a file of their own (types/ContractMetadata.kt), copied in whole.
val metadata = tasks.register<Sync>("contractMetadata") {
    from(rootDir.resolve("../../platform/contract/generated/types/ContractMetadata.kt"))
    into(layout.buildDirectory.dir("generated/contract-metadata/contract"))
}

java {
    sourceCompatibility = JavaVersion.VERSION_17
    targetCompatibility = JavaVersion.VERSION_17
}

kotlin {
    compilerOptions { jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17 }
    sourceSets["main"].kotlin.srcDir(metadata.map { it.destinationDir.parentFile })
}

dependencies {
    api(project(":contract"))
    api("org.jetbrains.kotlinx:kotlinx-coroutines-core:1.11.0")
    testImplementation(kotlin("test"))
}

tasks.test { useJUnitPlatform() }
