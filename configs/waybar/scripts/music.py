"""Waybar 音乐信息，按可见字符滚动，独立于播放进度刷新。"""
import json
import signal
import subprocess
import time

from gi.repository import GLib

LIMIT = 20
STEP = 0.35
GRAPHEME = GLib.Regex.new(r"\X", 0, 0)
FORMAT = "\x1f".join(("{{playerName}}", "{{status}}", "{{artist}}", "{{title}}",
                     "{{duration(position)}}", "{{duration(mpris:length)}}"))


def read_track():
    try:
        result = subprocess.run(
            ["playerctl", "--ignore-player=firefox,brave", "metadata", "--format", FORMAT],
            capture_output=True, text=True, timeout=2, check=True,
        )
    except (OSError, subprocess.SubprocessError):
        return None
    fields = [" ".join(s.split()) for s in result.stdout.split("\x1f")]
    if len(fields) != 6 or fields[1] == "Stopped":
        return None
    return fields


def window(text, elapsed, limit=LIMIT):
    # 保留组合字符和完整表情，避免把同一个字拆到两帧。
    chars = GRAPHEME.replace(text, -1, 0, r"\0\x1e", 0).split("\x1e")[:-1]
    if len(chars) <= limit:
        return text
    loop = chars + [" "] * min(3, max(0, limit - 1))
    offset = max(0, int(elapsed / STEP) % (len(loop) + 3) - 3)
    return "".join((loop + loop)[offset:offset + limit])


def frame(track, elapsed):
    if not track:
        return {"text": ""}
    player, status, artist, title, position, length = track
    clock = "/".join(filter(None, (position, length)))
    # 进度始终留在右侧，只有歌手名或歌名参与滚动。
    progress = f"[{clock}]" if clock else ""
    if len(progress) > LIMIT - 2:
        progress = clock
    available = LIMIT - len(progress) - (1 if progress else 0)
    name = window(artist or title, elapsed, max(0, available))
    text = " ".join(filter(None, (name, progress)))
    icon = "󰝛" if status == "Paused" else ""
    return {"text": f" {icon} {text}", "class": status.lower(),
            "tooltip": f"{player} ({status}):\n{artist} - {title}"}


def main():
    signal.signal(signal.SIGPIPE, signal.SIG_DFL)
    previous = key = None
    start = 0
    while True:
        track = read_track()
        now = time.monotonic()
        current = (track[0], track[2], track[3], track[5]) if track else None
        if current != key:
            key, start = current, now
        for tick in range(3 if track else 1):
            output = frame(track, time.monotonic() - start)
            if output != previous:
                print(json.dumps(output, ensure_ascii=False), flush=True)
                previous = output
            deadline = now + ((tick + 1) * STEP if track else 1)
            time.sleep(max(0, deadline - time.monotonic()))


if __name__ == "__main__":
    main()
