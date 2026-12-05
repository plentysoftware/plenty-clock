#!/usr/bin/env python3
"""
Plenty Clock's own screen check, beside the shared one (plenty-apps/tools/screens.py, light and dark on one
phone): every tab, the alarm editor, Settings and the ringing screen (an alarm and a timer, over the lock screen)
on a small phone, a tablet, sideways, with large and largest text, and in dark mode with and without true black.
Screenshots and a report go to <out>. A debug build is needed (DebugCheck rings and fills in some things).

Usage: sizes.py <debug apk> <out dir>
"""
import os
import re
import subprocess
import sys
import time
import xml.etree.ElementTree as ET

APK, OUT = sys.argv[1], sys.argv[2]
SHOTS = os.path.join(OUT, "shots")
os.makedirs(SHOTS, exist_ok=True)
report, problems = [], []
n_shot = 0


def sh(*args, timeout=60):
    try:
        return subprocess.run(args, capture_output=True, text=True, timeout=timeout).stdout
    except (subprocess.TimeoutExpired, OSError):
        return ""


def adb(*args, timeout=60):
    return sh("adb", *args, timeout=timeout)


def shell(cmd, timeout=60):
    return adb("shell", cmd, timeout=timeout)


# the debug build's app ID (DebugCheck is only in debug builds)
PKG = os.environ.get("PLENTY_PKG", "org.plentysoftware.clock.debug")
CHECK = f"am broadcast -a org.plentysoftware.clock.debug.CHECK -p {PKG}"


def note(s):
    report.append(s)
    print(s, flush=True)


def shot(name):
    global n_shot
    n_shot += 1
    f = f"{n_shot:03d}-" + re.sub(r"[^a-z0-9]+", "-", name.lower()).strip("-")[:70] + ".png"
    with open(os.path.join(SHOTS, f), "wb") as out:
        subprocess.run(["adb", "exec-out", "screencap", "-p"], stdout=out, timeout=60)
    note(f"- {name}: `{f}`")


def dump():
    root = _dump_once()
    # the emulator's own "<app> isn't responding" dialog (its launcher, not Clock): Wait, and look again
    for n in nodes(root):
        if "isn't responding" in label(n):
            note(f"- (closed the emulator's \"{label(n)}\" dialog)")
            for w in nodes(root):
                if label(w) == "Wait":
                    tap(w)
                    break
            return _dump_once()
    return root


def _dump_once():
    shell("uiautomator dump /sdcard/ui.xml >/dev/null 2>&1", timeout=60)
    x = adb("exec-out", "cat", "/sdcard/ui.xml")
    try:
        return ET.fromstring(x[x.index("<?xml"):] if "<?xml" in x else x)
    except Exception:
        return None


def nodes(root):
    return [] if root is None else list(root.iter("node"))


def label(n):
    return (n.get("text") or "").strip() or (n.get("content-desc") or "").strip()


def bounds(n):
    m = re.findall(r"\d+", n.get("bounds") or "")
    return [int(v) for v in m] if len(m) == 4 else None


def tap(n):
    b = bounds(n)
    if b:
        shell(f"input tap {(b[0] + b[2]) // 2} {(b[1] + b[3]) // 2}")
        time.sleep(1.2)


def find(text, root=None):
    for n in nodes(root if root is not None else dump()):
        if label(n).lower() == text.lower() and n.get("package", "").startswith(PKG.split(".debug")[0]):
            return n
    return None


def crashed():
    out = adb("logcat", "-d", "-b", "crash")
    adb("logcat", "-c", "-b", "crash")
    return out.strip() if PKG in out else ""


def screen_size(root=None):
    """The screen as it is now, the right way round (wm size gives it upright, even sideways)."""
    root = root if root is not None else dump()
    for n in nodes(root):
        b = bounds(n)
        if b:
            return b[2], b[3]
    m = re.findall(r"(\d+)x(\d+)", shell("wm size"))
    return tuple(int(v) for v in m[-1]) if m else (1080, 2400)


