#!/usr/bin/env bash
# Camera with a camera (the emulator's emulated one): the released 0.21.1 and the 17 Dec debug, fresh, from the
# launcher, nothing granted; then the same with the camera allowed before the first start.
set -u
mkdir -p out
x86() { find "$1" -name '*x86_64*.apk' | head -1; }
start() { adb install -r "$1" > /dev/null 2>&1 || echo "install failed: $1" | tee -a out/summary.txt; }
adb uninstall org.plentysoftware.camera >/dev/null 2>&1; start "$(ls apks/plenty-camera-*x86_64.apk)"; bash check.sh org.plentysoftware.camera A-camera-0.21.1-fresh
adb uninstall org.plentysoftware.camera.debug >/dev/null 2>&1; start "$(x86 apks/cameradbg)"; bash check.sh org.plentysoftware.camera.debug B-camera-debug-fresh
adb uninstall org.plentysoftware.camera.debug >/dev/null 2>&1; start "$(x86 apks/cameradbg)"; adb shell pm grant org.plentysoftware.camera.debug android.permission.CAMERA; bash check.sh org.plentysoftware.camera.debug C-camera-debug-camera-allowed
adb shell am force-stop org.plentysoftware.camera.debug; bash check.sh org.plentysoftware.camera.debug D-camera-debug-after-welcome
adb shell dumpsys window windows | grep -E "Window #|mOwnerUid|ty=|isVisible|mAttrs" | grep -i -B1 -A2 camera | head -60 > out/windows.txt
cat out/summary.txt
