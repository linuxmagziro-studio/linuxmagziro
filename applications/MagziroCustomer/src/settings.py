"""Хранение и применение настроек MagziroCustomer.

Здесь: раскладка мониторов, игровые профили, поиск пакетов и резервные копии.
"""
import json
import os
import re
import shlex
import shutil
import subprocess
import urllib.parse
import urllib.request
from pathlib import Path

HOME = Path.home()
HYPR_CONFIG_DIR = HOME / ".config" / "hypr"
MONITORS_LUA = HYPR_CONFIG_DIR / "hypr-user.lua"
BACKUP_DIR = Path(os.environ.get("MAGZIRO_BACKUP_DIR", HOME / "MagziroBackups"))
OPTIMIZE_CONF = Path("/etc/magziro/optimize.conf")

ROTATIONS = [
    ("Landscape", 0),
    ("Portrait (90°)", 1),
    ("Landscape flipped (180°)", 2),
    ("Portrait flipped (270°)", 3),
    ("Landscape mirrored", 4),
    ("Portrait mirrored (90°)", 5),
    ("Landscape flipped and mirrored", 6),
    ("Portrait flipped and mirrored (270°)", 7),
]

GAMING_PACKAGES = [
    ("gamemode", "GameMode"),
    ("lib32-gamemode", "GameMode 32-bit"),
    ("gamescope", "Gamescope"),
    ("mangohud", "MangoHud"),
    ("lib32-mangohud", "MangoHud 32-bit"),
    ("wine", "Wine"),
    ("winetricks", "Winetricks"),
    ("btop", "btop++"),
    ("opencode", "opencode"),
    ("protonup-qt", "ProtonUp-Qt (AUR)"),
]

STORE_APPS = [
    # AI agents and local model tools (7)
    ("AI agents", "OpenCode", "opencode", "repo", "AI coding agent for the terminal"),
    ("AI agents", "Ollama", "ollama", "repo", "Run large language models locally"),
    ("AI agents", "Claude Code", "claude-code", "aur", "Anthropic coding agent for the terminal"),
    ("AI agents", "OpenAI Codex CLI", "codex-bin", "aur", "OpenAI coding agent for the terminal"),
    ("AI agents", "Gemini CLI", "gemini-cli-git", "aur", "Google Gemini agent for the terminal"),
    ("AI agents", "Goose CLI", "goose-cli", "aur", "Extensible local AI coding agent"),
    ("AI agents", "Aider", "aider-chat", "aur", "AI pair programming in a terminal"),
    # Messengers and calls (8)
    ("Messengers", "Telegram Desktop", "telegram-desktop", "repo", "Telegram desktop client"),
    ("Messengers", "Discord", "discord", "repo", "Voice, video, and text chat"),
    ("Messengers", "Signal Desktop", "signal-desktop", "repo", "Private messaging desktop client"),
    ("Messengers", "Element", "element-desktop", "repo", "Matrix messaging and calls"),
    ("Messengers", "Vesktop", "vesktop", "aur", "Alternative Discord desktop client"),
    ("Messengers", "Teams for Linux", "teams-for-linux", "aur", "Unofficial Microsoft Teams client"),
    ("Messengers", "Zoom", "zoom", "aur", "Video meetings and calls"),
    ("Messengers", "Caprine", "caprine", "aur", "Facebook Messenger desktop client"),
    # Gaming and game management (8)
    ("Gaming", "Steam", "steam", "repo", "Valve game store and launcher"),
    ("Gaming", "Lutris", "lutris", "repo", "Manage games from multiple platforms"),
    ("Gaming", "Heroic Games Launcher", "heroic-games-launcher-bin", "aur", "Epic, GOG, and Amazon games"),
    ("Gaming", "Bottles", "bottles", "aur", "Manage Windows app and game environments"),
    ("Gaming", "Prism Launcher", "prismlauncher", "repo", "Minecraft launcher and instance manager"),
    ("Gaming", "ProtonUp-Qt", "protonup-qt", "aur", "Install and manage Proton-GE versions"),
    ("Gaming", "MangoHud", "mangohud", "repo", "In-game performance overlay"),
    ("Gaming", "Gamescope", "gamescope", "repo", "Gaming micro-compositor"),
    # Application launchers (5)
    ("Launchers", "Fuzzel", "fuzzel", "repo", "Wayland application launcher"),
    ("Launchers", "Wofi", "wofi", "repo", "Wayland application launcher"),
    ("Launchers", "Rofi", "rofi", "repo", "Application launcher for XWayland"),
    ("Launchers", "Tofi", "tofi", "aur", "Minimal Wayland application launcher"),
    ("Launchers", "Walker", "walker", "aur", "Keyboard-driven application launcher"),
    # Utilities (5)
    ("Utilities", "OBS Studio", "obs-studio", "repo", "Recording and live streaming"),
    ("Utilities", "VLC", "vlc", "repo", "Media player"),
    ("Utilities", "GIMP", "gimp", "repo", "Image editor"),
    ("Utilities", "Blender", "blender", "repo", "3D creation suite"),
    ("Utilities", "qBittorrent", "qbittorrent", "repo", "BitTorrent client"),
    # Graphics drivers and 32-bit gaming libraries (7)
    ("Drivers", "NVIDIA Open DKMS", "nvidia-open-dkms", "repo", "Open NVIDIA kernel module; requires matching kernel headers"),
    ("Drivers", "NVIDIA userspace", "nvidia-utils", "repo", "NVIDIA user-space driver libraries"),
    ("Drivers", "NVIDIA 32-bit userspace", "lib32-nvidia-utils", "repo", "32-bit NVIDIA libraries for games"),
    ("Drivers", "AMD Vulkan", "vulkan-radeon", "repo", "Vulkan driver for AMD GPUs"),
    ("Drivers", "Intel Vulkan", "vulkan-intel", "repo", "Vulkan driver for Intel GPUs"),
    ("Drivers", "AMD 32-bit Vulkan", "lib32-vulkan-radeon", "repo", "32-bit AMD Vulkan libraries for games"),
    ("Drivers", "Intel 32-bit Vulkan", "lib32-vulkan-intel", "repo", "32-bit Intel Vulkan libraries for games"),
]
STORE_CATEGORIES = ["All apps", "AI agents", "Messengers", "Gaming", "Launchers", "Utilities", "Drivers"]


