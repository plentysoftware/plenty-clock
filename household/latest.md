# household: cancelled

- commit: b449e1d5811476ca4c4b2f734e3fe3da9f3940d8
- ref: main
- run: https://github.com/plentysoftware/plenty-clock/actions/runs/49284059515
- time: 2026-12-14T12:21:23Z

## Errors
```
```
## End of the log
```
w: file:///home/runner/work/plenty-clock/plenty-clock/app/src/main/kotlin/org/plentysoftware/clock/MainActivity.kt:681:13 Expression is unused.
w: file:///home/runner/work/plenty-clock/plenty-clock/app/src/main/kotlin/org/plentysoftware/clock/MainActivity.kt:692:13 Expression is unused.
w: file:///home/runner/work/plenty-clock/plenty-clock/app/src/main/kotlin/org/plentysoftware/clock/MainActivity.kt:891:82 'static field SOFT_INPUT_ADJUST_RESIZE: Int' is deprecated. Deprecated in Java.
w: file:///home/runner/work/plenty-clock/plenty-clock/app/src/main/kotlin/org/plentysoftware/clock/MainActivity.kt:1150:82 'static field SOFT_INPUT_ADJUST_RESIZE: Int' is deprecated. Deprecated in Java.
w: file:///home/runner/work/plenty-clock/plenty-clock/app/src/main/kotlin/org/plentysoftware/clock/MainActivity.kt:1241:150 'static field SOFT_INPUT_ADJUST_RESIZE: Int' is deprecated. Deprecated in Java.
w: file:///home/runner/work/plenty-clock/plenty-clock/app/src/main/kotlin/org/plentysoftware/clock/RingParts.kt:59:56 'field scaledDensity: Float' is deprecated. Deprecated in Java.
w: file:///home/runner/work/plenty-clock/plenty-clock/app/src/main/kotlin/org/plentysoftware/clock/Ringing.kt:226:44 Unnecessary safe call on a non-null receiver of type 'Intent'.
w: file:///home/runner/work/plenty-clock/plenty-clock/app/src/main/kotlin/org/plentysoftware/clock/Ringing.kt:226:97 Unnecessary safe call on a non-null receiver of type 'Intent'.
w: file:///home/runner/work/plenty-clock/plenty-clock/app/src/main/kotlin/org/plentysoftware/clock/Ringing.kt:633:70 The corresponding parameter in the supertype 'BaseSimpleActivity' is named 'resultData'. This may cause problems when calling this function with named arguments.

> Task :app:compileFossDebugJavaWithJavac
> Task :app:compressFossDebugJavaRes
> Task :app:mergeFossDebugJavaResource
> Task :app:dexBuilderFossDebug
> Task :app:mergeProjectDexFossDebug
> Task :app:mergeLibDexFossDebug
> Task :app:packageFossDebug
> Task :app:createFossDebugApkListingFileRedirect
> Task :app:assembleFossDebug
gradle/actions: Writing build results to /home/runner/work/_temp/.gradle-actions/build-results/__run_2-1797250645258.json

[Incubating] Problems report is available at: file:///home/runner/work/plenty-clock/plenty-clock/build/reports/problems/problems-report.html

Deprecated Gradle features were used in this build, making it incompatible with Gradle 10.

You can use '--warning-mode all' to show the individual deprecation warnings and determine if they come from your own scripts or plugins.

For more on this, please refer to https://docs.gradle.org/9.8.2/userguide/command_line_interface.html#sec:command_line_warnings in the Gradle documentation.

BUILD SUCCESSFUL in 2m 40s
62 actionable tasks: 62 executed
Consider enabling configuration cache to speed up this build: https://docs.gradle.org/9.8.2/userguide/configuration_cache_enabling.html
To honour the JVM settings for this build a single-use Daemon process will be forked. For more on this, please refer to https://docs.gradle.org/9.8.2/userguide/gradle_daemon.html#sec:disabling_the_daemon in the Gradle documentation.
Daemon will be stopped at the end of the build 
Type-safe project accessors is an incubating feature.

> Configure project :app
WARNING: The option setting 'android.enableJetifier=true' is deprecated.
The current default is 'false'.
It will be removed in version 10.0 of the Android Gradle plugin.
Add android.sync.suppressAgpWarnings=UNSUPPORTED_PROJECT_OPTION_USE to the gradle.properties file to suppress this warning.

> Configure project :plenty-apps:commons
WARNING: The option setting 'android.enableJetifier=true' is deprecated.
The current default is 'false'.
It will be removed in version 10.0 of the Android Gradle plugin.
Add android.sync.suppressAgpWarnings=UNSUPPORTED_PROJECT_OPTION_USE to the gradle.properties file to suppress this warning.

> Task :plenty-apps:commons:preBuild UP-TO-DATE
> Task :app:preBuild UP-TO-DATE
> Task :plenty-apps:commons:preDebugBuild UP-TO-DATE
> Task :app:preFossDebugBuild UP-TO-DATE
> Task :app:mergeFossDebugNativeDebugMetadata NO-SOURCE
> Task :plenty-apps:commons:generateDebugResources
> Task :app:dataBindingMergeDependencyArtifactsFossDebug
> Task :app:generateFossDebugResources
> Task :app:packageFossDebugResources
> Task :app:generateFossDebugBuildConfig
> Task :app:generateFossDebugAssets UP-TO-DATE
> Task :app:javaPreCompileFossDebug
> Task :plenty-apps:commons:packageDebugResources
> Task :plenty-apps:commons:processDebugNavigationResources
> Task :plenty-apps:commons:dataBindingMergeDependencyArtifactsDebug
> Task :app:generateFossDebugGlobalSynthetics
> Task :plenty-apps:commons:generateDebugAssets UP-TO-DATE
> Task :plenty-apps:commons:javaPreCompileDebug
> Task :plenty-apps:commons:mergeDebugAssets
> Task :plenty-apps:commons:writeDebugAarMetadata
> Task :plenty-apps:commons:extractDeepLinksDebug
> Task :plenty-apps:commons:mapDebugSourceSetPaths
> Task :plenty-apps:commons:mergeDebugJniLibFolders
> Task :plenty-apps:commons:mergeDebugNativeLibs NO-SOURCE

> Task :plenty-apps:commons:processDebugManifest
/home/runner/work/plenty-clock/plenty-clock/.household/plenty-connect/android/plenty-apps/commons/src/main/AndroidManifest.xml:70:5-72:31 Warning:
	uses-permission#${applicationId}.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION was tagged at AndroidManifest.xml:70 to remove other declarations but no other declaration present
/home/runner/work/plenty-clock/plenty-clock/.household/plenty-connect/android/plenty-apps/commons/src/main/AndroidManifest.xml:75:5-77:31 Warning:
	uses-permission#com.samsung.android.providers.context.permission.WRITE_USE_APP_FEATURE_SURVEY was tagged at AndroidManifest.xml:75 to remove other declarations but no other declaration present
/home/runner/work/plenty-clock/plenty-clock/.household/plenty-connect/android/plenty-apps/commons/src/main/AndroidManifest.xml:118:9-121:57 Warning:
	activity#com.journeyapps.barcodescanner.CaptureActivity@android:screenOrientation was tagged at AndroidManifest.xml:118 to replace other declarations but no other declaration present

> Task :plenty-apps:commons:parseDebugLocalResources
> Task :plenty-apps:commons:copyDebugJniLibsProjectOnly
> Task :plenty-apps:commons:compileDebugLibraryResources
> Task :plenty-apps:commons:dataBindingGenBaseClassesDebug
> Task :plenty-apps:commons:generateDebugRFile
> Task :app:processFossDebugNavigationResources
> Task :app:parseFossDebugLocalResources
> Task :app:mergeFossDebugAssets
> Task :app:compressFossDebugAssets
> Task :app:generateFossDebugRFile
> Task :app:mergeFossDebugResources
> Task :app:checkFossDebugDuplicateClasses
> Task :app:dataBindingGenBaseClassesFossDebug
> Task :app:desugarFossDebugFileDependencies
> Task :app:mapFossDebugSourceSetPaths
> Task :app:checkFossDebugAarMetadata
> Task :app:compileFossDebugNavigationResources
> Task :app:createFossDebugCompatibleScreenManifests
> Task :app:extractDeepLinksFossDebug

> Task :app:processFossDebugMainManifest
/home/runner/work/plenty-clock/plenty-clock/.household/plenty-connect/android/app/src/main/AndroidManifest.xml Warning:
	uses-permission#com.samsung.android.providers.context.permission.WRITE_USE_APP_FEATURE_SURVEY was tagged at AndroidManifest.xml:0 to remove other declarations but no other declaration present

> Task :app:processFossDebugManifest
> Task :app:mergeFossDebugJniLibFolders
> Task :app:processFossDebugManifestForPackage
> Task :app:mergeFossDebugNativeLibs
> Task :app:validateSigningFossDebug
> Task :app:writeFossDebugAppMetadata
> Task :app:writeFossDebugSigningConfigVersions

> Task :app:stripFossDebugDebugSymbols
Unable to strip the following libraries, packaging them as they are: libandroidx.graphics.path.so. Run with --info option to learn more.

> Task :app:processFossDebugResources
> Task :app:mergeExtDexFossDebug
> Task :plenty-apps:commons:kspDebugKotlin
> Task :plenty-apps:commons:compileDebugKotlin
```
