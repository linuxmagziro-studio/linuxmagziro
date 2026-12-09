//! Реальная установка: разметка, форматирование, pacstrap, настройка, GRUB.
//! Пароль никогда не попадает в текст команд и в лог: он передаётся через stdin chpasswd.

use crate::i18n::Lang;
use std::fs::OpenOptions;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;

pub const LOG_PATH: &str = "/var/log/magziro-installer.log";
const SHARE: &str = "/usr/share/magziro";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Fs {
    Btrfs,
    Ext4,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum GpuDriver {
    Nvidia,
    Radeon,
    None,
    VirtualBox,
}

impl Fs {
    pub fn name(self) -> &'static str {
        match self {
            Fs::Btrfs => "Btrfs (zstd, snapshots)",
            Fs::Ext4 => "ext4",
        }
    }
}

pub struct Keymap {
    pub label: &'static str,
    pub console: &'static str,
    pub xkb: &'static str,
}

pub const KEYMAPS: [Keymap; 6] = [
    Keymap { label: "English (US)", console: "us", xkb: "us" },
    Keymap { label: "Русская", console: "ru", xkb: "ru" },
    Keymap { label: "Қазақша", console: "us", xkb: "kz" },
    Keymap { label: "Deutsch", console: "de-latin1", xkb: "de" },
    Keymap { label: "Français", console: "fr", xkb: "fr" },
    Keymap { label: "Türkçe", console: "trq", xkb: "tr" },
];

#[derive(Clone)]
pub struct Config {
    pub lang: Lang,
    pub keymap: usize,
    pub tz: String,
    pub disk: String,
    pub fs: Fs,
    pub gpu_driver: GpuDriver,
    pub keep_home: bool,
    pub user: String,
    pub password: String,
    pub hostname: String,
}

pub enum Msg {
    Step(u8, String),
    Log(String),
    Done,
    Fail(String),
}

pub struct Disk {
    pub path: String,
    pub desc: String,
}

pub fn list_disks() -> Vec<Disk> {
    let out = Command::new("lsblk")
        .args(["-dnpo", "NAME,SIZE,MODEL,TYPE", "-e", "7,11,1"])
        .output();
    let mut v = Vec::new();
    if let Ok(o) = out {
        for line in String::from_utf8_lossy(&o.stdout).lines() {
            let mut it = line.split_whitespace();
            let name = it.next().unwrap_or("");
            let rest: Vec<&str> = it.collect();
            if name.is_empty() || rest.last() != Some(&"disk") {
                continue;
            }
            let info = rest[..rest.len() - 1].join(" ");
            v.push(Disk { path: name.to_string(), desc: info });
        }
    }
    v
}

pub fn list_timezones() -> Vec<String> {
    let out = Command::new("timedatectl").arg("list-timezones").output();
    let mut v: Vec<String> = match out {
        Ok(o) => String::from_utf8_lossy(&o.stdout)
            .lines()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect(),
        Err(_) => Vec::new(),
    };
    if v.is_empty() {
        v = ["Asia/Almaty", "Asia/Aqtobe", "Asia/Qyzylorda", "Europe/Moscow", "Europe/London", "Europe/Berlin", "America/New_York", "UTC"]
            .iter()
            .map(|s| s.to_string())
            .collect();
    }
    v.sort_by_key(|s| if s == "Asia/Almaty" { 0 } else { 1 });
    v
}

pub fn detect_gpu_default() -> usize {
    if is_virtualbox_guest() {
        return 3;
    }
    let text = Command::new("lspci").arg("-nn").output()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_lowercase()).unwrap_or_default();
    if text.lines().any(|l| (l.contains("vga") || l.contains("3d controller") || l.contains("display")) && l.contains("nvidia")) {
        0
    } else if text.lines().any(|l| (l.contains("vga") || l.contains("3d controller") || l.contains("display")) && (l.contains("amd") || l.contains("ati") || l.contains("radeon"))) {
        1
    } else {
        2
    }
}

fn is_virtualbox_guest() -> bool {
    let dmi = ["/sys/class/dmi/id/sys_vendor", "/sys/class/dmi/id/product_name"]
        .iter()
        .filter_map(|p| std::fs::read_to_string(p).ok())
        .collect::<String>()
        .to_lowercase();
    if dmi.contains("virtualbox") || dmi.contains("oracle corporation") {
        return true;
    }
    Command::new("lspci").arg("-nn").output()
        .map(|o| {
            let text = String::from_utf8_lossy(&o.stdout).to_lowercase();
            text.lines().any(|line| {
                (line.contains("vga") || line.contains("3d controller") || line.contains("display"))
                    && (line.contains("vmware svga") || line.contains("virtualbox"))
            })
        })
        .unwrap_or(false)
}

pub fn is_uefi() -> bool {
    Path::new("/sys/firmware/efi").exists()
}

pub fn part(disk: &str, n: u8) -> String {
    if disk.chars().last().map_or(false, |c| c.is_ascii_digit()) {
        format!("{disk}p{n}")
    } else {
        format!("{disk}{n}")
    }
}

