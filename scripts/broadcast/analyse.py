"""Checks a received broadcast: `analyse.py <file> [--max-3k <dB>]`. Prints one JSON object."""

import json
import re
import subprocess
import sys
from array import array

RATE = 48_000
STEP = RATE // 200


def ffmpeg(*arguments):
    return subprocess.run(["ffmpeg", "-hide_banner", "-nostats", *arguments], capture_output=True, check=False)


def video_flashes(path):
    log = ffmpeg("-i", path, "-vf", "signalstats,metadata=print:key=lavfi.signalstats.YAVG:file=-", "-an", "-f", "null", "-")
    times, onsets, was_on = [], [], True
    time = 0.0
    for line in log.stdout.decode().splitlines():
        if found := re.search(r"pts_time:([\d.]+)", line):
            time = float(found[1])
            times.append(time)
        elif "YAVG=" in line:
            is_on = float(line.split("=")[1]) > 110
            if is_on and not was_on:
                onsets.append(time)
            was_on = is_on
    return times, onsets


def loudness(path, frequency):
    band = f"bandpass=f={frequency}:width_type=h:w=200"
    raw = ffmpeg("-i", path, "-vn", "-af", f"aresample=async=1:first_pts=0,{band}", "-ac", "1", "-ar", str(RATE), "-f", "f32le", "-").stdout
    samples = array("f", raw[: len(raw) // 4 * 4])
    return [max(map(abs, samples[at : at + STEP]), default=0.0) for at in range(0, len(samples), STEP)]


def beeps(levels):
    onsets, quiet = [], 0
    for index, level in enumerate(levels):
        if level > 0.05:
            if quiet > 40:
                onsets.append(index * STEP / RATE)
            quiet = 0
        else:
            quiet += 1
    return onsets


def main():
    path = sys.argv[1]
    times, flashes = video_flashes(path)
    levels = loudness(path, 1000)
    sounds = beeps(levels)
    offsets = sorted(min((sound - flash for sound in sounds), key=abs) * 1000 for flash in flashes) if sounds else []
    gaps = [b - a for a, b in zip(times, times[1:])]
    seconds = times[-1] - times[0] if len(times) > 1 else 0
    print(json.dumps({
        "seconds": round(seconds, 1),
        "fps": round((len(times) - 1) / seconds, 2) if seconds else 0,
        "longestGapMs": round(max(gaps, default=0) * 1000),
        "flashes": len(flashes),
        "beeps": len(sounds),
        "soundAfterPictureMs": {"median": round(offsets[len(offsets) // 2]), "min": round(offsets[0]), "max": round(offsets[-1])} if offsets else None,
        "peak1k": round(max(levels, default=0), 3),
        "peak3k": round(max(loudness(path, 3000), default=0), 4),
    }))


main()
