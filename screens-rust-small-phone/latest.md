# screens-rust-small-phone: success

- commit: fcc14d2a8348b9d0db8f373e54544646bf8da336
- ref: rust
- run: https://github.com/plentysoftware/plenty-clock/actions/runs/49954881172
- time: 2026-12-17T02:23:30Z

## Errors
```
```
## End of the log
```
   Compiling plenty-clock v0.21.0 (/home/runner/work/plenty-clock/plenty-clock/crates/app)
   Compiling plenty-shell v0.12.0 (/home/runner/work/plenty-clock/plenty-clock/plenty-core/crates/plenty-shell)
   Compiling i-slint-backend-selector v1.20.0 (/home/runner/work/_temp/slint/internal/backends/selector)
   Compiling plenty-store v0.12.0 (/home/runner/work/plenty-clock/plenty-clock/plenty-core/crates/plenty-store)
   Compiling plenty-backup v0.12.0 (/home/runner/work/plenty-clock/plenty-clock/plenty-core/crates/plenty-backup)
   Compiling clock v0.21.0 (/home/runner/work/plenty-clock/plenty-clock/crates/clock)
   Compiling slint v1.20.0 (/home/runner/work/_temp/slint/api/rs/slint)
   Compiling clock-logic v0.21.0 (/home/runner/work/plenty-clock/plenty-clock/crates/logic)
    Finished `release` profile [optimized] target(s) in 1m 31s
     Copying libraries to /home/runner/work/plenty-clock/plenty-clock/crates/app/jniLibs
To honour the JVM settings for this build a single-use Daemon process will be forked. For more on this, please refer to https://docs.gradle.org/9.8.2/userguide/gradle_daemon.html#sec:disabling_the_daemon in the Gradle documentation.
Daemon will be stopped at the end of the build 
> Task :app:preBuild UP-TO-DATE
> Task :app:preDebugBuild UP-TO-DATE
> Task :app:mergeDebugNativeDebugMetadata NO-SOURCE
> Task :app:generateDebugResources
> Task :app:packageDebugResources
> Task :shell:preBuild UP-TO-DATE
> Task :shell:preDebugBuild UP-TO-DATE
> Task :shell:processDebugNavigationResources
> Task :app:processDebugNavigationResources
> Task :shell:generateDebugResources
> Task :shell:packageDebugResources
> Task :shell:javaPreCompileDebug
> Task :app:generateDebugAssets UP-TO-DATE
> Task :shell:generateDebugAssets UP-TO-DATE
> Task :app:javaPreCompileDebug
> Task :shell:parseDebugLocalResources
> Task :shell:mergeDebugAssets
> Task :app:parseDebugLocalResources
> Task :shell:generateDebugRFile
> Task :app:mergeDebugAssets
> Task :app:generateDebugRFile
> Task :shell:compileDebugKotlin NO-SOURCE
> Task :shell:compileDebugJavaWithJavac
> Task :app:compressDebugAssets
> Task :shell:bundleLibCompileToJarDebug
> Task :app:generateDebugGlobalSynthetics
> Task :app:compileDebugKotlin NO-SOURCE
> Task :app:compileDebugJavaWithJavac
> Task :app:compressDebugJavaRes NO-SOURCE
> Task :shell:compressDebugJavaRes NO-SOURCE
> Task :app:mergeDebugJavaResource
> Task :app:desugarDebugFileDependencies
> Task :app:checkDebugDuplicateClasses
> Task :shell:bundleLibRuntimeToDirDebug
> Task :shell:writeDebugAarMetadata
> Task :app:mapDebugSourceSetPaths
> Task :app:checkDebugAarMetadata
> Task :app:compileDebugNavigationResources
> Task :app:createDebugCompatibleScreenManifests
> Task :app:extractDeepLinksDebug
> Task :shell:extractDeepLinksDebug
> Task :app:mergeLibDexDebug
> Task :shell:mapDebugSourceSetPaths
> Task :shell:compileDebugLibraryResources
> Task :app:mergeDebugResources

> Task :shell:processDebugManifest
/home/runner/work/plenty-clock/plenty-clock/plenty-core/crates/plenty-shell/android/src/main/AndroidManifest.xml:79:9-80:96 Warning:
	activity#com.journeyapps.barcodescanner.CaptureActivity@android:screenOrientation was tagged at AndroidManifest.xml:79 to replace other declarations but no other declaration present

> Task :app:mergeDebugJniLibFolders

> Task :app:processDebugMainManifest
/home/runner/work/plenty-clock/plenty-clock/android/app/src/main/AndroidManifest.xml:41:37-70 Warning:
	android:extractNativeLibs should not be specified in this source AndroidManifest.xml file. See https://d.android.com/guide/topics/manifest/application-element#extractNativeLibs for more information.
The AGP Upgrade Assistant can remove the attribute from the AndroidManifest.xml file and update the build file accordingly. See https://d.android.com/studio/build/agp-upgrade-assistant for more information.

> Task :app:processDebugManifest
> Task :shell:mergeDebugJniLibFolders
> Task :shell:mergeDebugNativeLibs NO-SOURCE
> Task :shell:copyDebugJniLibsProjectOnly
> Task :app:mergeExtDexDebug
> Task :app:mergeDebugNativeLibs
> Task :app:validateSigningDebug
> Task :app:writeDebugAppMetadata
> Task :app:writeDebugSigningConfigVersions
> Task :shell:stripDebugDebugSymbols NO-SOURCE
> Task :shell:checkDebugAarMetadata
> Task :shell:copyDebugJniLibsProjectAndLocalJars
> Task :app:processDebugManifestForPackage

> Task :app:stripDebugDebugSymbols
Unable to strip the following libraries, packaging them as they are: libplenty_clock.so. Run with --info option to learn more.

> Task :app:processDebugResources
> Task :shell:extractDebugAnnotations
> Task :app:dexBuilderDebug
> Task :shell:extractDeepLinksForAarDebug
> Task :shell:mergeDebugGeneratedProguardFiles
> Task :app:mergeProjectDexDebug
> Task :shell:mergeDebugConsumerProguardFiles
> Task :shell:prepareDebugArtProfile
> Task :shell:prepareLintJarForPublish
> Task :shell:mergeDebugJavaResource
> Task :shell:syncDebugLibJars
> Task :shell:bundleDebugAar
> Task :shell:assembleDebug

> Task :app:packageDebug
There are no .so files available to package in the APK for arm64-v8a.
There are no .so files available to package in the APK for armeabi-v7a.

> Task :app:createDebugApkListingFileRedirect
> Task :app:assembleDebug
gradle/actions: Writing build results to /home/runner/work/_temp/.gradle-actions/build-results/__run_4-1797472988618.json

[Incubating] Problems report is available at: file:///home/runner/work/plenty-clock/plenty-clock/android/build/reports/problems/problems-report.html

Deprecated Gradle features were used in this build, making it incompatible with Gradle 10.

You can use '--warning-mode all' to show the individual deprecation warnings and determine if they come from your own scripts or plugins.

For more on this, please refer to https://docs.gradle.org/9.8.2/userguide/command_line_interface.html#sec:command_line_warnings in the Gradle documentation.

BUILD SUCCESSFUL in 1m 10s
63 actionable tasks: 63 executed
Consider enabling configuration cache to speed up this build: https://docs.gradle.org/9.8.2/userguide/configuration_cache_enabling.html
68 screenshots, 0 problems: out/report.md
```
