#!/usr/bin/env bash
# Create or refresh the dedicated VirtualBox VM named OS and boot a Magziro ISO.
set -Eeuo pipefail

ISO="$(realpath -e "${1:?usage: launch-os-vm.sh /path/to/Linux-Magziro.iso}")"
VM_NAME="${MAGZIRO_VM_NAME:-OS}"
VM_BASE="${VBOX_VM_BASE:-$HOME/VirtualBox VMs}"
VM_DIR="$VM_BASE/$VM_NAME"
DISK="$VM_DIR/$VM_NAME.vdi"

command -v VBoxManage >/dev/null 2>&1 || { echo "VBoxManage не найден" >&2; exit 1; }
[[ -s "$ISO" ]] || { echo "ISO отсутствует или пуст: $ISO" >&2; exit 1; }

if ! VBoxManage showvminfo "$VM_NAME" --machinereadable >/dev/null 2>&1; then
    VBoxManage createvm --name "$VM_NAME" --ostype ArchLinux_64 --register --basefolder "$VM_BASE"
    VBoxManage storagectl "$VM_NAME" --name SATA --add sata --controller IntelAhci
    VBoxManage storagectl "$VM_NAME" --name IDE --add ide --controller PIIX4
fi

state="$(VBoxManage showvminfo "$VM_NAME" --machinereadable | sed -n 's/^VMState="\([^"]*\)"/\1/p')"
if [[ "$state" == saved ]]; then
    # Resume and shut down cleanly before replacing a mounted ISO or changing
    # network settings; never discard a saved guest session.
    VBoxManage startvm "$VM_NAME" --type gui
    for _ in $(seq 1 60); do
        state="$(VBoxManage showvminfo "$VM_NAME" --machinereadable | sed -n 's/^VMState="\([^"]*\)"/\1/p')"
        [[ "$state" == running || "$state" == paused ]] && break
        sleep 1
    done
fi
if [[ "$state" == running || "$state" == paused ]]; then
    VBoxManage controlvm "$VM_NAME" acpipowerbutton
    for _ in $(seq 1 60); do
        state="$(VBoxManage showvminfo "$VM_NAME" --machinereadable | sed -n 's/^VMState="\([^"]*\)"/\1/p')"
        [[ "$state" == poweroff ]] && break
        sleep 1
    done
    [[ "$state" == poweroff ]] || { echo "VM $VM_NAME не выключилась штатно; оставил её без принудительного выключения" >&2; exit 1; }
fi

# The EFI NVRAM can retain an installed OS entry ahead of the DVD even when
# VBoxManage is configured with --boot1 dvd. Wait for the GUI session to release
# the powered-off VM, then configure the optical device before touching storage.
vm_configured=0
for _ in $(seq 1 30); do
    if VBoxManage modifyvm "$VM_NAME" \
        --memory 6144 --cpus 6 --vram 256 \
        --graphicscontroller vmsvga --accelerate-3d on \
        --audio-enabled on --audio-controller hda --audio-driver pulse \
        --audio-out on --audio-in on \
        --firmware efi --firmware-boot-menu messageandmenu \
        --chipset piix3 --mouse usbtablet \
        --boot1 disk --boot2 dvd --boot3 none --boot4 none >/dev/null 2>&1; then
        vm_configured=1
        break
    fi
    sleep 1
done
[[ $vm_configured -eq 1 ]] || { echo "Не удалось изменить параметры выключенной VM $VM_NAME" >&2; exit 1; }

# Share the host's connected Wi-Fi with the guest through VirtualBox bridging.
# VirtualBox still presents an emulated Ethernet card to the guest; direct Wi-Fi
# hardware requires a USB Wi-Fi adapter passed through to the VM.
wifi_iface="${MAGZIRO_VM_WIFI_IFACE:-}"
if [[ -z "$wifi_iface" ]] && command -v nmcli >/dev/null 2>&1; then
    wifi_iface="$(nmcli -t -f DEVICE,TYPE device status 2>/dev/null | awk -F: '$2 == "wifi" { print $1; exit }')"
fi
if [[ -n "$wifi_iface" ]] && VBoxManage modifyvm "$VM_NAME" \
    --nic1 bridged --bridgeadapter1 "$wifi_iface" --cableconnected1 on >/dev/null 2>&1; then
    echo "VM network bridged through host Wi-Fi interface $wifi_iface"
else
    VBoxManage modifyvm "$VM_NAME" --nic1 nat --cableconnected1 on >/dev/null 2>&1
    echo "VM network using NAT"
fi

vm_info="$(VBoxManage showvminfo "$VM_NAME" --details)"
if ! grep -q "'SATA'" <<<"$vm_info"; then
    VBoxManage storagectl "$VM_NAME" --name SATA --add sata --controller IntelAhci
fi
if ! grep -q "'IDE'" <<<"$vm_info"; then
    VBoxManage storagectl "$VM_NAME" --name IDE --add ide --controller PIIX4
fi

mkdir -p "$VM_DIR"
if [[ ! -s "$DISK" ]]; then
    VBoxManage createmedium disk --filename "$DISK" --size 40960 --format VDI
fi
vm_info="$(VBoxManage showvminfo "$VM_NAME" --details)"
if ! grep -Fq "$DISK" <<<"$vm_info"; then
    VBoxManage storageattach "$VM_NAME" --storagectl SATA --port 0 --device 0 --type hdd --medium "$DISK"
fi

VBoxManage storageattach "$VM_NAME" --storagectl IDE --port 0 --device 0 --type dvddrive --medium "$ISO"
VBoxManage setextradata "$VM_NAME" CustomVideoMode1 1280x720x32
VBoxManage setextradata "$VM_NAME" GUI/LastGuestSizeHint 1280,720

# Keep the installed disk first in UEFI BootOrder and leave DVD next. A blank
# disk falls through to the installer; after installation, reboots go to GRUB.
nvram_vars=""
for _ in $(seq 1 30); do
    nvram_vars="$(VBoxManage modifynvram "$VM_NAME" listvars 2>/dev/null || true)"
    [[ -n "$nvram_vars" ]] && break
    sleep 1
done
if [[ -n "$nvram_vars" ]]; then
    os_boot_id=""
    magziro_boot_id=""
    disk_boot_id=""
    while IFS= read -r boot_var; do
        [[ "$boot_var" =~ ^Boot[[:xdigit:]]{4}$ ]] || continue
        boot_file="$(mktemp)"
        if VBoxManage modifynvram "$VM_NAME" queryvar --name="$boot_var" --filename="$boot_file" >/dev/null 2>&1; then
            boot_description="$(strings -el "$boot_file" 2>/dev/null || true)"
            if grep -qi 'Linux Magziro' <<<"$boot_description"; then
                os_boot_id="${boot_var#Boot}"
                rm -f -- "$boot_file"
                break
            elif grep -qi 'Magziro' <<<"$boot_description"; then
                magziro_boot_id="${boot_var#Boot}"
            elif grep -qi 'VBOX HARDDISK' <<<"$boot_description" && [[ -z "$disk_boot_id" ]]; then
                disk_boot_id="${boot_var#Boot}"
            fi
        fi
        rm -f -- "$boot_file"
    done < <(awk '$1 ~ /^Boot[[:xdigit:]]{4}$/ {print $1}' <<<"$nvram_vars")
    os_boot_id="${os_boot_id:-${magziro_boot_id:-$disk_boot_id}}"
    if [[ -n "$os_boot_id" ]]; then
        old_order="$(mktemp)"
        new_order="$(mktemp)"
        if VBoxManage modifynvram "$VM_NAME" queryvar --name=BootOrder --filename="$old_order" >/dev/null 2>&1 \
            && python3 - "$old_order" "$os_boot_id" "$new_order" <<'PYBOOTORDER'
import sys
from pathlib import Path

source, boot_id, target = sys.argv[1:]
data = Path(source).read_bytes()
if not data or len(data) % 2:
    raise SystemExit(1)
entries = [int.from_bytes(data[i:i + 2], "little") for i in range(0, len(data), 2)]
preferred = int(boot_id, 16)
if preferred not in entries:
    raise SystemExit(1)
ordered = [preferred] + [entry for entry in entries if entry != preferred]
Path(target).write_bytes(b"".join(entry.to_bytes(2, "little") for entry in ordered))
PYBOOTORDER
        then
            VBoxManage modifynvram "$VM_NAME" changevar --name=BootOrder --filename="$new_order" >/dev/null 2>&1 || true
        fi
        rm -f -- "$old_order" "$new_order"
    fi
fi

VBoxManage startvm "$VM_NAME" --type gui
echo "Запущена VM $VM_NAME с ISO $ISO"

# Guest Additions can accept an explicit 16:9 mode once the live session starts.
for _ in $(seq 1 3); do
    sleep 15
    VBoxManage controlvm "$VM_NAME" setvideomodehint 1280 720 32 >/dev/null 2>&1 && break || true
done