fn label_dev(label: &str) -> Option<String> {
    let o = Command::new("blkid").args(["-L", label]).output().ok()?;
    let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
    if s.is_empty() { None } else { Some(s) }
}

/// Есть ли на диске раздел /home от прежней установки Magziro (на этом же диске).
pub fn has_existing_home(disk: &str) -> bool {
    match (label_dev("magziro-home"), label_dev("magziro-root")) {
        (Some(h), Some(r)) => h == part(disk, 3) && r == part(disk, 2),
        _ => false,
    }
}

fn valid_ident(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 32
        && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
        && !s.starts_with('-')
}

fn valid_tz(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '_' | '-' | '+'))
}

pub fn valid_username(s: &str) -> bool {
    valid_ident(s) && !s.chars().next().unwrap().is_ascii_digit()
}

pub fn valid_hostname(s: &str) -> bool {
    valid_ident(s)
}

struct Runner<'a> {
    tx: &'a Sender<Msg>,
}

impl Runner<'_> {
    fn log(&self, line: &str) {
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(LOG_PATH) {
            let _ = writeln!(f, "{line}");
        }
        let _ = self.tx.send(Msg::Log(line.to_string()));
    }

    fn step(&self, pct: u8, text: &str) {
        self.log(&format!("=== [{pct}%] {text}"));
        let _ = self.tx.send(Msg::Step(pct, text.to_string()));
    }

    /// Выполняет bash-скрипт, стримит вывод в лог. Ошибка при ненулевом коде.
    fn sh(&self, script: &str) -> Result<(), String> {
        self.log(&format!("$ {}", script.lines().next().unwrap_or("")));
        let full = format!("set -o pipefail; exec 2>&1; {script}");
        let mut child = Command::new("bash")
            .arg("-c")
            .arg(full)
            .stdout(Stdio::piped())
            .stdin(Stdio::null())
            .spawn()
            .map_err(|e| format!("bash: {e}"))?;
        if let Some(out) = child.stdout.take() {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                self.log(&line);
            }
        }
        let st = child.wait().map_err(|e| e.to_string())?;
        if st.success() {
            Ok(())
        } else {
            Err(format!("команда завершилась с кодом {:?}: {}", st.code(), script.lines().next().unwrap_or("")))
        }
    }

    fn sh_stdin(&self, script: &str, input: &str) -> Result<(), String> {
        self.log(&format!("$ {script}  (stdin скрыт)"));
        let mut child = Command::new("bash")
            .arg("-c")
            .arg(format!("exec 2>&1; {script}"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        if let Some(mut si) = child.stdin.take() {
            si.write_all(input.as_bytes()).map_err(|e| e.to_string())?;
        }
        if let Some(out) = child.stdout.take() {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                self.log(&line);
            }
        }
        let st = child.wait().map_err(|e| e.to_string())?;
        if st.success() { Ok(()) } else { Err(format!("ошибка: {script}")) }
    }
}

fn read_packages(file: &str) -> Vec<String> {
    std::fs::read_to_string(format!("{SHARE}/packages/{file}"))
        .unwrap_or_default()
        .lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| l.to_string())
        .collect()
}

/// Add optional audio firmware only when the live kernel loaded a matching driver.
fn audio_firmware_packages() -> Vec<&'static str> {
    let loaded: std::collections::HashSet<String> = std::fs::read_to_string("/proc/modules")
        .unwrap_or_default()
        .lines()
        .filter_map(|line| line.split_whitespace().next())
        .map(str::to_string)
        .collect();
    let mut packages = Vec::new();
    if loaded.contains("snd_sof") {
        packages.push("sof-firmware");
    }
    const ALSA_FIRMWARE_MODULES: &[&str] = &[
        "snd_asihpi", "snd_cs46xx", "snd_darla20", "snd_darla24", "snd_echo3g",
        "snd_emu10k1", "snd_gina20", "snd_gina24", "snd_hda_codec_ca0132", "snd_hdsp",
        "snd_indigo", "snd_indigodj", "snd_indigodjx", "snd_indigoio", "snd_indigoiox",
        "snd_layla20", "snd_layla24", "snd_mia", "snd_mixart", "snd_mona", "snd_pcxhr",
        "snd_vx_lib",
    ];
    if ALSA_FIRMWARE_MODULES.iter().any(|module| loaded.contains(*module)) {
        packages.push("alsa-firmware");
    }
    packages
}

/// (нужен ли NVIDIA, нужен ли legacy-драйвер из AUR)
fn detect_nvidia() -> (bool, bool) {
    let o = Command::new("lspci").arg("-nn").output();
    let text = o.map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
    let mut found = false;
    let mut legacy = false;
    for l in text.lines() {
        let low = l.to_lowercase();
        if (low.contains("vga") || low.contains("3d controller") || low.contains("display")) && low.contains("nvidia") {
            found = true;
            // До Turing (GTX 16xx/RTX) драйвер nvidia-open не поддерживается.
            let old = ["gtx 9", "gtx 10", "gtx 7", "gtx 6", "gt 7", "gt 10", "gtx titan", "quadro m", "quadro p", "gp10", "gm20", "gk1"];
            if old.iter().any(|m| low.contains(m)) {
                legacy = true;
            }
        }
    }
    (found, legacy)
}

