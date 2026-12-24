#!/usr/bin/env python3
"""A widget that stays: it prints a picture every second, and at once after a click."""

import json
import os
import select
import sys
import time

minutes = int(os.environ.get("CHILI_SETTING_MINUTES") or 25)
# The program ends when the widget is out of sight, so the end of the count is kept in a file.
folder = os.environ.get("XDG_RUNTIME_DIR", "/tmp")
path = os.path.join(folder, "chili-timer-" + os.environ.get("CHILI_WIDGET", "timer").replace("/", "_"))


def read():
    try:
        with open(path) as file:
            return float(file.read())
    except (OSError, ValueError):
        return None


def write(end):
    if end is None:
        if os.path.exists(path):
            os.remove(path)
    else:
        with open(path, "w") as file:
            file.write(str(end))


end = read()
while True:
    left = minutes * 60 if end is None else max(0, round(end - time.time()))
    over = end is not None and left == 0
    print(json.dumps({
        "title": "Take a break" if over else "Timer",
        "items": [
            {"type": "text", "text": f"{left // 60:02}:{left % 60:02}", "size": "huge", "align": "center", "tone": "accent" if over else "text"},
            {"type": "meter", "value": 1 - left / (minutes * 60)},
            {"type": "button", "id": "toggle", "text": "Start" if end is None else "Stop"},
        ],
    }), flush=True)
    ready, _, _ = select.select([sys.stdin], [], [], 1)
    if ready:
        line = sys.stdin.readline()
        if not line:
            break
        if json.loads(line).get("id") == "toggle":
            end = time.time() + minutes * 60 if end is None else None
            write(end)
