# screens-rust: failure

- commit: c46a3a7281f7872f1b238635b171d3450ba26ea7
- ref: rust
- run: https://github.com/plentysoftware/plenty-clock/actions/runs/49907478754
- time: 2026-12-16T21:24:10Z

## Errors
```
FAILURE: Build failed with an exception.

* What went wrong:
A problem occurred configuring root project 'plenty-clock'.
> Could not resolve all artifacts for configuration 'classpath'.
   > Could not resolve org.jetbrains.kotlin:kotlin-stdlib:2.4.10.
     Required by:
```
## End of the log
```
         buildscript of root project 'plenty-clock' > com.android.application:com.android.application.gradle.plugin:9.5.1 > com.android.tools.build:gradle:9.5.1 > com.android.tools.build:gradle-api:9.5.1
         buildscript of root project 'plenty-clock' > com.android.application:com.android.application.gradle.plugin:9.5.1 > com.android.tools.build:gradle:9.5.1
         buildscript of root project 'plenty-clock' > com.android.application:com.android.application.gradle.plugin:9.5.1 > com.android.tools.build:gradle:9.5.1 > com.android.tools.lint:lint-typedef-remover:32.5.1
      > Could not resolve org.ow2.asm:asm:9.9.
         > Could not get resource 'https://repo.maven.apache.org/maven2/org/ow2/asm/asm/9.9/asm-9.9.pom'.
            > Could not GET 'https://repo.maven.apache.org/maven2/org/ow2/asm/asm/9.9/asm-9.9.pom'.
               > Received status code 429 from server: Too Many Requests
   > Could not resolve org.apache.httpcomponents:httpmime:4.5.6.
     Required by:
         buildscript of root project 'plenty-clock' > com.android.application:com.android.application.gradle.plugin:9.5.1 > com.android.tools.build:gradle:9.5.1
         buildscript of root project 'plenty-clock' > com.android.application:com.android.application.gradle.plugin:9.5.1 > com.android.tools.build:gradle:9.5.1 > com.android.tools:sdklib:32.5.1
         buildscript of root project 'plenty-clock' > com.android.application:com.android.application.gradle.plugin:9.5.1 > com.android.tools.build:gradle:9.5.1 > com.android.tools.analytics-library:crash:32.5.1
      > Could not resolve org.apache.httpcomponents:httpmime:4.5.6.
         > Could not get resource 'https://repo.maven.apache.org/maven2/org/apache/httpcomponents/httpmime/4.5.6/httpmime-4.5.6.pom'.
            > Could not GET 'https://repo.maven.apache.org/maven2/org/apache/httpcomponents/httpmime/4.5.6/httpmime-4.5.6.pom'.
               > Received status code 429 from server: Too Many Requests
   > Could not resolve commons-io:commons-io:2.16.1.
     Required by:
         buildscript of root project 'plenty-clock' > com.android.application:com.android.application.gradle.plugin:9.5.1 > com.android.tools.build:gradle:9.5.1
         buildscript of root project 'plenty-clock' > com.android.application:com.android.application.gradle.plugin:9.5.1 > com.android.tools.build:gradle:9.5.1 > androidx.databinding:databinding-compiler-common:9.5.1
      > Could not resolve commons-io:commons-io:2.16.1.
         > Could not get resource 'https://repo.maven.apache.org/maven2/commons-io/commons-io/2.16.1/commons-io-2.16.1.pom'.
            > Could not GET 'https://repo.maven.apache.org/maven2/commons-io/commons-io/2.16.1/commons-io-2.16.1.pom'.
               > Received status code 429 from server: Too Many Requests
   > Could not resolve org.ow2.asm:asm-commons:9.9.
     Required by:
         buildscript of root project 'plenty-clock' > com.android.application:com.android.application.gradle.plugin:9.5.1 > com.android.tools.build:gradle:9.5.1
         buildscript of root project 'plenty-clock' > com.android.application:com.android.application.gradle.plugin:9.5.1 > com.android.tools.build:gradle:9.5.1 > com.android.tools.build:builder:9.5.1
      > Could not resolve org.ow2.asm:asm-commons:9.9.
         > Could not get resource 'https://repo.maven.apache.org/maven2/org/ow2/asm/asm-commons/9.9/asm-commons-9.9.pom'.
            > Could not GET 'https://repo.maven.apache.org/maven2/org/ow2/asm/asm-commons/9.9/asm-commons-9.9.pom'.
               > Received status code 429 from server: Too Many Requests
   > Could not resolve org.ow2.asm:asm-util:9.9.
     Required by:
         buildscript of root project 'plenty-clock' > com.android.application:com.android.application.gradle.plugin:9.5.1 > com.android.tools.build:gradle:9.5.1
      > Could not resolve org.ow2.asm:asm-util:9.9.
         > Could not get resource 'https://repo.maven.apache.org/maven2/org/ow2/asm/asm-util/9.9/asm-util-9.9.pom'.
            > Could not GET 'https://repo.maven.apache.org/maven2/org/ow2/asm/asm-util/9.9/asm-util-9.9.pom'.
               > Received status code 429 from server: Too Many Requests
   > Could not resolve org.glassfish.jaxb:jaxb-runtime:2.3.2.
     Required by:
         buildscript of root project 'plenty-clock' > com.android.application:com.android.application.gradle.plugin:9.5.1 > com.android.tools.build:gradle:9.5.1
         buildscript of root project 'plenty-clock' > com.android.application:com.android.application.gradle.plugin:9.5.1 > com.android.tools.build:gradle:9.5.1 > com.android.tools:sdk-common:32.5.1
         buildscript of root project 'plenty-clock' > com.android.application:com.android.application.gradle.plugin:9.5.1 > com.android.tools.build:gradle:9.5.1 > com.android.tools:sdklib:32.5.1
         buildscript of root project 'plenty-clock' > com.android.application:com.android.application.gradle.plugin:9.5.1 > com.android.tools.build:gradle:9.5.1 > com.android.tools:repository:32.5.1
         buildscript of root project 'plenty-clock' > com.android.application:com.android.application.gradle.plugin:9.5.1 > com.android.tools.build:gradle:9.5.1 > androidx.databinding:databinding-compiler-common:9.5.1
      > Could not resolve org.glassfish.jaxb:jaxb-runtime:2.3.2.
         > Could not get resource 'https://repo.maven.apache.org/maven2/org/glassfish/jaxb/jaxb-runtime/2.3.2/jaxb-runtime-2.3.2.pom'.
            > Could not GET 'https://repo.maven.apache.org/maven2/org/glassfish/jaxb/jaxb-runtime/2.3.2/jaxb-runtime-2.3.2.pom'.
               > Received status code 429 from server: Too Many Requests
   > Could not resolve net.sf.jopt-simple:jopt-simple:4.9.
     Required by:
         buildscript of root project 'plenty-clock' > com.android.application:com.android.application.gradle.plugin:9.5.1 > com.android.tools.build:gradle:9.5.1
      > Could not resolve net.sf.jopt-simple:jopt-simple:4.9.
         > Could not get resource 'https://repo.maven.apache.org/maven2/net/sf/jopt-simple/jopt-simple/4.9/jopt-simple-4.9.pom'.
            > Could not GET 'https://repo.maven.apache.org/maven2/net/sf/jopt-simple/jopt-simple/4.9/jopt-simple-4.9.pom'.
               > Received status code 429 from server: Too Many Requests
   > Could not resolve org.jetbrains.kotlin:kotlin-gradle-plugin:2.2.10.
     Required by:
         buildscript of root project 'plenty-clock' > com.android.application:com.android.application.gradle.plugin:9.5.1 > com.android.tools.build:gradle:9.5.1
      > Could not resolve org.jetbrains.kotlin:kotlin-gradle-plugin:2.2.10.
         > Could not get resource 'https://repo.maven.apache.org/maven2/org/jetbrains/kotlin/kotlin-gradle-plugin/2.2.10/kotlin-gradle-plugin-2.2.10.pom'.
            > Could not GET 'https://repo.maven.apache.org/maven2/org/jetbrains/kotlin/kotlin-gradle-plugin/2.2.10/kotlin-gradle-plugin-2.2.10.pom'.
               > Received status code 429 from server: Too Many Requests
   > Could not resolve com.google.protobuf:protobuf-java:3.25.5.
     Required by:
         buildscript of root project 'plenty-clock' > com.android.application:com.android.application.gradle.plugin:9.5.1 > com.android.tools.build:gradle:9.5.1
         buildscript of root project 'plenty-clock' > com.android.application:com.android.application.gradle.plugin:9.5.1 > com.android.tools.build:gradle:9.5.1 > com.android.tools.ddms:ddmlib:32.5.1
         buildscript of root project 'plenty-clock' > com.android.application:com.android.application.gradle.plugin:9.5.1 > com.android.tools.build:gradle:9.5.1 > com.android.tools:sdk-common:32.5.1
         buildscript of root project 'plenty-clock' > com.android.application:com.android.application.gradle.plugin:9.5.1 > com.android.tools.build:gradle:9.5.1 > com.android.tools.build:aaptcompiler:9.5.1
         buildscript of root project 'plenty-clock' > com.android.application:com.android.application.gradle.plugin:9.5.1 > com.android.tools.build:gradle:9.5.1 > com.android.tools.build:builder:9.5.1 > com.android.tools.analytics-library:tracker:32.5.1
         buildscript of root project 'plenty-clock' > com.android.application:com.android.application.gradle.plugin:9.5.1 > com.android.tools.build:gradle:9.5.1 > com.android.tools.build:aapt2-proto:9.5.1-16666295
         buildscript of root project 'plenty-clock' > com.android.application:com.android.application.gradle.plugin:9.5.1 > com.android.tools.build:gradle:9.5.1 > com.android.tools.analytics-library:shared:32.5.1 > com.android.tools.analytics-library:protos:32.5.1
      > Could not resolve com.google.protobuf:protobuf-java:3.25.5.
         > Could not get resource 'https://repo.maven.apache.org/maven2/com/google/protobuf/protobuf-java/3.25.5/protobuf-java-3.25.5.pom'.
            > Could not GET 'https://repo.maven.apache.org/maven2/com/google/protobuf/protobuf-java/3.25.5/protobuf-java-3.25.5.pom'.
               > Received status code 429 from server: Too Many Requests
   > Could not resolve com.google.protobuf:protobuf-java-util:3.25.5.
     Required by:
         buildscript of root project 'plenty-clock' > com.android.application:com.android.application.gradle.plugin:9.5.1 > com.android.tools.build:gradle:9.5.1
      > Could not resolve com.google.protobuf:protobuf-java-util:3.25.5.
         > Could not get resource 'https://repo.maven.apache.org/maven2/com/google/protobuf/protobuf-java-util/3.25.5/protobuf-java-util-3.25.5.pom'.
            > Could not GET 'https://repo.maven.apache.org/maven2/com/google/protobuf/protobuf-java-util/3.25.5/protobuf-java-util-3.25.5.pom'.
               > Received status code 429 from server: Too Many Requests
   > Could not resolve com.google.code.gson:gson:2.11.0.
     Required by:
         buildscript of root project 'plenty-clock' > com.android.application:com.android.application.gradle.plugin:9.5.1 > com.android.tools.build:gradle:9.5.1
         buildscript of root project 'plenty-clock' > com.android.application:com.android.application.gradle.plugin:9.5.1 > com.android.tools.build:gradle:9.5.1 > com.android.tools.build:builder:9.5.1
         buildscript of root project 'plenty-clock' > com.android.application:com.android.application.gradle.plugin:9.5.1 > com.android.tools.build:gradle:9.5.1 > com.android.tools.build:builder:9.5.1 > com.android.tools.build:manifest-merger:32.5.1
         buildscript of root project 'plenty-clock' > com.android.application:com.android.application.gradle.plugin:9.5.1 > com.android.tools.build:gradle:9.5.1 > com.android.tools:sdk-common:32.5.1
         buildscript of root project 'plenty-clock' > com.android.application:com.android.application.gradle.plugin:9.5.1 > com.android.tools.build:gradle:9.5.1 > com.android.tools:sdklib:32.5.1
         buildscript of root project 'plenty-clock' > com.android.application:com.android.application.gradle.plugin:9.5.1 > com.android.tools.build:gradle:9.5.1 > com.android.tools.analytics-library:shared:32.5.1
         buildscript of root project 'plenty-clock' > com.android.application:com.android.application.gradle.plugin:9.5.1 > com.android.tools.build:gradle:9.5.1 > androidx.databinding:databinding-compiler-common:9.5.1
      > Could not resolve com.google.code.gson:gson:2.11.0.
         > Could not get resource 'https://repo.maven.apache.org/maven2/com/google/code/gson/gson/2.11.0/gson-2.11.0.pom'.
            > Could not GET 'https://repo.maven.apache.org/maven2/com/google/code/gson/gson/2.11.0/gson-2.11.0.pom'.
               > Received status code 429 from server: Too Many Requests
   > Could not resolve com.google.crypto.tink:tink:1.7.0.
     Required by:
         buildscript of root project 'plenty-clock' > com.android.application:com.android.application.gradle.plugin:9.5.1 > com.android.tools.build:gradle:9.5.1
      > Could not resolve com.google.crypto.tink:tink:1.7.0.
         > Could not get resource 'https://repo.maven.apache.org/maven2/com/google/crypto/tink/tink/1.7.0/tink-1.7.0.pom'.
            > Could not GET 'https://repo.maven.apache.org/maven2/com/google/crypto/tink/tink/1.7.0/tink-1.7.0.pom'.
               > Received status code 429 from server: Too Many Requests
   > Could not resolve org.tensorflow:tensorflow-lite-metadata:0.2.0.
     Required by:
         buildscript of root project 'plenty-clock' > com.android.application:com.android.application.gradle.plugin:9.5.1 > com.android.tools.build:gradle:9.5.1
      > Could not resolve org.tensorflow:tensorflow-lite-metadata:0.2.0.
         > Could not get resource 'https://repo.maven.apache.org/maven2/org/tensorflow/tensorflow-lite-metadata/0.2.0/tensorflow-lite-metadata-0.2.0.pom'.
            > Could not GET 'https://repo.maven.apache.org/maven2/org/tensorflow/tensorflow-lite-metadata/0.2.0/tensorflow-lite-metadata-0.2.0.pom'.
               > Received status code 429 from server: Too Many Requests
> There are 34 more failures with identical causes.

* Try:
> Run with --stacktrace option to get the stack trace.
> Run with --info or --debug option to get more log output.
> Run with --scan to get full insights from a Build Scan (powered by Develocity).
> Get more help at https://help.gradle.org.

BUILD FAILED in 12s
```