const CHROOT_SETUP: &str = r#"set -euo pipefail
ln -sf /usr/share/zoneinfo/@TZ@ /etc/localtime
hwclock --systohc || true
sed -i 's/^#\(en_US.UTF-8 UTF-8\)/\1/; s/^#\(@LOCALE@ UTF-8\)/\1/' /etc/locale.gen
locale-gen
echo "LANG=@LOCALE@" > /etc/locale.conf
printf 'KEYMAP=@CONSOLE@\n' > /etc/vconsole.conf
echo "@HOST@" > /etc/hostname
printf '127.0.0.1 localhost\n::1 localhost\n127.0.1.1 @HOST@\n' > /etc/hosts

# Фирменное имя системы
sed -i 's/^NAME=.*/NAME="Linux Magziro"/; s/^PRETTY_NAME=.*/PRETTY_NAME="Linux Magziro"/' /etc/os-release
echo "Linux Magziro 1.0" > /etc/magziro-release

echo '%wheel ALL=(ALL:ALL) ALL' > /etc/sudoers.d/10-wheel
chmod 440 /etc/sudoers.d/10-wheel

if ! id -u @USER@ >/dev/null 2>&1; then
    useradd -m -u 1000 -G wheel,video,audio,input -s /usr/bin/fish @USER@
fi
# The account is created before the Magziro profile is staged into /etc/skel.
# Seed only missing files so a fresh install gets our desktop/fetch branding,
# while an existing home selected with keep-home retains its own preferences.
install -d -o @USER@ -g @USER@ /home/@USER@
cp -an /etc/skel/. /home/@USER@/
chown -R @USER@:@USER@ /home/@USER@
usermod -aG gamemode @USER@ 2>/dev/null || true
passwd -l root >/dev/null

# greetd graphical greeter user (ReGreet runs inside Cage)
if ! id -u greeter >/dev/null 2>&1; then
    useradd -r -U -s /usr/bin/nologin greeter
    usermod -aG video greeter 2>/dev/null || true
fi

# GRUB
sed -i 's/^#\?GRUB_DISTRIBUTOR=.*/GRUB_DISTRIBUTOR="Linux Magziro"/' /etc/default/grub
install -d /boot/grub/themes/ziro-loader
cp -a /usr/share/magziro/ziro-loader/. /boot/grub/themes/ziro-loader/
if grep -q '^GRUB_THEME=' /etc/default/grub; then
    sed -i 's|^GRUB_THEME=.*|GRUB_THEME="/boot/grub/themes/ziro-loader/theme.txt"|' /etc/default/grub
else
    echo 'GRUB_THEME="/boot/grub/themes/ziro-loader/theme.txt"' >> /etc/default/grub
fi
sed -i 's/^GRUB_CMDLINE_LINUX_DEFAULT=.*/GRUB_CMDLINE_LINUX_DEFAULT="quiet loglevel=3@KPARAMS@"/' /etc/default/grub
sed -i 's/^#\?GRUB_DISABLE_OS_PROBER=.*/GRUB_DISABLE_OS_PROBER=false/' /etc/default/grub
grep -q '^GRUB_DISABLE_OS_PROBER' /etc/default/grub || echo 'GRUB_DISABLE_OS_PROBER=false' >> /etc/default/grub
grep -q '^GRUB_COLOR_NORMAL' /etc/default/grub || printf 'GRUB_COLOR_NORMAL="white/black"\nGRUB_COLOR_HIGHLIGHT="black/white"\n' >> /etc/default/grub
# Show the GRUB menu reliably (5s) instead of hiding it.
if grep -q '^GRUB_TIMEOUT=' /etc/default/grub; then
    sed -i 's/^GRUB_TIMEOUT=.*/GRUB_TIMEOUT=5/' /etc/default/grub
else
    echo 'GRUB_TIMEOUT=5' >> /etc/default/grub
fi
if grep -q '^GRUB_TIMEOUT_STYLE=' /etc/default/grub; then
    sed -i 's/^#\?GRUB_TIMEOUT_STYLE=.*/GRUB_TIMEOUT_STYLE=menu/' /etc/default/grub
else
    echo 'GRUB_TIMEOUT_STYLE=menu' >> /etc/default/grub
fi

@GRUBINSTALL@
grub-mkconfig -o /boot/grub/grub.cfg