def cut_off():
    """Text on screen that runs past the edge, or into the status or gesture bar: listed as problems."""
    root = dump()
    w, h = screen_size(root)
    found = []
    for n in nodes(root):
        if not n.get("package", "").startswith(PKG.split(".debug")[0]):
            continue
        b = bounds(n)
        t = (n.get("text") or "").strip()
        if not b or not t:
            continue
        if b[0] < 0 or b[2] > w + 1:
            found.append(f"'{t[:40]}' runs off the side ({b})")
    return found


def first_open():
    for _ in range(8):
        root = dump()
        hit = None
        for choice in ("Let's start", "I agree, carry on", "Start fresh", "Not now", "Got it", "Done", "OK",
                       "While using the app", "Allow"):
            hit = next((c for c in nodes(root) if label(c) == choice and c.get("clickable") == "true"), None) or find(choice, root)
            if hit is not None:
                break
        if hit is None:
            return
        tap(hit)


def open_tab(tab):
    shell(f"am start -n {PKG}/org.plentysoftware.clock.MainActivity --es tab {tab}")
    time.sleep(2.5)


def ring(what, name):
    """Rings over the lock screen (as an alarm does with the phone asleep), shoots it, then stops it."""
    shell("input keyevent KEYCODE_SLEEP")
    time.sleep(1.5)
    shell(f"{CHECK} --es do {what}")
    time.sleep(9)
    shot(f"{name}: ringing ({what.replace('ring_', '')})")
    for p in cut_off():
        problems.append(f"{name}, ringing {what}: {p}")
    root = dump()
    if find("Stop", root) is None and find("Slide to stop", root) is None:
        problems.append(f"{name}: no Stop button to be seen while the {what.replace('ring_', '')} rings")
    shell(f"{CHECK} --es do stop")
    time.sleep(1)
    shell("input keyevent KEYCODE_WAKEUP")
    shell("wm dismiss-keyguard")
    time.sleep(1)


def go_through(name):
    note(f"\n## {name}\n")
    for tab in ("alarms", "world", "timer", "stopwatch"):
        open_tab(tab)
        shot(f"{name}: {tab}")
        for p in cut_off():
            problems.append(f"{name}, {tab}: {p}")
    # the alarm editor: the + button on Alarms
    open_tab("alarms")
    # (an element without children counts as false: compare with None)
    add = find("New alarm")
    if add is not None:
        tap(add)
        time.sleep(1.5)
        shot(f"{name}: new alarm, which kind")
        wake = find("Wake-up alarm")
        if wake is not None:
            tap(wake)
            time.sleep(1.5)
        else:
            problems.append(f"{name}: the new-alarm choice has no Wake-up alarm")
        shot(f"{name}: new wake-up alarm")
        w, h = screen_size()
        for i in range(4):
            shell(f"input swipe {w // 2} {int(h * 0.8)} {w // 2} {int(h * 0.3)} 300")
            time.sleep(1)
            shot(f"{name}: new wake-up alarm (scrolled {i + 1})")
        for p in cut_off():
            problems.append(f"{name}, alarm editor: {p}")
        shell("input keyevent KEYCODE_BACK")
        time.sleep(1)
    else:
        problems.append(f"{name}: no + button for a new alarm")
    # the options on the Alarms tab
    opts = find("Options")
    if opts is not None:
        tap(opts)
        time.sleep(1)
        shot(f"{name}: alarm options")
        shell("input keyevent KEYCODE_BACK")
        time.sleep(1)
    shell(f"am start -n {PKG}/org.plentysoftware.clock.ClockSettingsActivity")
    time.sleep(2.5)
    shot(f"{name}: settings")
    for i in range(3):
        w, h = screen_size()
        shell(f"input swipe {w // 2} {int(h * 0.8)} {w // 2} {int(h * 0.25)} 300")
        time.sleep(1)
        shot(f"{name}: settings (scrolled {i + 1})")
    shell("input keyevent KEYCODE_BACK")
    ring("ring_alarm", name)
    ring("ring_timer", name)
    if name in EXTRAS:
        extras(name)
    crash = crashed()
    if crash:
        problems.append(f"CRASH ({name})\n```\n{crash[:3000]}\n```")


