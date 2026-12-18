#!/usr/bin/env bash
# check.sh <package> <label>: opens the app from the launcher, then taps Start fresh if Welcome shows (else the first
# of Settings, Alarms or a tab), and says whether the screen changed. Keeps the dumps, pictures and logcat.
pkg="$1"; label="$2"; out="out/$label"; mkdir -p "$out"
adb logcat -c
adb shell monkey -p "$pkg" -c android.intent.category.LAUNCHER 1 >/dev/null 2>&1
sleep 12
pid1=$(adb shell pidof "$pkg" | tr -d '\r')
adb shell uiautomator dump /sdcard/a.xml >/dev/null 2>&1; adb pull /sdcard/a.xml "$out/before.xml" >/dev/null 2>&1
adb exec-out screencap -p > "$out/before.png"
res="nothing to tap"
for word in "start fresh" "settings" "timer" "world"; do
  if xy=$(python3 tap.py "$out/before.xml" "$word"); then
    adb shell input tap $xy; sleep 6
    adb shell uiautomator dump /sdcard/b.xml >/dev/null 2>&1; adb pull /sdcard/b.xml "$out/after.xml" >/dev/null 2>&1
    adb exec-out screencap -p > "$out/after.png"
    if cmp -s <(sed 's/bounds="[^"]*"//g' "$out/before.xml") <(sed 's/bounds="[^"]*"//g' "$out/after.xml"); then res="tapped '$word': NOTHING CHANGED"; else res="tapped '$word': the screen changed"; fi
    break
  fi
done
pid2=$(adb shell pidof "$pkg" | tr -d '\r')
adb logcat -d > "$out/logcat.txt"
echo "$label: $res (pid $pid1 -> $pid2)" | tee -a out/summary.txt
