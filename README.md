# Linux Magziro

Linux Magziro is an Arch Linux-based desktop distribution built around Hyprland
and Noctalia Shell. This repository contains the Archiso profile, desktop
configuration, package lists, installer, and supporting tools used to build the
bootable ISO we use assembler, C++, C, Rust,Python,CSS,BASH.

## Features

- Hyprland Wayland desktop with Noctalia for the panel, application launcher,
  notifications, wallpaper, and session controls.
- ReGreet login screen managed by `greetd`.
- Magziro installer, settings application, and system utilities.
- Default wallpaper is `Magziro-Aesthetic-Tree.jpg`.
- The app launcher opens with **Escape** or **Super+A**.
- On VirtualBox guests using `vmwgfx`, the Noctalia launcher uses software
  OpenGL to avoid a known DMABUF rendering failure.

## Keyboard shortcuts

`Super` is the Windows key. The launcher accepts both **Escape** and
**Super+A**. In the workspace shortcuts below, `N` is a workspace number from
1 to 10; `0` selects workspace 10.

| Shortcut | Action |
|---|---|
| Escape, Super+A | Open the Noctalia application launcher |
| Super+Enter | Open Kitty terminal |
| Super+W | Open Chromium |
| Super+E | Open file manager |
| Super+C | Open editor |
| Ctrl+Q | Close the focused window |
| Ctrl+N | Switch to workspace N |
| Ctrl+Super+N | Switch to workspace group N |
| Super+Shift+N | Move focused window silently to workspace N |
| Super+Alt+N | Move focused window to workspace N |
| Ctrl+Super+Alt+N | Move focused window to workspace group N |
| Super+PageUp / Super+mouse wheel up | Previous workspace |
| Super+PageDown / Super+mouse wheel down | Next workspace |
| Ctrl+Super+Left / Right | Previous / next workspace |
| Ctrl+Super+mouse wheel up / down | Previous / next workspace group |
| Super+Alt+S / Ctrl+Super+Shift+Up | Move focused window to special workspace |
| Ctrl+Super+Shift+Down | Move focused window from special workspace |
| Super+F | Toggle fullscreen |
| Super+Alt+F | Toggle bordered fullscreen |
| Super+Alt+Space | Toggle floating |
| Super+P | Pin focused window |
| Super+Z / Super+X | Activate window-move / window-resize action |
| Alt+Tab / Shift+Alt+Tab | Cycle windows forward / backward |
| Ctrl+Alt+Tab / Ctrl+Shift+Alt+Tab | Cycle window groups |
| Super+U | Ungroup focused window |
| Super+Comma / Super+Shift+Comma | Toggle window group / lock group |
| Super+Minus / Super+Alt+Left | Decrease window width |
| Super+Equal / Super+Alt+Right | Increase window width |
| Super+Shift+Minus / Super+Alt+Up | Decrease window height |
| Super+Shift+Equal / Super+Alt+Down | Increase window height |
| Ctrl+Super+Backslash | Center focused window |
| Ctrl+Super+Alt+Backslash | Normalize focused window size and position |
| Super+Alt+Backslash | Toggle picture-in-picture behavior |
| Super+S | Toggle special workspace |
| Ctrl+Shift+Escape | Open system monitor workspace |
| Super+M / Super+D / Super+R | Music / communication / to-do workspace |
| Ctrl+Alt+V | Open audio settings |
| Print | Screenshot the full screen |
| Super+Shift+S | Take an annotated screenshot |
| Super+Shift+Alt+S | Screenshot a selected region |
| Super+Shift+C | Pick a screen color |
| Ctrl+Super+Space / Ctrl+Super+Backspace | Play/pause / stop media |
| Ctrl+Super+Equal / Ctrl+Super+Minus | Next / previous media track |
| Super+Shift+M | Mute audio |
| Super+N | Toggle Noctalia control center |
| Super+K | Toggle Noctalia bars |
| Ctrl+Super+Shift+R | Reload Noctalia configuration |
| Super+L | Lock the screen |
| Super+Alt+L | Restore the lock screen |
| Super+Shift+L | Suspend-then-hibernate |
| Ctrl+Alt+Delete | Open the session and power menu |
| Super+V / Super+Alt+V | Open clipboard history / clear clipboard history |
| Ctrl+Shift+Alt+V | Paste the latest clipboard item |
| Super+Period | Open the emoji picker |
| Ctrl+Alt+C | Clear active notifications |