def store_catalog(category: str = "All apps") -> list[dict]:
    return [
        {"category": group, "app": app, "name": package, "source": source, "desc": description}
        for group, app, package, source, description in STORE_APPS
        if category == "All apps" or group == category
    ]

MODE_RE = re.compile(r"^(\d+)x(\d+)@([\d.]+)Hz$")


# ---------------------------------------------------------------- утилиты
def _atomic_write(path: Path, data: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_suffix(path.suffix + ".tmp")
    tmp.write_text(data, encoding="utf-8")
    os.replace(tmp, path)


def _run(cmd, timeout=20, stdin: str | None = None):
    """Возвращает (код, stdout, stderr). Не бросает исключений."""
    try:
        p = subprocess.run(cmd, capture_output=True, text=True, timeout=timeout, input=stdin)
        return p.returncode, p.stdout, p.stderr
    except (FileNotFoundError, subprocess.TimeoutExpired, OSError) as e:
        return 127, "", str(e)


def _read(cmd, timeout=15) -> str:
    return _run(cmd, timeout=timeout)[1]


def run_in_terminal(shell_cmd: str) -> None:
    """Открывает команду в терминале, чтобы был виден вывод и запрос пароля."""
    script = f'{shell_cmd}; printf "\\nГотово. Нажмите Enter, чтобы закрыть..."; read -r _'
    if shutil.which("kitty"):
        subprocess.Popen(["kitty", "-e", "bash", "-lc", script])
    else:
        subprocess.Popen(["bash", "-lc", script])


# ---------------------------------------------------------------- мониторы
def _fmt_hz(hz: float) -> str:
    return f"{float(hz):.2f}".rstrip("0").rstrip(".")


def monitors() -> list[dict]:
    """Текущие мониторы Hyprland с доступными режимами."""
    out = _read(["hyprctl", "monitors", "-j"])
    try:
        raw = json.loads(out)
    except (json.JSONDecodeError, TypeError):
        return []
    result = []
    for m in raw:
        modes = []
        for text in m.get("availableModes", []) or []:
            match = MODE_RE.match(str(text))
            if match:
                modes.append({
                    "width": int(match.group(1)),
                    "height": int(match.group(2)),
                    "hz": float(match.group(3)),
                    "label": f"{match.group(1)}x{match.group(2)} @ {_fmt_hz(match.group(3))} Hz",
                })
        result.append({
            "name": m.get("name", "?"),
            "description": m.get("description", ""),
            "width": int(m.get("width", 0)),
            "height": int(m.get("height", 0)),
            "x": int(m.get("x", 0)),
            "y": int(m.get("y", 0)),
            "scale": float(m.get("scale", 1.0)),
            "transform": int(m.get("transform", 0)),
            "refresh": float(m.get("refreshRate", 60.0)),
            "focused": bool(m.get("focused", False)),
            "modes": modes,
        })
    return result


def apply_monitor_rule(name: str, mode: str, position: str, scale: float | str,
                       transform: int = 0) -> tuple[bool, str]:
    """Apply a monitor rule through Hyprland's Lua API, with legacy fallback.

    Current Hyprland releases use Lua for their configuration and expose
    `hl.monitor` through `hyprctl eval`. Older releases accept the `keyword`
    request. Do not treat an "unknown request" response as a successful mode
    change: hyprctl can return that text with exit status zero.
    """
    scale_lua = json.dumps(scale) if isinstance(scale, str) else f"{float(scale):g}"
    lua = (
        f"hl.monitor({{ output = {json.dumps(name)}, mode = {json.dumps(mode)}, "
        f"position = {json.dumps(position)}, scale = {scale_lua}, transform = {int(transform)} }})"
    )
    rc, out, err = _run(["hyprctl", "eval", lua], timeout=15)
    response = (out + err).strip()
    if rc == 0 and response.lower() == "ok":
        return True, response

    # Compatibility with Hyprland versions that predate the Lua config API.
    scale_text = scale if isinstance(scale, str) else f"{float(scale):g}"
    legacy_rule = f"{name},{mode},{position},{scale_text},{int(transform)}"
    legacy_rc, legacy_out, legacy_err = _run(
        ["hyprctl", "keyword", "monitor", legacy_rule], timeout=15
    )
    legacy_response = (legacy_out + legacy_err).strip()
    legacy_lower = legacy_response.lower()
    if legacy_rc == 0 and legacy_lower == "ok":
        return True, legacy_response
    return False, "; ".join(part for part in (response, legacy_response) if part)


def apply_monitor(name: str, width: int, height: int, hz: float, x: int, y: int,
                  scale: float, transform: int) -> tuple[bool, str]:
    """Apply a selected resolution and persist it in the Hyprland user override."""
    mode = f"{width}x{height}@{_fmt_hz(hz)}"
    position = f"{int(x)}x{int(y)}"
    return apply_monitor_rule(name, mode, position, scale, transform)


def save_monitor(name: str, width: int, height: int, hz: float, x: int, y: int,
                 scale: float, transform: int) -> None:
    mode = f"{width}x{height}@{_fmt_hz(hz)}"
    position = f"{int(x)}x{int(y)}"
    line = (
        f"hl.monitor({{ output = {json.dumps(name)}, mode = {json.dumps(mode)}, "
        f"position = {json.dumps(position)}, scale = {float(scale):g}, transform = {int(transform)} }})"
    )
    try:
        lines = MONITORS_LUA.read_text(encoding="utf-8").splitlines()
    except FileNotFoundError:
        lines = ["-- Создано MagziroCustomer — раскладка мониторов (Lua)", ""]
    output_pattern = re.compile(rf'output\s*=\s*"{re.escape(name)}"')
    kept, replaced = [], False
    for old in lines:
        if output_pattern.search(old):
            if not replaced:
                kept.append(line)
                replaced = True
            continue
        kept.append(old)
    if not replaced:
        kept.append(line)
    _atomic_write(MONITORS_LUA, "\n".join(kept).rstrip() + "\n")


def apply_layout(mons: list[dict]) -> list[str]:
    """Применяет позиции с перетаскивания, сохраняя текущий режим каждого монитора."""
    errors = []
    if mons:
        min_x = min(m["x"] for m in mons)
        min_y = min(m["y"] for m in mons)
        for m in mons:
            m["x"] = int(m["x"] - min_x)
            m["y"] = int(m["y"] - min_y)
    for m in mons:
        ok, msg = apply_monitor(m["name"], m["width"], m["height"], m["refresh"],
                                m["x"], m["y"], m["scale"], m["transform"])
        if not ok:
            errors.append(f"{m['name']}: {msg}")
            continue
        save_monitor(m["name"], m["width"], m["height"], m["refresh"],
                     m["x"], m["y"], m["scale"], m["transform"])
    return errors


# ---------------------------------------------------------------- железо
def system_info() -> dict:
    info: dict[str, str] = {}
    try:
        info["version"] = Path("/etc/magziro-release").read_text().strip()
    except FileNotFoundError:
        info["version"] = "Linux Magziro"
    info["kernel"] = os.uname().release
    cpu = ""
    try:
        for line in Path("/proc/cpuinfo").read_text().splitlines():
            if line.startswith("model name"):
                cpu = line.split(":", 1)[1].strip()
                break
    except OSError:
        pass
    info["cpu"] = cpu or "—"
    gpus = [l.split(": ", 1)[-1] for l in _read(["lspci"]).splitlines()
            if any(k in l for k in ("VGA", "3D controller", "Display controller"))]
    info["gpu"] = "; ".join(gpus) or "—"
    mem = {}
    try:
        for line in Path("/proc/meminfo").read_text().splitlines():
            k, v = line.split(":", 1)
            mem[k] = int(v.split()[0])
        total = mem["MemTotal"] / 1048576
        used = (mem["MemTotal"] - mem["MemAvailable"]) / 1048576
        info["ram"] = f"{used:.1f} / {total:.1f} GiB"
        info["ram_pct"] = str(int(used / total * 100))
    except (OSError, KeyError, ValueError):
        info["ram"] = "—"
        info["ram_pct"] = "0"
    return info


def check_updates() -> str:
    """Список доступных обновлений (checkupdates из pacman-contrib)."""
    out = _read(["checkupdates"], timeout=60).strip()
    return out if out else ""


# ---------------------------------------------------------------- пакеты
def search_packages(query: str) -> list[dict]:
    """Поиск в официальных репозиториях Arch и в AUR."""
    q = query.strip()
    if not q:
        return []
    results: list[dict] = []

    out = _read(["pacman", "-Ss", "--", q], timeout=25)
    lines = out.splitlines()
    i = 0
    while i < len(lines):
        head = lines[i]
        if head and not head.startswith(" ") and "/" in head:
            parts = head.split()
            try:
                repo, name = parts[0].split("/", 1)
            except ValueError:
                i += 1
                continue
            version = parts[1] if len(parts) > 1 else ""
            desc = lines[i + 1].strip() if i + 1 < len(lines) and lines[i + 1].startswith(" ") else ""
            results.append({"name": name, "version": version, "repo": repo,
                            "desc": desc, "source": "repo"})
            i += 2
        else:
            i += 1

    try:
        url = "https://aur.archlinux.org/rpc/v5/search/" + urllib.parse.quote(q)
        with urllib.request.urlopen(url, timeout=15) as resp:
            data = json.load(resp)
        for item in data.get("results", [])[:40]:
            results.append({
                "name": item.get("Name", ""),
                "version": item.get("Version", ""),
                "repo": "AUR",
                "desc": item.get("Description") or "",
                "source": "aur",
            })
    except Exception:
        pass

    seen = set()
    unique = []
    for r in results:
        key = (r["name"], r["source"])
        if r["name"] and key not in seen:
            seen.add(key)
            unique.append(r)
    return unique[:150]


def package_installed(pkg: str) -> bool:
    return _run(["pacman", "-Qq", pkg], timeout=8)[0] == 0


def installed_set() -> set[str]:
    out = _read(["pacman", "-Qq"], timeout=20)
    return set(out.splitlines())


def aur_helper() -> str | None:
    for helper in ("yay", "paru"):
        if shutil.which(helper):
            return helper
    return None


def install_in_terminal(pkg: str, source: str) -> str:
    if source == "aur":
        helper = aur_helper()
        if not helper:
            run_in_terminal(
                'printf "The AUR helper is not installed yet.\\n'
                'It is installed automatically at first boot (magziro-firstboot).\\n'
                'Packages from the official repositories can be installed now.\\n"')
            return ""
        cmd = f"sudo {helper} -S --needed {shlex.quote(pkg)}"
    else:
        cmd = f"sudo pacman -S --needed {shlex.quote(pkg)}"
    run_in_terminal(cmd)
    return cmd


def gaming_status() -> list[tuple[str, str, bool]]:
    return [(pkg, label, package_installed(pkg)) for pkg, label in GAMING_PACKAGES]


# ---------------------------------------------------------------- оптимизация
def optimize_profile() -> str:
    try:
        for line in OPTIMIZE_CONF.read_text(encoding="utf-8").splitlines():
            if line.startswith("PROFILE="):
                p = line.split("=", 1)[1].strip()
                if p in ("gaming", "work", "balanced", "powersave"):
                    return p
    except (FileNotFoundError, OSError):
        pass
    return "balanced"


def apply_optimize(profile: str) -> None:
    run_in_terminal(f"sudo magziro-optimize {shlex.quote(profile)}")


# ---------------------------------------------------------------- резервные копии
def create_backup(kinds: list[str]) -> None:
    flags = " ".join(f"--{k}" for k in kinds) or "--all"
    run_in_terminal(f"magziro-backup create {flags}")


def restore_backup(path: Path) -> None:
    run_in_terminal(f"magziro-backup restore {shlex.quote(str(path))}")


def restore_apps() -> None:
    run_in_terminal("magziro-backup restore-apps")


def list_backups() -> list[Path]:
    try:
        return sorted((p for p in BACKUP_DIR.glob("magziro-backup-*.tar.zst") if p.is_file()),
                      key=lambda p: p.stat().st_mtime, reverse=True)
    except OSError:
        return []


def open_backup_dir() -> None:
    BACKUP_DIR.mkdir(parents=True, exist_ok=True)
    _run(["xdg-open", str(BACKUP_DIR)], timeout=10)