# Службы
systemctl enable NetworkManager bluetooth greetd fstrim.timer paccache.timer magziro-firstboot-apps.service
systemctl enable earlyoom.service irqbalance.service power-profiles-daemon.service magziro-optimize.service 2>/dev/null || true
# Load VirtualBox guest modules when the user selected VMSVGA or this is a VBox guest.
# VMSVGA uses the in-kernel vmwgfx DRM driver; guest-utils supplies vboxguest/vboxsf.
if [ "@VIRTUALBOX@" = 1 ] || grep -qi virtualbox /sys/class/dmi/id/sys_vendor 2>/dev/null || grep -qi virtualbox /sys/class/dmi/id/product_name 2>/dev/null; then
    install -d /etc/modules-load.d
    printf 'vboxguest\nvboxsf\nvmwgfx\n' > /etc/modules-load.d/magziro-virtualbox.conf
    systemctl enable vboxservice.service 2>/dev/null || true
fi
# Enable the PulseAudio-compatible PipeWire socket for the user.
install -d -o @USER@ -g @USER@ /home/@USER@/.config/systemd/user/default.target.wants
if [ -e /usr/lib/systemd/user/pipewire-pulse.socket ]; then
    ln -sfn /usr/lib/systemd/user/pipewire-pulse.socket /home/@USER@/.config/systemd/user/default.target.wants/pipewire-pulse.socket
fi
chown -R @USER@:@USER@ /home/@USER@/.config/systemd
@SNAPPERENABLE@
"#;