## Graphics drivers

The installer offers four graphics choices. It also detects Intel graphics
hardware separately and adds Intel Vulkan support when present.

| Installer choice | What Magziro installs/configures |
|---|---|
| NVIDIA | For supported newer cards, installs `nvidia-open-dkms`, NVIDIA utilities, 32-bit libraries, and NVIDIA VA-API support. It enables DRM modesetting. Older cards use the matching AUR driver branch: `nvidia-470xx` for detected Kepler cards, or `nvidia-580xx` for other detected legacy models. |
| Radeon | Installs Mesa Radeon Vulkan drivers, including 32-bit support. |
| None | Uses the Mesa baseline without adding an NVIDIA or Radeon driver; Intel Vulkan is still added automatically when Intel graphics is detected. |
| VirtualBox VMSVGA | Installs VirtualBox Guest Additions and configures guest kernel modules including `vboxguest`, `vboxsf`, and `vmwgfx`. Noctalia uses software OpenGL when `vmwgfx` is detected. |

The base package set includes Mesa, `lib32-mesa`, `libva-mesa-driver`, and
`intel-media-driver`. If Intel graphics is detected, the installer also adds
`vulkan-intel` and its 32-bit package, regardless of the selected choice.
Proprietary legacy NVIDIA drivers are built from AUR packages during
installation.

## Repository layout

| Path | Purpose |
|---|---|
| `applications/` | Magziro desktop applications, including MagziroCustomer |
| `archiso/` | Archiso profile and live-image configuration |
| `assets/`, `branding/`, `boot/` | Artwork, icons, boot screen, and GRUB theme |
| `configs/` | System utilities and default user, Hyprland, and Noctalia configuration |
| `desktop/` | Desktop session integration |
| `docs/` | Project documentation and third-party license notices |
| `installer/` | Rust-based graphical installer |
| `native/` | Small C and assembly utilities |
| `packages/` | Package lists used by the ISO and installed system |
| `scripts/` | Build helpers and VM test/launch scripts |
| `build.sh` | Main ISO build script |

## Build the ISO

Build on Arch Linux or CachyOS with internet access and at least 15 GiB free on
the build filesystem. The build script checks for and installs its required
packages when possible.

```bash
chmod +x build.sh
./build.sh
```

The resulting image and checksum are:

```text
output/Linux-magziro-official-gpl-x86-x64.iso
output/Linux-magziro-official-gpl-x86-x64.iso.sha256
```

Verify the image with:

```bash
(cd output && sha256sum -c Linux-magziro-official-gpl-x86-x64.iso.sha256)
```

## Test in a virtual machine

Use the QEMU helper with an explicit ISO path:

```bash
scripts/test-vm.sh output/Linux-magziro-official-gpl-x86-x64.iso
```

To boot the previously installed QEMU test disk instead:

```bash
scripts/test-vm.sh --boot-disk
```

The VirtualBox helper creates or refreshes the VM named `OS` by default and
boots the supplied ISO. Set `MAGZIRO_VM_NAME` to use another VM name:

```bash
MAGZIRO_VM_NAME=WDS scripts/launch-os-vm.sh output/Linux-magziro-official-gpl-x86-x64.iso
```

For Hyprland in VirtualBox, use the VMSVGA graphics controller, enable 3D
acceleration, and allocate 256 MiB of video memory.

## Noctalia autostart

Noctalia starts with the Hyprland session and runs without opening a terminal.
To disable automatic startup for one user, create this file:

```bash
mkdir -p ~/.config/magziro
touch ~/.config/magziro/noctalia-autostart-disabled
```

Remove the file to enable startup again. Noctalia startup output is logged to
`~/.local/state/magziro-noctalia.log`.

## License

Linux Magziro source code is licensed under GNU GPL version 3 or later; see
[`LICENSE`](LICENSE). Included packages and third-party components retain
their own licenses.
