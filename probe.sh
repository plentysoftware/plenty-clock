#!/usr/bin/env bash
# probe.sh <apk> <package> <label> <mode: phone|screens>
apk="$1"; pkg="$2"; label="$3"; mode="$4"; out="out/$label-$mode"; mkdir -p "$out"
adb uninstall "$pkg" >/dev/null 2>&1 || true
adb install -r "$apk" > "$out/install.txt" 2>&1 || { echo "$label $mode: install failed" >> out/summary.txt; return 0 2>/dev/null || exit 0; }
if [ "$mode" = screens ]; then
  adb shell pm grant "$pkg" android.permission.POST_NOTIFICATIONS || true
  printf '%s\n' "<?xml version='1.0' encoding='utf-8' standalone='yes' ?>" '<map>' '    <boolean name="plenty_screenshots_asked" value="true" />' '    <boolean name="plenty_secure_screen" value="false" />' '</map>' > /tmp/p.xml
  adb push /tmp/p.xml /data/local/tmp/p.xml >/dev/null; adb shell chmod 644 /data/local/tmp/p.xml
  adb shell "run-as $pkg sh -c 'mkdir -p shared_prefs && cp /data/local/tmp/p.xml shared_prefs/Prefs.xml'" || true
fi
adb logcat -c
adb shell monkey -p "$pkg" -c android.intent.category.LAUNCHER 1 >/dev/null 2>&1
sleep 12
pid1=$(adb shell pidof "$pkg" | tr -d '\r')
adb shell dumpsys activity activities | grep -E "topResumedActivity|mResumedActivity" > "$out/top-before.txt"
adb shell uiautomator dump /sdcard/a.xml >/dev/null 2>&1; adb pull /sdcard/a.xml "$out/before.xml" >/dev/null 2>&1
adb exec-out screencap -p > "$out/before.png"
res="no Start fresh on screen"
if xy=$(python3 tap.py "$out/before.xml" "start fresh"); then
  adb shell input tap $xy; sleep 6
  adb shell uiautomator dump /sdcard/b.xml >/dev/null 2>&1; adb pull /sdcard/b.xml "$out/after.xml" >/dev/null 2>&1
  adb exec-out screencap -p > "$out/after.png"
  if python3 tap.py "$out/after.xml" "start fresh" >/dev/null; then res="Start fresh DID NOTHING"; else res="Start fresh worked"; fi
fi
pid2=$(adb shell pidof "$pkg" | tr -d '\r')
adb logcat -d > "$out/logcat.txt"
grep -n -i -E "panick|RustPanic|FATAL|backtrace|android_main|$pkg|lib_name|Slint|plenty" "$out/logcat.txt" | head -300 > "$out/logcat-app.txt"
echo "$label $mode: $res (pid before tap '$pid1', after '$pid2')" | tee -a out/summary.txt
