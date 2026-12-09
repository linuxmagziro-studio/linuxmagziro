#!/usr/bin/env bash
# Проверка ISO в виртуальной машине QEMU (UEFI через OVMF), диск 40 GiB.
# Использование: scripts/test-vm.sh [путь/к/ISO]
# Повторный запуск без пересоздания диска проверяет загрузку установленной системы:
#   scripts/test-vm.sh --boot-disk
set -Eeuo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ISO="${1:-$ROOT/output/magziro-linux-gpl-x64-x86.iso}"
DISK="$ROOT/output/test-disk.qcow2"
OVMF=/usr/share/edk2/x64/OVMF_CODE.4m.fd
VARS="$ROOT/output/OVMF_VARS.fd"

command -v qemu-system-x86_64 >/dev/null || { echo "Установите qemu-desktop и edk2-ovmf"; exit 1; }
[[ -r "$OVMF" ]] || OVMF=/usr/share/edk2-ovmf/x64/OVMF_CODE.fd
[[ -r "$OVMF" ]] || { echo "OVMF не найден (пакет edk2-ovmf)"; exit 1; }
[[ -e "$VARS" ]] || cp /usr/share/edk2/x64/OVMF_VARS.4m.fd "$VARS" 2>/dev/null || cp /usr/share/edk2-ovmf/x64/OVMF_VARS.fd "$VARS"
[[ -e "$DISK" ]] || qemu-img create -f qcow2 "$DISK" 40G

args=(-enable-kvm -m 4096 -smp 4 -cpu host
      -drive if=pflash,format=raw,readonly=on,file="$OVMF"
      -drive if=pflash,format=raw,file="$VARS"
      -drive file="$DISK",if=virtio
      -device virtio-vga-gl -display gtk,gl=on
      -nic user,model=virtio-net-pci)
if [[ "${1:-}" != "--boot-disk" ]]; then
    args+=(-cdrom "$ISO" -boot d)
fi
exec qemu-system-x86_64 "${args[@]}"
