//! Строки интерфейса установщика: English, Русский, Қазақша.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    En,
    Ru,
    Kk,
}

impl Lang {
    pub const ALL: [Lang; 3] = [Lang::En, Lang::Ru, Lang::Kk];

    pub fn name(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::Ru => "Русский",
            Lang::Kk => "Қазақша",
        }
    }

    pub fn locale(self) -> &'static str {
        match self {
            Lang::En => "en_US.UTF-8",
            Lang::Ru => "ru_RU.UTF-8",
            Lang::Kk => "kk_KZ.UTF-8",
        }
    }
}

#[derive(Clone, Copy)]
pub enum K {
    ChooseLang,
    ChooseKeymap,
    ChooseTz,
    ChooseDisk,
    ChooseFs,
    ChooseGpu,
    GpuNvidia,
    GpuRadeon,
    GpuNone,
    GpuVirtualBox,
    HomeMode,
    HomeFresh,
    HomeKeep,
    UserName,
    UserPass,
    UserPass2,
    HostName,
    PassMismatch,
    EmptyField,
    ConfirmTitle,
    ConfirmWarn,
    ConfirmType,
    ConfirmWrong,
    Installing,
    Done,
    DoneHint,
    Failed,
    FailedHint,
    HelpNav,
    NoDisks,
}