# the runs that also go through the extras (prove you're awake, nightstand, intervals, saved timers)
EXTRAS = ("phone, large text", "small phone", "tablet sideways, dark")


def extras(name):
    note(f"\n### {name}: extras\n")
    # prove you're awake: slide to stop, then the word to type
    for kind in ("type", "shake"):
        shell(f"{CHECK} --es do challenge --es kind {kind}")
        # asleep first, as for an alarm in the night (awake, Android shows a notification instead of the screen)
        shell("input keyevent KEYCODE_SLEEP")
        time.sleep(1.5)
        shell(f"{CHECK} --es do ring_alarm")
        time.sleep(9)
        root = dump()
        slide = find("Slide to stop", root)
        if slide is not None:
            b = bounds(slide)
            shell(f"input swipe {b[0] + (b[3] - b[1]) // 2} {(b[1] + b[3]) // 2} {b[2] - 10} {(b[1] + b[3]) // 2} 600")
            time.sleep(2)
            shot(f"{name}: prove you're awake ({kind})")
            for p in cut_off():
                problems.append(f"{name}, challenge {kind}: {p}")
            if "RingService" not in shell(f"dumpsys activity services {PKG}"):
                problems.append(f"{name}: sliding to stop stopped the alarm without the {kind} challenge")
        else:
            problems.append(f"{name}: no Slide to stop on the ringing screen")
        shell(f"{CHECK} --es do stop")
        time.sleep(1)
        shell("input keyevent KEYCODE_WAKEUP")
        shell("wm dismiss-keyguard")
        time.sleep(1)
    shell(f"{CHECK} --es do challenge --es kind off")
    # the nightstand
    shell(f"{CHECK} --es do nightstand")
    time.sleep(3)
    shot(f"{name}: nightstand")
    shell("input keyevent KEYCODE_BACK")
    time.sleep(1)
    # the interval timer, running
    shell(f"{CHECK} --es do intervals")
    open_tab("timer")
    w, h = screen_size()
    for i in range(2):
        shell(f"input swipe {w // 2} {int(h * 0.8)} {w // 2} {int(h * 0.25)} 300")
        time.sleep(1)
    shot(f"{name}: interval timer running")
    shell(f"{CHECK} --es do intervals_stop")
    # adding a saved timer (from the top of the Timer tab again)
    open_tab("timer")
    for i in range(2):
        shell(f"input swipe {w // 2} {int(h * 0.7)} {w // 2} {int(h * 0.45)} 300")
        time.sleep(1)
    plus = find("+ Add")
    if plus is not None:
        tap(plus)
        time.sleep(1.5)
        shot(f"{name}: add a saved timer")
        shell("input keyevent KEYCODE_BACK")
        time.sleep(1)
    else:
        problems.append(f"{name}: no + Add for saved timers")
    # the stopwatch, stopped, with Save in the middle row
    open_tab("stopwatch")
    shot(f"{name}: stopwatch")
    # doubled saved timers made one
    adb("logcat", "-c")
    shell(f"{CHECK} --es do doubles")
    time.sleep(2)
    log = adb("logcat", "-d", "-s", "PlentyCheck")
    if "doubles after=1" in log:
        note("- doubled saved timers: made one")
    else:
        problems.append(f"{name}: doubled saved timers weren't made one ({log.strip()[-200:]})")
    # the read-out's words
    adb("logcat", "-c")
    shell(f"{CHECK} --es do readout_words")
    time.sleep(6)
    words = [l.split("readout: ", 1)[1] for l in adb("logcat", "-d", "-s", "PlentyCheck").splitlines() if "readout: " in l]
    note("- morning read-out:\n" + "\n".join(f"  > {w}" for w in words))
    if not words:
        problems.append(f"{name}: the morning read-out had nothing to say")


