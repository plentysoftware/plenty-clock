#!/usr/bin/env bash
# The 0.22.0 debug builds of Clock and Camera, fresh, from the launcher, nothing granted (the phone check's case),
# then Camera with the camera allowed, then each opened again after a force stop.
set -u
mkdir -p out
x86() { find "$1" -name '*x86_64*.apk' | head -1; }
start() { adb install -r "$1" > /dev/null 2>&1 || echo "install failed: $1" | tee -a out/summary.txt; }
adb uninstall org.plentysoftware.clock.debug >/dev/null 2>&1; start "$(x86 apks/clock022)"; bash check.sh org.plentysoftware.clock.debug A-clock-0.22.0-fresh
adb shell am force-stop org.plentysoftware.clock.debug; bash check.sh org.plentysoftware.clock.debug B-clock-0.22.0-again
adb uninstall org.plentysoftware.camera.debug >/dev/null 2>&1; start "$(x86 apks/camera022)"; bash check.sh org.plentysoftware.camera.debug C-camera-0.22.0-fresh
adb uninstall org.plentysoftware.camera.debug >/dev/null 2>&1; start "$(x86 apks/camera022)"; adb shell pm grant org.plentysoftware.camera.debug android.permission.CAMERA; bash check.sh org.plentysoftware.camera.debug D-camera-0.22.0-camera-allowed
adb shell am force-stop org.plentysoftware.camera.debug; bash check.sh org.plentysoftware.camera.debug E-camera-0.22.0-again
cat out/summary.txt
