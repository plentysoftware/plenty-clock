#!/usr/bin/env bash
# The phone's cases: debug builds fresh, a debug over an older debug that was set up, and 0.20.4 updated to 0.21.0.
set -u
mkdir -p out
x86() { find "$1" -name '*x86_64*.apk' | head -1; }
start() { adb install -r "$1" > /dev/null 2>&1 || echo "install failed: $1" | tee -a out/summary.txt; }
# A, B: fresh debug installs
adb uninstall org.plentysoftware.clock.debug >/dev/null 2>&1; start "$(x86 apks/clockdbg)"; bash check.sh org.plentysoftware.clock.debug A-clock-debug-fresh
adb uninstall org.plentysoftware.camera.debug >/dev/null 2>&1; start "$(x86 apks/cameradbg)"; bash check.sh org.plentysoftware.camera.debug B-camera-debug-fresh
# C: Clock debug of 15 Dec, set up, then the 17 Dec debug over it
adb uninstall org.plentysoftware.clock.debug >/dev/null 2>&1; start "$(x86 apks/clockold)"; bash check.sh org.plentysoftware.clock.debug C1-clock-old-debug
adb shell am force-stop org.plentysoftware.clock.debug; start "$(x86 apks/clockdbg)"; bash check.sh org.plentysoftware.clock.debug C2-clock-debug-over-old
# D: Camera debug of 16 Dec, set up, then the 17 Dec debug over it
adb uninstall org.plentysoftware.camera.debug >/dev/null 2>&1; start "$(x86 apks/cameraold)"; bash check.sh org.plentysoftware.camera.debug D1-camera-old-debug
adb shell am force-stop org.plentysoftware.camera.debug; start "$(x86 apks/cameradbg)"; bash check.sh org.plentysoftware.camera.debug D2-camera-debug-over-old
# E: Clock 0.20.4 (Kotlin), opened, then 0.21.0 over it
adb uninstall org.plentysoftware.clock >/dev/null 2>&1; start apks/old/plenty-clock-0.20.4.apk; bash check.sh org.plentysoftware.clock E1-clock-0.20.4
adb shell am force-stop org.plentysoftware.clock; start "$(ls apks/plenty-clock-*x86_64.apk)"; bash check.sh org.plentysoftware.clock E2-clock-0.21.0-over-0.20.4
# a second open of each, after a force stop (the tester's relaunch)
adb shell am force-stop org.plentysoftware.clock.debug; bash check.sh org.plentysoftware.clock.debug C3-clock-debug-relaunch
cat out/summary.txt