def setup(size=None, density=None, font=1.0, rotation=0, dark=False, true_black=True):
    shell("wm size reset; wm density reset")
    if size:
        shell(f"wm size {size}")
    if density:
        shell(f"wm density {density}")
    shell(f"settings put system font_scale {font}")
    shell("settings put system accelerometer_rotation 0")
    shell(f"settings put system user_rotation {rotation}")
    shell(f"wm user-rotation lock {rotation}")
    shell(f"cmd uimode night {'yes' if dark else 'no'}")
    shell(f"{CHECK} --es do true_black --ez on {'true' if true_black else 'false'}")
    shell(f"am force-stop {PKG}")
    time.sleep(2)
    # started again from cold: wait past its start-up screen
    open_tab("alarms")
    time.sleep(4)


def wait_boot(limit=300):
    adb("wait-for-device", timeout=limit)
    end = time.time() + limit
    while time.time() < end:
        if shell("getprop sys.boot_completed").strip() == "1":
            return True
        time.sleep(5)
    return False


def unlocked_now():
    out = shell("dumpsys user")
    return "RUNNING_UNLOCKED" in out


def unlock():
    for attempt in range(4):
        shell("input keyevent KEYCODE_WAKEUP")
        time.sleep(1)
        shell("wm dismiss-keyguard")
        time.sleep(1)
        if attempt % 2:
            shell("input keyevent 82")
            time.sleep(1)
        w, h = screen_size()
        shell(f"input swipe {w // 2} {int(h * 0.85)} {w // 2} {int(h * 0.3)} 250")
        time.sleep(1.5)
        shell("input text 1111")
        time.sleep(0.5)
        shell("input keyevent 66")
        time.sleep(6)
        if unlocked_now():
            note("- unlocked with the PIN")
            return True
    return False


def locked_restart():
    """
    An alarm after a restart, before the phone is unlocked: a screen PIN, a one-off alarm a few minutes ahead,
    restart, and don't unlock. The plainer ringing screen must show and Stop must work; after unlocking, the
    one-off alarm is off in the list.
    """
    name = "restart, still locked"
    note(f"\n## {name}\n")
    shell("locksettings set-pin 1111")
    shell(f"{CHECK} --es do alarm_in --ei minutes 4")
    time.sleep(2)
    set_line = re.findall(r"alarm_in (\d+):(\d+)", adb("logcat", "-d", "-s", "PlentyCheck"))
    note(f"- alarm set for {set_line[-1][0]}:{int(set_line[-1][1]):02d}" if set_line else "- (alarm time not logged)")
    adb("reboot")
    time.sleep(10)
    if not wait_boot():
        problems.append(f"{name}: the emulator didn't start again")
        return
    note("- restarted, not unlocked")
    time.sleep(10)
    shot(f"{name}: after the restart (locked)")
    # wait for the alarm (up to 6 minutes after the restart)
    seen = False
    end = time.time() + 360
    while time.time() < end:
        acts = shell("dumpsys activity activities")
        if "LockedRingActivity" in acts or "RingActivity" in acts:
            seen = "LockedRingActivity" in acts
            break
        time.sleep(10)
    time.sleep(4)
    shot(f"{name}: the alarm ringing")
    if not seen:
        problems.append(f"{name}: no locked ringing screen came up (the alarm didn't ring before unlock)")
    else:
        # the screen's contents can't be read while locked (uiautomator), so Stop is tapped where it is: the
        # bottom button, across the middle
        # Stop is "Slide to stop" now: a slide along the bottom, left to right
        w, h = screen_size()
        for y in (0.90, 0.87, 0.93):
            shell(f"input swipe {int(w * 0.14)} {int(h * y)} {int(w * 0.92)} {int(h * y)} 700")
            time.sleep(2)
            if "RingService" not in shell(f"dumpsys activity services {PKG}"):
                break
        time.sleep(3)
        if "RingService" in shell(f"dumpsys activity services {PKG}"):
            problems.append(f"{name}: still ringing after tapping Stop")
        else:
            note("- Stop stopped it")
        shot(f"{name}: after Stop")
    crash = crashed()
    if crash:
        problems.append(f"CRASH ({name}, locked)\n```\n{crash[:3000]}\n```")
    # unlock: the PIN, tried a few ways until Android says the phone is unlocked
    if not unlock():
        problems.append(f"{name}: the check couldn't unlock the emulator (its own problem, not Clock's)")
        return
    adb("logcat", "-c")
    shell(f"{CHECK} --es do report")
    time.sleep(2)
    rep = adb("logcat", "-d", "-s", "PlentyCheck")
    if "locked_alarm on=false" in rep:
        note("- after unlocking: the one-off alarm is off, as it rang")
    elif "locked_alarm on=true" in rep:
        problems.append(f"{name}: after unlocking, the one-off alarm that rang while locked is still on")
    else:
        problems.append(f"{name}: couldn't read the alarm after unlocking")
    open_tab("alarms")
    time.sleep(2)
    shot(f"{name}: Alarms after unlocking")
    crash = crashed()
    if crash:
        problems.append(f"CRASH ({name}, after unlocking)\n```\n{crash[:3000]}\n```")
    shell("locksettings clear --old 1111")


