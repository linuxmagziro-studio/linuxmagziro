#!/usr/bin/env bash
# Choose the highest-resolution 16:9 mode supported by each output on a fresh
# Magziro profile. Saved monitor layouts created in Display settings take priority.
set -uo pipefail

CONFIG_HOME="${XDG_CONFIG_HOME:-$HOME/.config}"
MARKER="$CONFIG_HOME/hypr/.magziro-default-display-applied"
# This is a one-time default. The monitor editor saves the user's changes in
# hypr-user.lua, so never rewrite that file again after the marker is present.
[[ -e "$MARKER" ]] && exit 0
command -v hyprctl >/dev/null 2>&1 || exit 0

python3 - <<'PY'
import json
import os
import re
import subprocess
import sys

try:
    result = subprocess.run(
        ["hyprctl", "monitors", "-j"],
        check=True,
        capture_output=True,
        text=True,
        timeout=10,
    )
    monitors = json.loads(result.stdout)
except (OSError, subprocess.SubprocessError, json.JSONDecodeError):
    sys.exit(1)

def is_virtualbox():
    for path in ("/sys/class/dmi/id/sys_vendor", "/sys/class/dmi/id/product_name"):
        try:
            if "virtualbox" in open(path, encoding="utf-8").read().lower():
                return True
        except OSError:
            pass
    return False

applied_count = 0
saved_monitors = []
virtualbox = is_virtualbox()
for monitor in monitors:
    choices = []
    for raw_mode in monitor.get("availableModes", []) or []:
        match = re.match(r"\s*(\d+)x(\d+)@([\d.]+)Hz", str(raw_mode))
        if not match:
            continue
        width, height = int(match.group(1)), int(match.group(2))
        refresh = float(match.group(3))
        if width * 9 == height * 16:
            choices.append((width * height, refresh, width, height))
    if virtualbox:
        vm_modes = [(area, hz, w, h) for area, hz, w, h in choices if (w, h) == (1280, 720)]
        modes = [f"{w}x{h}@{hz:g}" for _, hz, w, h in sorted(vm_modes, reverse=True)]
        if not modes:
            modes = ["1280x720@60", "preferred"]
    elif choices:
        modes = [f"{w}x{h}@{hz:g}" for _, hz, w, h in sorted(choices, reverse=True)]
    else:
        modes = ["preferred"]
    output = monitor.get("name")
    if not output:
        continue
    applied_mode = None
    last_error = ""
    for mode in modes:
        lua_rule = (
            f"hl.monitor({{ output = {json.dumps(str(output))}, "
            f"mode = {json.dumps(mode)}, position = \"auto\", scale = 1.0, transform = 0 }})"
        )
        applied = subprocess.run(
            ["hyprctl", "eval", lua_rule],
            capture_output=True,
            text=True,
            timeout=10,
        )
        output_text = (applied.stdout + applied.stderr).lower()
        if applied.returncode == 0 and output_text.strip() == "ok":
            applied_mode = mode
            break
        # Older Hyprland versions predate the Lua configuration API.
        if any(message in output_text for message in ("unknown request", "unknown command", "invalid request")):
            legacy = subprocess.run(
                ["hyprctl", "keyword", "monitor", f"{output},{mode},auto,1.0"],
                capture_output=True,
                text=True,
                timeout=10,
            )
            legacy_output = (legacy.stdout + legacy.stderr).strip()
            if legacy.returncode == 0 and legacy_output.lower() == "ok":
                applied_mode = mode
                break
            last_error = legacy_output
        else:
            last_error = (applied.stderr or applied.stdout).strip()
    if applied_mode:
        is_16_9 = any(f"{w}x{h}" in applied_mode for _, _, w, h in choices) or applied_mode.startswith(("1920x1080", "1280x720"))
        print(f"Magziro display: {output} → {applied_mode}, scale 100%" + (" (16:9)" if is_16_9 else ""))
        applied_count += 1
        safe_output = str(output).replace("\\", "\\\\").replace('"', '\\"')
        saved_monitors.append(
            f'hl.monitor({{ output = "{safe_output}", mode = "{applied_mode}", position = "auto", scale = 1.0 }})'
        )
    else:
        print(f"Magziro display: could not set {output}: {last_error}")

if not monitors or applied_count != len(monitors):
    sys.exit(1)

config_home = os.environ.get("XDG_CONFIG_HOME", os.path.join(os.environ.get("HOME", ""), ".config"))
monitors_file = os.path.join(config_home, "hypr", "hypr-user.lua")
os.makedirs(os.path.dirname(monitors_file), exist_ok=True)
with open(monitors_file, "w", encoding="utf-8") as config:
    config.write("-- Magziro first-run default display layout; edit from Display settings to override.\n")
    config.write("\n".join(saved_monitors) + "\n")
PY

if [[ $? -eq 0 ]]; then
    mkdir -p "$(dirname "$MARKER")"
    touch "$MARKER"
fi
