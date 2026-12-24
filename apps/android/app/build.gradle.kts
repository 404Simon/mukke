import java.util.Properties

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.compose)
    alias(libs.plugins.kotlin.serialization)
    alias(libs.plugins.ksp)
}

val ABIS = listOf("arm64-v8a", "armeabi-v7a", "x86_64")

val keystore = Properties().apply {
    rootProject.file("keystore.properties").takeIf(File::exists)?.inputStream()?.use(::load)
}

val appVersion = providers.fileContents(rootProject.layout.projectDirectory.file("../../Cargo.toml")).asText.get()
    .lineSequence().first { it.startsWith("version = ") }.substringAfter('"').substringBefore('"')

android {
    namespace = "com.mukke.app"
    compileSdk {
        version = release(37) { minorApiLevel = 1 }
    }

    ndkVersion = "28.2.13676358"

    defaultConfig {
        applicationId = "com.mukke.app"
        minSdk = 26
        ndk.abiFilters += ABIS
        targetSdk = 36
        versionCode = appVersion.split(".").fold(0) { code, part -> code * 1000 + part.toInt() }
        versionName = appVersion
    }

    signingConfigs {
        if (keystore.isNotEmpty()) {
            create("release") {
                storeFile = rootProject.file(keystore.getProperty("storeFile"))
                storePassword = keystore.getProperty("storePassword")
                keyAlias = keystore.getProperty("keyAlias")
                keyPassword = keystore.getProperty("keyPassword")
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            signingConfig = signingConfigs.findByName("release") ?: signingConfigs.getByName("debug")
        }
    }

    buildFeatures.compose = true

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_21
        targetCompatibility = JavaVersion.VERSION_21
    }

    packaging.resources.excludes += "/META-INF/{AL2.0,LGPL2.1}"
}

val fonts = configurations.create("fonts") { isTransitive = false }

abstract class FontResources : DefaultTask() {
    @get:InputFiles
    @get:PathSensitive(PathSensitivity.NAME_ONLY)
    abstract val fonts: ConfigurableFileCollection

    @get:OutputDirectory
    abstract val output: DirectoryProperty

    @TaskAction
    fun copy() {
        val directory = output.dir("font").get().asFile.apply { mkdirs() }
        fonts.forEach { font ->
            font.copyTo(directory.resolve("${font.name.substringBefore("[").lowercase()}.ttf"), overwrite = true)
        }
    }
}

abstract class NativeLibraries @Inject constructor(private val process: ExecOperations) : DefaultTask() {
    @get:InputFiles
    @get:PathSensitive(PathSensitivity.RELATIVE)
    abstract val sources: ConfigurableFileCollection

    @get:Internal
    abstract val workspace: DirectoryProperty

    @get:Internal
    abstract val ndk: DirectoryProperty

    @get:Input
    abstract val abis: ListProperty<String>

    @get:Input
    abstract val minSdk: Property<Int>

    @get:OutputDirectory
    abstract val output: DirectoryProperty

    @TaskAction
    fun build() {
        process.exec {
            workingDir(workspace)
            environment("ANDROID_NDK_HOME", ndk.get().asFile.path)
            environment("CARGO_PROFILE_RELEASE_LTO", "fat")
            environment("CARGO_PROFILE_RELEASE_STRIP", "symbols")
            commandLine(listOf("cargo", "ndk", "--platform", minSdk.get().toString(), "-o", output.get().asFile.path))
            args(abis.get().flatMap { listOf("-t", it) } + listOf("build", "--release", "--locked", "-p", "eternal-jni"))
        }
    }
}

val nativeLibraries = tasks.register<NativeLibraries>("nativeLibraries") {
    val root = rootProject.layout.projectDirectory.dir("../..")
    workspace = root
    sources.from(root.file("Cargo.lock"), root.file("rust-toolchain.toml"), root.dir("crates/eternal-jni"))
    ndk = androidComponents.sdkComponents.ndkDirectory
    abis = ABIS
    minSdk = 26
}

val fontResources = tasks.register<FontResources>("fontResources") { fonts.from(configurations["fonts"]) }

androidComponents.onVariants { variant ->
    variant.sources.res?.addGeneratedSourceDirectory(fontResources, FontResources::output)
    variant.sources.jniLibs?.addGeneratedSourceDirectory(nativeLibraries, NativeLibraries::output)
}

dependencies {
    fonts(variantOf(libs.font.figtree) { artifactType("ttf") })
    fonts(variantOf(libs.font.sofia) { artifactType("ttf") })

    implementation(platform(libs.androidx.compose.bom))
    implementation(libs.androidx.activity.compose)
    implementation(libs.androidx.compose.foundation)
    implementation(libs.androidx.compose.material3)
    implementation(libs.androidx.compose.material3.adaptive)
    implementation(libs.androidx.core)
    implementation(libs.androidx.lifecycle.runtime.compose)
    implementation(libs.androidx.media3.datasource.okhttp)
    implementation(libs.androidx.media3.exoplayer)
    implementation(libs.androidx.media3.session)
    implementation(libs.androidx.navigation.compose)
    implementation(libs.androidx.room.ktx)
    implementation(libs.androidx.work)
    implementation(libs.coil.compose)
    implementation(libs.coil.network.okhttp)
    implementation(libs.kotlinx.coroutines.android)
    implementation(libs.kotlinx.serialization.json)
    implementation(libs.lucide)
    implementation(libs.okhttp)
    implementation(libs.qrcodegen)
    implementation(libs.reorderable)
    ksp(libs.androidx.room.compiler)

    testImplementation(libs.junit)
    testImplementation(libs.kotlinx.coroutines.test)
    testImplementation(libs.okhttp.mockwebserver)
}