def main():
    adb("install", "-r", "-g", APK, timeout=300)
    shell(f"appops set {PKG} USE_FULL_SCREEN_INTENT allow")
    shell("settings put global window_animation_scale 0; settings put global transition_animation_scale 0; settings put global animator_duration_scale 0")
    shell("locksettings set-disabled false")
    adb("logcat", "-c", "-b", "all")
    shell(f"monkey -p {PKG} -c android.intent.category.LAUNCHER 1 >/dev/null 2>&1")
    time.sleep(5)
    first_open()
    shell(f"{CHECK} --es do seed")
    shell(f"pm grant {PKG} android.permission.READ_CALENDAR; pm grant {PKG} android.permission.WRITE_CALENDAR")
    shell(f"{CHECK} --es do calendar")
    time.sleep(2)
    runs = [
        ("phone, large text", dict(font=1.3)),
        ("phone, largest text, dark", dict(font=2.0, dark=True)),
        ("phone sideways", dict(rotation=1)),
        ("small phone", dict(size="720x1280", density=320)),
        ("small phone, large text, sideways", dict(size="720x1280", density=320, font=1.3, rotation=1)),
        ("tablet", dict(size="1600x2560", density=320)),
        ("tablet sideways, dark", dict(size="1600x2560", density=320, rotation=1, dark=True)),
        ("phone, dark without true black", dict(dark=True, true_black=False)),
    ]
    for name, kw in runs:
        if os.environ.get("ONLY") == "locked":
            break
        setup(**kw)
        go_through(name)
    setup()
    locked_restart()
    with open(os.path.join(OUT, "report.md"), "w") as f:
        f.write(f"# Screen sizes check: {PKG}\n\n## Problems\n\n")
        f.write(("\n".join(f"- {p}" for p in problems) if problems else "None found.") + "\n")
        f.write("\n".join(report) + "\n")
    print(f"{len(problems)} problems")


try:
    main()
except Exception as e:
    # still a report, saying what stopped it
    with open(os.path.join(OUT, "report.md"), "w") as f:
        f.write(f"# Screen sizes check: {PKG}\n\n## Problems\n\n- The check stopped: {e!r}\n" + "\n".join(report) + "\n")
    raise
