#!/usr/bin/env bash
# Build (if needed) and boot a Linux Magziro ISO in VirtualBox.
#
# Usage:
#   scripts/start-iso.sh [ISO] [--build] [--iso-first]
#
# Environment:
#   MAGZIRO_VM_NAME   VM name (default: OS)
#   MAGZIRO_BOOT      disk | iso (default: disk)
#   MAGZIRO_VM_TYPE   gui | headless (default: gui)
#   VBOX_VM_BASE      VirtualBox VM folder (default: ~/VirtualBox VMs)
set -Eeuo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VM_NAME="${MAGZIRO_VM_NAME:-OS}"
VM_TYPE="${MAGZIRO_VM_TYPE:-gui}"
VM_BASE="${VBOX_VM_BASE:-$HOME/VirtualBox VMs}"
VM_DIR="$VM_BASE/$VM_NAME"
DISK="$VM_DIR/$VM_NAME.vdi"

build=0
boot="${MAGZIRO_BOOT:-disk}"
iso=""
for arg in "$@"; do
    case "$arg" in
        --build) build=1 ;;
        --iso-first|--iso) boot=iso ;;
        -h|--help) sed -n '2,11p' "$0"; exit 0 ;;
        -*) echo "Unknown option: $arg" >&2; exit 2 ;;
        *) iso="$arg" ;;
    esac
done

find_iso() {
    local list
    list="$(ls -t "$ROOT"/output/*.iso "$ROOT"/../output/*.iso 2>/dev/null | head -n1 || true)"
    [[ -n "$list" ]] && realpath -e "$list"
}

if [[ -z "$iso" ]]; then
    iso="$(find_iso || true)"
    if [[ -z "$iso" ]]; then
        echo "No ISO found under output/; building it first..."
        build=1
    fi
fi

if [[ $build -eq 1 ]]; then
    "$ROOT/build.sh"
    iso="$(find_iso || true)"
fi

[[ -n "$iso" && -s "$iso" ]] || { echo "ISO not found or empty" >&2; exit 1; }
iso="$(realpath -e "$iso")"
echo "ISO: $iso"

command -v VBoxManage >/dev/null 2>&1 || { echo "VBoxManage not found" >&2; exit 1; }

# Shut down a running VM cleanly before changing storage or firmware settings.
state="$(VBoxManage showvminfo "$VM_NAME" --machinereadable 2>/dev/null \
    | sed -n 's/^VMState="\([^"]*\)"/\1/p' || true)"
if [[ -n "$state" && "$state" != "poweroff" ]]; then
    echo "Powering off VM $VM_NAME (state: $state)..."
    VBoxManage controlvm "$VM_NAME" acpipowerbutton >/dev/null 2>&1 || true
    for _ in $(seq 1 60); do
        state="$(VBoxManage showvminfo "$VM_NAME" --machinereadable 2>/dev/null \
            | sed -n 's/^VMState="\([^"]*\)"/\1/p' || true)"
        [[ "$state" == "poweroff" ]] && break
        sleep 1
    done
    [[ "$state" == "poweroff" ]] || { echo "VM did not power off" >&2; exit 1; }
fi

if ! VBoxManage showvminfo "$VM_NAME" --machinereadable >/dev/null 2>&1; then
    VBoxManage createvm --name "$VM_NAME" --ostype ArchLinux_64 --register --basefolder "$VM_BASE"
    VBoxManage storagectl "$VM_NAME" --name SATA --add sata --controller IntelAhci
    VBoxManage storagectl "$VM_NAME" --name IDE --add ide --controller PIIX4
fi

info="$(VBoxManage showvminfo "$VM_NAME" --details)"
grep -q "'SATA'" <<<"$info" || VBoxManage storagectl "$VM_NAME" --name SATA --add sata --controller IntelAhci
grep -q "'IDE'"  <<<"$info" || VBoxManage storagectl "$VM_NAME" --name IDE --add ide --controller PIIX4

mkdir -p "$VM_DIR"
[[ -s "$DISK" ]] || VBoxManage createmedium disk --filename "$DISK" --size 40960 --format VDI

if [[ "$boot" == "iso" ]]; then
    boot_order=(--boot1 dvd --boot2 disk --boot3 none --boot4 none)
else
    boot_order=(--boot1 disk --boot2 dvd --boot3 none --boot4 none)
fi

VBoxManage modifyvm "$VM_NAME" \
    --memory 6144 --cpus 4 --vram 256 \
    --graphicscontroller vmsvga --accelerate-3d on \
    --audio-enabled on --audio-controller hda --audio-driver pulse \
    --audio-out on --audio-in on \
    --firmware efi --firmware-boot-menu messageandmenu \
    --chipset piix3 --mouse usbtablet \
    "${boot_order[@]}"
VBoxManage modifyvm "$VM_NAME" --nic1 nat --cableconnected1 on >/dev/null 2>&1 || true

info="$(VBoxManage showvminfo "$VM_NAME" --details)"
grep -Fq "$DISK" <<<"$info" \
    || VBoxManage storageattach "$VM_NAME" --storagectl SATA --port 0 --device 0 --type hdd --medium "$DISK"

VBoxManage storageattach "$VM_NAME" --storagectl IDE --port 0 --device 0 \
    --type dvddrive --medium "$iso"
VBoxManage setextradata "$VM_NAME" CustomVideoMode1 1280x720x32
VBoxManage setextradata "$VM_NAME" GUI/LastGuestSizeHint 1280,720

VBoxManage startvm "$VM_NAME" --type "$VM_TYPE"
echo "Started VM $VM_NAME ($VM_TYPE) with $iso"