pub fn tr(l: Lang, k: K) -> &'static str {
    use K::*;
    match (l, k) {

        (Lang::En, ChooseLang) => "Language",
        (Lang::Ru, ChooseLang) => "Язык",
        (Lang::Kk, ChooseLang) => "Тіл",

        (Lang::En, ChooseKeymap) => "Keyboard layout",
        (Lang::Ru, ChooseKeymap) => "Раскладка клавиатуры",
        (Lang::Kk, ChooseKeymap) => "Пернетақта орналасуы",

        (Lang::En, ChooseTz) => "Time zone",
        (Lang::Ru, ChooseTz) => "Часовой пояс",
        (Lang::Kk, ChooseTz) => "Уақыт белдеуі",

        (Lang::En, ChooseDisk) => "Target disk (ALL DATA on it can be erased)",
        (Lang::Ru, ChooseDisk) => "Диск для установки (ВСЕ ДАННЫЕ на нём могут быть стёрты)",
        (Lang::Kk, ChooseDisk) => "Орнату дискісі (ондағы БАРЛЫҚ ДЕРЕК өшірілуі мүмкін)",

        (Lang::En, ChooseFs) => "File system",
        (Lang::Ru, ChooseFs) => "Файловая система",
        (Lang::Kk, ChooseFs) => "Файлдық жүйе",

        (Lang::En, ChooseGpu) => "Graphics driver",
        (Lang::Ru, ChooseGpu) => "Драйвер видеокарты",
        (Lang::Kk, ChooseGpu) => "Бейне карта драйвері",

        (Lang::En, GpuNvidia) => "NVIDIA — vendor driver + Vulkan",
        (Lang::Ru, GpuNvidia) => "NVIDIA — драйвер производителя + Vulkan",
        (Lang::Kk, GpuNvidia) => "NVIDIA — өндіруші драйвері + Vulkan",

        (Lang::En, GpuRadeon) => "Radeon — Mesa Vulkan driver",
        (Lang::Ru, GpuRadeon) => "Radeon — драйвер Mesa Vulkan",
        (Lang::Kk, GpuRadeon) => "Radeon — Mesa Vulkan драйвері",

        (Lang::En, GpuNone) => "None — Mesa baseline only",
        (Lang::Ru, GpuNone) => "Нет — только базовый Mesa",
        (Lang::Kk, GpuNone) => "Жоқ — тек негізгі Mesa",

        (Lang::En, GpuVirtualBox) => "VirtualBox VMSVGA — vmwgfx + Guest Additions",
        (Lang::Ru, GpuVirtualBox) => "VirtualBox VMSVGA — vmwgfx + Guest Additions",
        (Lang::Kk, GpuVirtualBox) => "VirtualBox VMSVGA — vmwgfx + Guest Additions",

        (Lang::En, HomeMode) => "Home directory (cookies, files, settings)",
        (Lang::Ru, HomeMode) => "Домашний каталог (куки, файлы, настройки)",
        (Lang::Kk, HomeMode) => "Үй каталогы (куки, файлдар, баптаулар)",

        (Lang::En, HomeFresh) => "Use entire disk (erases ALL data)",
        (Lang::Ru, HomeFresh) => "Использовать весь диск (ВСЕ ДАННЫЕ будут стёрты)",
        (Lang::Kk, HomeFresh) => "Бүкіл дискті пайдалану (БАРЛЫҚ ДЕРЕК өшіріледі)",

        (Lang::En, HomeKeep) => "Keep existing /home partition (reinstall, data stays)",
        (Lang::Ru, HomeKeep) => "Сохранить существующий раздел /home (данные останутся)",
        (Lang::Kk, HomeKeep) => "Бар /home бөлімін сақтау (деректер қалады)",

        (Lang::En, UserName) => "User name",
        (Lang::Ru, UserName) => "Имя пользователя",
        (Lang::Kk, UserName) => "Пайдаланушы аты",

        (Lang::En, UserPass) => "Password",
        (Lang::Ru, UserPass) => "Пароль",
        (Lang::Kk, UserPass) => "Құпиясөз",

        (Lang::En, UserPass2) => "Repeat password",
        (Lang::Ru, UserPass2) => "Повторите пароль",
        (Lang::Kk, UserPass2) => "Құпиясөзді қайталаңыз",

        (Lang::En, HostName) => "Computer name",
        (Lang::Ru, HostName) => "Имя компьютера",
        (Lang::Kk, HostName) => "Компьютер аты",

        (Lang::En, PassMismatch) => "Passwords do not match",
        (Lang::Ru, PassMismatch) => "Пароли не совпадают",
        (Lang::Kk, PassMismatch) => "Құпиясөздер сәйкес келмейді",

        (Lang::En, EmptyField) => "This field cannot be empty",
        (Lang::Ru, EmptyField) => "Поле не может быть пустым",
        (Lang::Kk, EmptyField) => "Өріс бос болмауы керек",

        (Lang::En, ConfirmTitle) => "Confirm formatting",
        (Lang::Ru, ConfirmTitle) => "Подтверждение форматирования",
        (Lang::Kk, ConfirmTitle) => "Пішімдеуді растау",

        (Lang::En, ConfirmWarn) => "The selected disk will be repartitioned and formatted.",
        (Lang::Ru, ConfirmWarn) => "Выбранный диск будет переразмечен и отформатирован.",
        (Lang::Kk, ConfirmWarn) => "Таңдалған диск қайта белінеді және пішімделеді.",

        (Lang::En, ConfirmType) => "Type the disk name to confirm:",
        (Lang::Ru, ConfirmType) => "Введите имя диска для подтверждения:",
        (Lang::Kk, ConfirmType) => "Растау үшін диск атын енгізіңіз:",

        (Lang::En, ConfirmWrong) => "Name does not match",
        (Lang::Ru, ConfirmWrong) => "Имя не совпадает",
        (Lang::Kk, ConfirmWrong) => "Ат сәйкес келмейді",

        (Lang::En, Installing) => "Installing Linux Magziro...",
        (Lang::Ru, Installing) => "Установка Linux Magziro...",
        (Lang::Kk, Installing) => "Linux Magziro орнатылуда...",

        (Lang::En, Done) => "Installation complete",
        (Lang::Ru, Done) => "Установка завершена",
        (Lang::Kk, Done) => "Орнату аяқталды",

        (Lang::En, DoneHint) => "Installation complete. BEFORE rebooting: remove the ISO from the VM's DVD drive (or unplug the USB) and set Hard Disk first in the boot order. Otherwise the computer will start the installer again. Press Enter to reboot.",
        (Lang::Ru, DoneHint) => "Установка завершена. ПЕРЕД перезагрузкой: извлеките ISO из DVD виртуальной машины (или выньте флешку) и поставьте жёсткий диск первым в порядке загрузки. Иначе снова запустится установщик. Нажмите Enter для перезагрузки.",
        (Lang::Kk, DoneHint) => "Орнату аяқталды. Қайта қоспас БҰРЫН: ISO-ны виртуалды машинаның DVD дискісінен шығарыңыз (немесе флешканы алыңыз) және жүктеу тәртібінде қатты дискіні бірінші қойыңыз. Әйтпесе орнатушы қайта іске қосылады. Қайта қосу үшін Enter басыңыз.",

        (Lang::En, Failed) => "Installation failed",
        (Lang::Ru, Failed) => "Ошибка установки",
        (Lang::Kk, Failed) => "Орнату қатесі",

        (Lang::En, FailedHint) => "Log: /var/log/magziro-installer.log  (Enter to exit)",
        (Lang::Ru, FailedHint) => "Лог: /var/log/magziro-installer.log  (Enter — выход)",
        (Lang::Kk, FailedHint) => "Лог: /var/log/magziro-installer.log  (Enter — шығу)",

        (Lang::En, HelpNav) => "↑/↓ select   Enter next   Esc back",
        (Lang::Ru, HelpNav) => "↑/↓ выбор   Enter далее   Esc назад",
        (Lang::Kk, HelpNav) => "↑/↓ таңдау   Enter әрі қарай   Esc артқа",

        (Lang::En, NoDisks) => "No disks found",
        (Lang::Ru, NoDisks) => "Диски не найдены",
        (Lang::Kk, NoDisks) => "Дискілер табылмады",



    }
}