pub fn install(cfg: &Config, tx: &Sender<Msg>) -> Result<(), String> {
    let r = Runner { tx };
    let uefi = is_uefi();
    let disk = cfg.disk.as_str();
    if !disk.starts_with("/dev/") || disk.contains(char::is_whitespace) || disk.contains(['\'', '"', ';', '$', '`']) {
        return Err("недопустимое имя диска".into());
    }
    if !valid_username(&cfg.user) || !valid_hostname(&cfg.hostname) || !valid_tz(&cfg.tz) {
        return Err("недопустимое имя пользователя, компьютера или часовой пояс".into());
    }
    let km = &KEYMAPS[cfg.keymap.min(KEYMAPS.len() - 1)];
    let root = part(disk, 2);
    let home = part(disk, 3);
    let esp = part(disk, 1);

    r.step(2, "Checking the network");
    r.sh("ping -c1 -W5 archlinux.org >/dev/null || ping -c1 -W5 1.1.1.1 >/dev/null")
        .map_err(|_| match cfg.lang {
            Lang::En => "No internet connection. Connect to Wi-Fi and launch the installer again.",
            Lang::Ru => "Нет интернета. Подключитесь к Wi-Fi и снова запустите установщик.",
            Lang::Kk => "Интернет жоқ. Wi-Fi желісіне қосылып, орнатқышты қайта іске қосыңыз.",
        }.to_string())?;
    r.sh("timedatectl set-ntp true || true")?;

    let mut fs = cfg.fs;
    r.step(6, "Partitioning the disk");
    r.sh("umount -R /mnt 2>/dev/null || true; swapoff -a 2>/dev/null || true")?;
    if cfg.keep_home {
        if !has_existing_home(disk) {
            return Err("раздел magziro-home от прежней установки не найден на этом диске".into());
        }
        // Файловая система /home определяется по существующему разделу.
        let t = Command::new("blkid").args(["-s", "TYPE", "-o", "value", &home]).output().map_err(|e| e.to_string())?;
        fs = if String::from_utf8_lossy(&t.stdout).trim() == "btrfs" { Fs::Btrfs } else { Fs::Ext4 };
        r.log("Режим сохранения /home: таблица разделов не изменяется");
    } else {
        let size_bytes: u64 = String::from_utf8_lossy(
            &Command::new("blockdev").args(["--getsize64", disk]).output().map_err(|e| e.to_string())?.stdout,
        )
        .trim()
        .parse()
        .map_err(|_| "не удалось определить размер диска".to_string())?;
        let mib = size_bytes / 1024 / 1024;
        if mib < 24 * 1024 {
            return Err("диск слишком мал: нужно минимум 24 GiB".into());
        }
        let root_mib = (mib / 2).clamp(20 * 1024, 64 * 1024);
        let first = if uefi {
            "size=512MiB, type=C12A7328-F81F-11D2-BA4B-00A0C93EC93B, name=\"MAGZESP\""
        } else {
            "size=1MiB, type=21686148-6449-6E6F-744E-656564454649, name=\"bios_boot\""
        };
        let script = format!(
            "wipefs -af {disk}\nsfdisk {disk} <<'EOF'\nlabel: gpt\n{first}\nsize={root_mib}MiB, type=0FC63DAF-8483-4772-8E79-3D69D8477DE4, name=\"magziro-root\"\ntype=0FC63DAF-8483-4772-8E79-3D69D8477DE4, name=\"magziro-home\"\nEOF\npartprobe {disk}; udevadm settle; sleep 1"
        );
        r.sh(&script)?;
    }

    r.step(12, "Formatting partitions");
    let (mkroot, mkhome) = match fs {
        Fs::Btrfs => (format!("mkfs.btrfs -f -L magziro-root {root}"), format!("mkfs.btrfs -f -L magziro-home {home}")),
        Fs::Ext4 => (format!("mkfs.ext4 -F -L magziro-root {root}"), format!("mkfs.ext4 -F -L magziro-home {home}")),
    };
    r.sh(&mkroot)?;
    if uefi {
        r.sh(&format!("mkfs.fat -F32 -n MAGZESP {esp}"))?;
    }
    if !cfg.keep_home {
        r.sh(&mkhome)?;
    }

    r.step(16, "Mounting filesystems");
    let opts = "noatime,compress=zstd:3";
    if fs == Fs::Btrfs {
        r.sh(&format!(
            "mount {root} /mnt && btrfs subvolume create /mnt/@ /mnt/@snapshots /mnt/@log /mnt/@cache && umount /mnt\n\
             mount -o {opts},subvol=@ {root} /mnt\n\
             mkdir -p /mnt/.snapshots /mnt/var/log /mnt/var/cache/pacman/pkg /mnt/home /mnt/boot\n\
             mount -o {opts},subvol=@snapshots {root} /mnt/.snapshots\n\
             mount -o {opts},subvol=@log {root} /mnt/var/log\n\
             mount -o {opts},subvol=@cache {root} /mnt/var/cache/pacman/pkg"
        ))?;
        if cfg.keep_home {
            // Данные пользователя не трогаем: монтируем существующий @home как есть.
            r.sh(&format!(
                "mount -o {opts},subvol=@home {home} /mnt/home\n\
                 mkdir -p /mnt/home/.snapshots\n\
                 mount -o {opts},subvol=@home_snapshots {home} /mnt/home/.snapshots || true"
            ))?;
        } else {
            r.sh(&format!(
                "mount {home} /mnt/home && btrfs subvolume create /mnt/home/@home /mnt/home/@home_snapshots && umount /mnt/home\n\
                 mount -o {opts},subvol=@home {home} /mnt/home\n\
                 mkdir -p /mnt/home/.snapshots\n\
                 mount -o {opts},subvol=@home_snapshots {home} /mnt/home/.snapshots"
            ))?;
        }
    } else {
        r.sh(&format!("mount {root} /mnt && mkdir -p /mnt/home /mnt/boot && mount {home} /mnt/home"))?;
    }
    if uefi {
        r.sh(&format!("mkdir -p /mnt/boot/efi && mount {esp} /mnt/boot/efi"))?;
    }

    r.step(22, "Synchronizing package databases and installing packages (may take a few minutes)");
    let mut pkgs = read_packages("system.txt");
    if pkgs.is_empty() {
        return Err(format!("список пакетов {SHARE}/packages/system.txt пуст или не найден"));
    }
    let (has_nv_hw, legacy_nv) = detect_nvidia();
    pkgs.extend(audio_firmware_packages().into_iter().map(String::from));
    let has_nv = cfg.gpu_driver == GpuDriver::Nvidia;
    let has_amd = cfg.gpu_driver == GpuDriver::Radeon;
    let has_virtualbox = cfg.gpu_driver == GpuDriver::VirtualBox;
    if has_virtualbox {
        pkgs.push("virtualbox-guest-utils".into());
    }
    let has_intel = Command::new("lspci").arg("-nn").output().ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_lowercase().lines()
            .any(|l| (l.contains("vga") || l.contains("3d controller") || l.contains("display")) && l.contains("intel")))
        .unwrap_or(false);
    if has_nv && !legacy_nv {
        pkgs.extend(["nvidia-open-dkms", "nvidia-utils", "lib32-nvidia-utils", "libva-nvidia-driver"].map(String::from));
    } else if has_amd {
        pkgs.extend(["vulkan-radeon", "lib32-vulkan-radeon"].map(String::from));
    }
    if has_intel {
        pkgs.extend(["vulkan-intel", "lib32-vulkan-intel"].map(String::from));
    }
    if fs != Fs::Btrfs {
        pkgs.retain(|p| !matches!(p.as_str(), "snapper" | "snap-pac" | "grub-btrfs" | "btrfs-progs"));
    }
    r.sh("cp /etc/pacman.conf /tmp/pacman.magziro.conf && \
          sed -i '/^#\\[multilib\\]/,/^#Include/ s/^#//' /tmp/pacman.magziro.conf && \
          cp /etc/pacman.d/mirrorlist /tmp/pacman.magziro-mirrorlist.original && \
          { printf '%s\\n' \
              'Server = https://mirror.ps.kz/archlinux/$repo/os/$arch' \
              'Server = https://ru.mirrors.cicku.me/archlinux/$repo/os/$arch' \
              'Server = https://geo.mirror.pkgbuild.com/$repo/os/$arch' \
              'Server = https://mirror.moson.org/arch/$repo/os/$arch' \
              'Server = https://arch.yhtez.xyz/$repo/os/$arch' \
              'Server = https://mirror.aarnet.edu.au/pub/archlinux/$repo/os/$arch' \
              'Server = https://us.mirrors.cicku.me/archlinux/$repo/os/$arch' \
              'Server = https://mirror.ufscar.br/archlinux/$repo/os/$arch' \
              'Server = https://mirror.xtom.com.hk/archlinux/$repo/os/$arch'; \
            cat /tmp/pacman.magziro-mirrorlist.original; } > /etc/pacman.d/mirrorlist && \
          pacman-key --init && pacman-key --populate archlinux")?;
    // pacstrap is noninteractive by default. Its -i flag explicitly enables
    // interactive confirmation, so do not pipe `yes` into it: that can mask a
    // stalled package transaction and leave the installer stuck at 22%.
    r.sh(&format!(
        "pacstrap -K -C /tmp/pacman.magziro.conf /mnt {}",
        pkgs.join(" ")
    ))?;
    r.sh("cp /tmp/pacman.magziro.conf /mnt/etc/pacman.conf && \
          cp /etc/pacman.d/mirrorlist /mnt/etc/pacman.d/mirrorlist")?;
    r.sh("genfstab -U /mnt >> /mnt/etc/fstab")?;

    r.step(62, "Installing the Magziro desktop");
    r.sh(&format!(
        "install -d /mnt/etc/skel/.config /mnt/usr/share/magziro\n\
         cp -a {SHARE}/configs/skel/. /mnt/etc/skel/\n\
         install -d /mnt/etc/skel/Pictures/Wallpapers /mnt/etc/skel/.config/noctalia /mnt/etc/skel/.config/hypr /mnt/etc/skel/.config/magziro\n\
         install -Dm644 {SHARE}/assets/Magziro-Aesthetic-Tree.jpg /mnt/etc/skel/Pictures/Wallpapers/Magziro-Aesthetic-Tree.jpg\n\
         install -Dm755 {SHARE}/desktop/hyprland/scripts/default-display.sh /mnt/usr/local/bin/magziro-default-display\n\
         install -Dm644 {SHARE}/configs/system/portals.conf /mnt/etc/xdg/xdg-desktop-portal/portals.conf\n\
         cp -a {SHARE}/configs/kitty /mnt/etc/skel/.config/kitty\n\
         cp -a {SHARE}/configs/fish /mnt/etc/skel/.config/fish\n\
         install -d /mnt/usr/share/magziro/branding\n\
         cp -a {SHARE}/branding/. /mnt/usr/share/magziro/branding/\n\
         install -Dm644 {SHARE}/branding/moon.png /mnt/usr/share/magziro/branding/moon.png\n\
         install -Dm644 {SHARE}/assets/icons/magziro.svg /mnt/usr/share/icons/hicolor/scalable/apps/magziro.svg\n\
         install -Dm644 {SHARE}/assets/icons/magziro-opencode.svg /mnt/usr/share/icons/hicolor/scalable/apps/magziro-opencode.svg\n\
         cp -a {SHARE}/grub-themes/ziro-loader /mnt/usr/share/magziro/ziro-loader\n\
         cp -a {SHARE}/MagziroCustomer /mnt/usr/share/magziro/MagziroCustomer\n\
         cp -a {SHARE}/packages /mnt/usr/share/magziro/packages\n\
         install -d /mnt/usr/share/magziro/configs && cp -a {SHARE}/configs/system /mnt/usr/share/magziro/configs/\n\
         if [ -d {SHARE}/bin ]; then install -d /mnt/usr/local/bin && cp -a {SHARE}/bin/. /mnt/usr/local/bin/; fi\n\
         install -Dm755 {SHARE}/configs/system/magziro-customer /mnt/usr/local/bin/magziro-customer\n\
         install -Dm755 {SHARE}/configs/system/magziro-firstboot-apps /mnt/usr/local/bin/magziro-firstboot-apps\n\
         install -Dm755 {SHARE}/configs/system/magziro-kitty /mnt/usr/local/bin/kitty\n\
         install -Dm644 {SHARE}/configs/system/magziro-firstboot-apps.service /mnt/etc/systemd/system/magziro-firstboot-apps.service\n\
         install -Dm644 {SHARE}/configs/system/magziro.desktop /mnt/usr/share/applications/magziro-customer.desktop\n\
         install -Dm755 {SHARE}/configs/system/magziro-session /mnt/usr/local/bin/magziro-session\n\
         install -Dm755 {SHARE}/configs/system/magziro-noctalia /mnt/usr/local/bin/magziro-noctalia\n\
         install -Dm644 {SHARE}/configs/system/greetd.toml /mnt/etc/greetd/config.toml\n\
         install -Dm644 {SHARE}/configs/system/regreet.toml /mnt/etc/greetd/regreet.toml\n\
         install -Dm644 {SHARE}/configs/system/regreet.css /mnt/etc/greetd/regreet.css\n\
         install -Dm644 {SHARE}/configs/system/magziro-wayland.desktop /mnt/usr/share/wayland-sessions/magziro.desktop\n\
         install -Dm755 {SHARE}/configs/system/magziro-session-cleanup /mnt/usr/local/bin/magziro-session-cleanup\n\
         install -Dm644 {SHARE}/configs/system/99-magziro-session-cleanup.hook /mnt/etc/pacman.d/hooks/99-magziro-session-cleanup.hook\n\
         mkdir -p /mnt/usr/share/icons /mnt/usr/share/licenses/magziro\n\
         tar -xJf {SHARE}/assets/Bibata-Modern-Ice.tar.xz -C /mnt/usr/share/icons\n\
         install -Dm644 {SHARE}/assets/Bibata-Cursor-LICENSE.txt /mnt/usr/share/licenses/magziro/Bibata-Cursor-LICENSE.txt\n\
         for sessions in /mnt/usr/share/wayland-sessions /mnt/usr/share/xsessions; do if [ -d \"$sessions\" ]; then find \"$sessions\" -maxdepth 1 -type f -name '*.desktop' ! -name magziro.desktop -delete; fi; done\n\
         install -Dm644 {SHARE}/configs/system/99-magziro-performance.conf /mnt/etc/sysctl.d/99-magziro-performance.conf\n\
         install -Dm644 {SHARE}/configs/system/zram-generator.conf /mnt/etc/systemd/zram-generator.conf\n\
         install -Dm755 {SHARE}/configs/system/magziro-optimize /mnt/usr/local/bin/magziro-optimize\n\
         install -Dm755 {SHARE}/configs/system/game-performance /mnt/usr/local/bin/game-performance\n\
         install -Dm755 {SHARE}/configs/system/magziro-backup /mnt/usr/local/bin/magziro-backup\n\
         install -Dm644 {SHARE}/configs/system/magziro-optimize.service /mnt/etc/systemd/system/magziro-optimize.service\n\
         install -Dm644 {SHARE}/configs/system/magziro-store.desktop /mnt/usr/share/applications/magziro-store.desktop\n\
         install -Dm644 {SHARE}/configs/system/magziro-display.desktop /mnt/usr/share/applications/magziro-display.desktop\n\
         install -Dm644 {SHARE}/configs/system/magziro-backup.desktop /mnt/usr/share/applications/magziro-backup.desktop\n\
         install -Dm644 {SHARE}/configs/system/magziro-gaming.desktop /mnt/usr/share/applications/magziro-gaming.desktop\n\
         install -Dm644 {SHARE}/configs/system/magziro-optimize.desktop /mnt/usr/share/applications/magziro-optimize.desktop\n\
         install -Dm644 {SHARE}/configs/system/magziro-opencode.desktop /mnt/usr/share/applications/magziro-opencode.desktop\n\
         install -Dm644 {SHARE}/configs/system/libreoffice-writer.desktop /mnt/usr/share/applications/libreoffice-writer.desktop\n\
         install -Dm644 {SHARE}/configs/system/libreoffice-calc.desktop /mnt/usr/share/applications/libreoffice-calc.desktop\n\
         install -Dm644 {SHARE}/configs/system/libreoffice-impress.desktop /mnt/usr/share/applications/libreoffice-impress.desktop\n\
         install -Dm644 {SHARE}/configs/system/magziro-hermes.desktop /mnt/usr/share/applications/magziro-hermes.desktop\n\
         install -d /mnt/etc/magziro && printf 'PROFILE=balanced\\n' > /mnt/etc/magziro/optimize.conf"
    ))?;

    // Раскладка Hyprland: выбранная первой, затем US и RU для переключения Alt+Shift.
    let mut layouts = vec![km.xkb.to_string()];
    for l in ["us", "ru", "kz"] {
        if !layouts.iter().any(|x| x == l) {
            layouts.push(l.to_string());
        }
    }
    let input_lua = format!(
        "-- Создано установщиком Linux Magziro.\n\
         hl.config({{\n\
             input = {{\n\
                 kb_layout = \"{}\",\n\
                 kb_options = \"grp:alt_shift_toggle\",\n\
                 follow_mouse = 1,\n\
                 accel_profile = \"flat\",\n\
                 touchpad = {{ natural_scroll = true, tap_to_click = true }},\n\
             }},\n\
         }})\n",
        layouts.join(",")
    );
    r.sh_stdin("cat >> /mnt/etc/skel/.config/hypr/hypr-user.lua", &format!("\n{}", input_lua))?;

    // Параметры ядра, список AUR-пакетов и снимки
    let mut kparams = String::new();
    if has_nv {
        kparams.push_str(" nvidia_drm.modeset=1");
        r.sh("sed -i 's/^MODULES=(.*/MODULES=(nvidia nvidia_modeset nvidia_uvm nvidia_drm)/' /mnt/etc/mkinitcpio.conf")?;
    }
    r.sh("install -d /mnt/etc/magziro")?;
    let mut aur = read_packages("aur.txt");
    if has_nv && has_nv_hw && legacy_nv {
        let mut model = String::new();
        if let Ok(o) = Command::new("lspci").arg("-nn").output() {
            model = String::from_utf8_lossy(&o.stdout).to_lowercase();
        }
        let kepler = ["gtx 6", "gtx 7", "gt 6", "gt 7", "quadro k", "gk1"].iter().any(|x| model.contains(x));
        if kepler {
            aur.extend(["nvidia-470xx-dkms".into(), "nvidia-470xx-utils".into(), "lib32-nvidia-470xx-utils".into()]);
        } else {
            aur.extend(["nvidia-580xx-dkms".into(), "nvidia-580xx-utils".into(), "lib32-nvidia-580xx-utils".into()]);
        }
    }
    r.sh_stdin("cat > /mnt/etc/magziro/aur.txt", &(aur.join("\n") + "\n"))?;
    r.sh_stdin("cat > /mnt/etc/magziro/user", &format!("{}\n", cfg.user))?;

    let grub_install = if uefi {
        // Normal install creates EFI/Magziro/grubx64.efi (so the efibootmgr entry
        // below is valid). --removable is only a fallback and also copied to the
        // default EFI/BOOT path so firmware can boot even without an NVRAM entry.
        "grub-install --target=x86_64-efi --efi-directory=/boot/efi --bootloader-id=Magziro \
           || grub-install --target=x86_64-efi --efi-directory=/boot/efi --bootloader-id=Magziro --removable\n\
         mkdir -p /boot/efi/EFI/Magziro /boot/efi/EFI/BOOT\n\
         [ -f /boot/efi/EFI/Magziro/grubx64.efi ] || cp -f /boot/efi/EFI/BOOT/BOOTX64.EFI /boot/efi/EFI/Magziro/grubx64.efi\n\
         cp -f /boot/efi/EFI/Magziro/grubx64.efi /boot/efi/EFI/BOOT/BOOTX64.EFI".to_string()
    } else {
        format!("grub-install --target=i386-pc {disk}")
    };
    let snapper = if fs == Fs::Btrfs {
        r.sh(&format!(
            "install -Dm644 {SHARE}/configs/snapper/root /mnt/etc/snapper/configs/root\n\
             install -Dm644 {SHARE}/configs/snapper/home /mnt/etc/snapper/configs/home\n\
             printf 'SNAPPER_CONFIGS=\"root home\"\\n' > /mnt/etc/conf.d/snapper"
        ))?;
        "systemctl enable snapper-timeline.timer snapper-cleanup.timer grub-btrfsd.service"
    } else {
        ""
    };

    r.step(70, "Configuring the system");
    let script = CHROOT_SETUP
        .replace("@TZ@", &cfg.tz)
        .replace("@LOCALE@", cfg.lang.locale())
        .replace("@CONSOLE@", km.console)
        .replace("@HOST@", &cfg.hostname)
        .replace("@USER@", &cfg.user)
        .replace("@KPARAMS@", &kparams)
        .replace("@GRUBINSTALL@", &grub_install)
        .replace("@VIRTUALBOX@", if has_virtualbox { "1" } else { "0" })
        .replace("@SNAPPERENABLE@", snapper);
    r.sh_stdin("cat > /mnt/root/magziro-setup.sh", &script)?;
    r.step(76, "Setting up the user, GRUB, and services");
    r.sh("arch-chroot /mnt bash /root/magziro-setup.sh && rm -f /mnt/root/magziro-setup.sh")?;
    if has_nv {
        r.sh("arch-chroot /mnt mkinitcpio -P")?;
    }

    r.step(78, "EFI boot entry");
    if uefi {
        // -p is the PARTITION NUMBER (1), not the device path.
        r.sh(&format!(
            "efibootmgr -c -d {disk} -p 1 -l '\\EFI\\Magziro\\grubx64.efi' -L 'Linux Magziro'",
            disk = disk,
        ))?;
    }
    if uefi {
        // Make Magziro the first EFI boot entry so it boots instead of the ISO/DVD.
        r.sh(r#"
MAGNUM="$(efibootmgr 2>/dev/null | awk '/Linux Magziro/{sub(/^Boot/,"");sub(/\*.*/,"");print; exit}')"
ORDER="$(efibootmgr 2>/dev/null | awk '/^BootOrder:/{sub(/^BootOrder: */,"");print}')"
if [ -n "$MAGNUM" ] && [ -n "$ORDER" ]; then
    ORDER2="$(printf '%s' "$ORDER" | tr ',' '\n' | grep -vx "$MAGNUM" | tr '\n' ',' | sed 's/,$//')"
    efibootmgr -o "$MAGNUM,$ORDER2" 2>/dev/null || true
fi
"#)?;
    }

    r.step(92, "Setting the password");
    r.sh_stdin("arch-chroot /mnt chpasswd", &format!("{}:{}\n", cfg.user, cfg.password))?;

    r.step(97, "Finishing installation");
    r.sh("sync; cp /var/log/magziro-installer.log /mnt/var/log/magziro-installer.log 2>/dev/null || true; umount -R /mnt")?;
    r.step(100, "Done");
    Ok(())
}
