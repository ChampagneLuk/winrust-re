//! The sections of the sidebar and the pages (tabs) each one holds: the mockup's `SEC0`. A page keeps its number of main.rs (what
//! `page_for` gives another program's address); this file only says where it stands, what it is called there and what stands beside it.
use winrust_common::glass;

use crate::{
    ABOUT_PAGE, APPS_PAGE, BT_PAGE, DEFAULTS_PAGE, KEYBOARD_PAGE, KEYS_PAGE, LIVE_PAGE, MENU_PAGE, MOUSE_PAGE, NET_PAGE, NOTIFY_PAGE, PERSONAL_PAGE, POWER_PAGE, PRIVACY_PAGE, REGION_PAGE, SEARCH_PAGE, SECURITY_PAGE, SOUND_PAGE, STORAGE_PAGE, TIME_PAGE, WU_PAGE,
};

/// How many sections there are; the last one ("This PC") is the card at the foot of the sidebar.
pub const SECTIONS: usize = 9;
pub const PC: usize = SECTIONS - 1;

/// The pages of a section, in the order of its tabs.
#[must_use]
pub const fn pages_of(s: usize) -> &'static [usize] {
    match s {
        0 => &[0, SOUND_PAGE],
        1 => &[NET_PAGE, BT_PAGE],
        2 => &[POWER_PAGE, STORAGE_PAGE],
        3 => &[PERSONAL_PAGE, LIVE_PAGE, MENU_PAGE],
        4 => &[APPS_PAGE, DEFAULTS_PAGE, NOTIFY_PAGE],
        5 => &[KEYBOARD_PAGE, MOUSE_PAGE, KEYS_PAGE],
        6 => &[PRIVACY_PAGE, SECURITY_PAGE],
        7 => &[TIME_PAGE, REGION_PAGE, SEARCH_PAGE],
        _ => &[WU_PAGE, ABOUT_PAGE],
    }
}

/// The section a page is in.
#[must_use]
pub fn of(page: usize) -> usize {
    (0..SECTIONS).find(|&s| pages_of(s).contains(&page)).unwrap_or(0)
}

/// Every page as the sidebar and the tabs show them, top to bottom and left to right.
pub fn order() -> impl Iterator<Item = usize> {
    (0..SECTIONS).flat_map(|s| pages_of(s).iter().copied())
}

/// The page `by` steps from `page` in that order; at either end it stays.
#[must_use]
pub fn step(page: usize, by: isize) -> usize {
    let all: Vec<usize> = order().collect();
    let at = all.iter().position(|&p| p == page).unwrap_or(0);
    all[at.saturating_add_signed(by).min(all.len() - 1)]
}

/// The coloured picture of a section (the card at the foot has the user's initial instead).
#[must_use]
pub const fn art(s: usize) -> Option<&'static [u8]> {
    Some(match s {
        0 => glass::SCREEN,
        1 => glass::NETWORK,
        2 => glass::POWER,
        3 => glass::PAINT,
        4 => glass::APPS,
        5 => glass::N_KEYS,
        6 => glass::SECURITY,
        7 => glass::SETTINGS,
        _ => return None,
    })
}

#[must_use]
pub fn name(s: usize) -> &'static str {
    match s {
        0 => t!("Экран и звук", "Display & sound", ja: "ディスプレイとサウンド", pt: "Tela e som", zh: "显示和声音"),
        1 => t!("Сеть и Bluetooth", "Network & Bluetooth", ja: "ネットワークと Bluetooth", pt: "Rede e Bluetooth", zh: "网络和蓝牙"),
        2 => t!("Питание и диски", "Power & storage", ja: "電源とストレージ", pt: "Energia e discos", zh: "电源和存储"),
        3 => t!("Персонализация", "Personalization", ja: "個人用設定", pt: "Personalização", zh: "个性化"),
        4 => t!("Приложения", "Apps", ja: "アプリ", pt: "Apps", zh: "应用"),
        5 => t!("Клавиатура и мышь", "Keyboard & mouse", ja: "キーボードとマウス", pt: "Teclado e mouse", zh: "键盘和鼠标"),
        6 => t!("Доступ и защита", "Privacy & security", ja: "プライバシーとセキュリティ", pt: "Privacidade e segurança", zh: "隐私和安全"),
        7 => t!("Время, язык, поиск", "Time, language, search", ja: "時刻、言語、検索", pt: "Hora, idioma, pesquisa", zh: "时间、语言、搜索"),
        _ => t!("Этот ПК", "This PC", ja: "この PC", pt: "Este PC", zh: "此电脑"),
    }
}

/// What a section holds, in a few words under its name.
#[must_use]
pub fn sub(s: usize) -> &'static str {
    match s {
        0 => t!("Дисплеи и громкость", "Displays, volume, devices", ja: "画面、音量、デバイス", pt: "Telas, volume", zh: "显示器、音量、设备"),
        1 => t!("Wi-Fi, кабель, устройства", "Wi-Fi, cable, devices", ja: "Wi-Fi、有線、デバイス", pt: "Wi-Fi, cabo, dispositivos", zh: "Wi-Fi、有线、设备"),
        2 => t!("Батарея, сон, диски", "Battery, sleep, disks", ja: "バッテリー、スリープ、ディスク", pt: "Bateria, suspensão", zh: "电池、睡眠、磁盘"),
        3 => t!("Тема, обои, меню", "Theme, wallpaper, menus", ja: "テーマ、壁紙、メニュー", pt: "Tema, fundo, menus", zh: "主题、壁纸、菜单"),
        4 => t!("Программы и уведомления", "Installed, default, alerts", ja: "インストール済み、既定、通知", pt: "Instalados, padrão, alertas", zh: "已安装、默认、通知"),
        5 => t!("Раскладки, сочетания", "Layouts, pointer, shortcuts", ja: "配列、ショートカット", pt: "Layouts, atalhos", zh: "布局、指针、快捷键"),
        6 => t!("Камера, антивирус", "Access, antivirus", ja: "アクセス、ウイルス対策", pt: "Acesso, antivírus", zh: "访问权限、防病毒"),
        7 => t!("Часы, регион, индекс", "Clock, region, index", ja: "時計、地域、インデックス", pt: "Relógio, região, índice", zh: "时钟、区域、索引"),
        _ => "",
    }
}

/// What a page is about: the line under the section's name while its tab is open.
#[must_use]
pub fn about(page: usize) -> &'static str {
    match page {
        SOUND_PAGE => t!("Где играет звук и насколько громко", "Where sound plays and how loud", ja: "音の出力先と音量", pt: "Onde o som toca e em que volume", zh: "声音从哪里播放、音量多大"),
        NET_PAGE => t!("Wi-Fi, кабель и VPN", "Wi-Fi, cable and VPN", ja: "Wi-Fi、有線、VPN", pt: "Wi-Fi, cabo e VPN", zh: "Wi-Fi、有线和 VPN"),
        BT_PAGE => t!("Наушники, мыши и другие устройства", "Headphones, mice and other devices", ja: "ヘッドホン、マウス、その他のデバイス", pt: "Fones, mouses e outros dispositivos", zh: "耳机、鼠标和其他设备"),
        POWER_PAGE => t!("Батарея, схема питания и сон", "Battery, power plan and sleep", ja: "バッテリー、電源プラン、スリープ", pt: "Bateria, plano de energia e suspensão", zh: "电池、电源计划和睡眠"),
        STORAGE_PAGE => t!("Чем заняты диски и что можно убрать", "What fills the disks and what can go", ja: "ディスクの使用状況と削除できるもの", pt: "O que ocupa os discos e o que pode sair", zh: "磁盘被什么占用、哪些可以清理"),
        PERSONAL_PAGE => t!("Тёмная или светлая, акцентный цвет и фон", "Dark or light, accent colour and background", ja: "ダークかライトか、アクセント カラー、背景", pt: "Escuro ou claro, cor de destaque e plano de fundo", zh: "深色或浅色、强调色和背景"),
        LIVE_PAGE => t!("Видео за значками рабочего стола", "Videos behind the desktop icons", ja: "デスクトップ アイコンの後ろの動画", pt: "Vídeos atrás dos ícones da área de trabalho", zh: "桌面图标后面的视频"),
        MENU_PAGE => t!("Что видно по щелчку правой кнопкой", "What shows up when you right-click", ja: "右クリックで表示されるもの", pt: "O que aparece ao clicar com o botão direito", zh: "右键单击时显示的内容"),
        APPS_PAGE => t!("Найти, упорядочить и удалить", "Find, sort and uninstall", ja: "検索、並べ替え、アンインストール", pt: "Encontrar, ordenar e desinstalar", zh: "查找、排序和卸载"),
        DEFAULTS_PAGE => t!("Какая программа открывает какие файлы", "Which app opens each kind of file", ja: "ファイルの種類ごとに開くアプリ", pt: "Qual app abre cada tipo de arquivo", zh: "每种文件由哪个应用打开"),
        NOTIFY_PAGE => t!("Кто может вас отвлечь и как", "Who can interrupt you and how", ja: "誰がどのように通知できるか", pt: "Quem pode interromper você e como", zh: "谁能打扰你、以何种方式"),
        KEYBOARD_PAGE => t!("Раскладки и ввод", "Layouts and typing", ja: "配列と入力", pt: "Layouts e digitação", zh: "布局和输入"),
        MOUSE_PAGE => t!("Указатель, кнопки и колесо", "Pointer, buttons and wheel", ja: "ポインター、ボタン、ホイール", pt: "Ponteiro, botões e roda", zh: "指针、按钮和滚轮"),
        KEYS_PAGE => t!("Клавиши для окон, снимков и приложений", "Keys for windows, screenshots and apps", ja: "ウィンドウ、スクリーンショット、アプリのキー", pt: "Teclas para janelas, capturas e apps", zh: "窗口、截图和应用的按键"),
        PRIVACY_PAGE => t!("Кто пользуется камерой, микрофоном и местоположением", "Who uses the camera, microphone and location", ja: "カメラ、マイク、位置情報を使うアプリ", pt: "Quem usa a câmera, o microfone e a localização", zh: "谁在使用相机、麦克风和位置"),
        SECURITY_PAGE => t!("Антивирус, брандмауэр и найденные угрозы", "Antivirus, firewall and found threats", ja: "ウイルス対策、ファイアウォール、検出された脅威", pt: "Antivírus, firewall e ameaças encontradas", zh: "防病毒、防火墙和发现的威胁"),
        TIME_PAGE => t!("Часы на панели и часовой пояс", "The clock on the bar and the time zone", ja: "バーの時計とタイム ゾーン", pt: "O relógio da barra e o fuso horário", zh: "任务栏上的时钟和时区"),
        REGION_PAGE => t!("Язык интерфейса и форматы", "Interface language and formats", ja: "表示言語と形式", pt: "Idioma da interface e formatos", zh: "界面语言和格式"),
        SEARCH_PAGE => t!("Где ищет поиск", "What search looks through", ja: "検索の対象", pt: "Onde a pesquisa procura", zh: "搜索会查找哪些位置"),
        WU_PAGE => t!("Обновления Windows и драйверов", "Updates for Windows and drivers", ja: "Windows とドライバーの更新", pt: "Atualizações do Windows e dos drivers", zh: "Windows 和驱动程序的更新"),
        ABOUT_PAGE => t!("Имя, оборудование и версии", "Device name, hardware and versions", ja: "デバイス名、ハードウェア、バージョン", pt: "Nome do dispositivo, hardware e versões", zh: "设备名称、硬件和版本"),
        _ => t!("Расположение дисплеев, разрешение и цвет", "Where displays sit, resolution and colour", ja: "ディスプレイの配置、解像度、色", pt: "Posição das telas, resolução e cor", zh: "显示器的位置、分辨率和颜色"),
    }
}

/// The page people look for next, and what they would call it there: the link under the page.
#[must_use]
pub fn related(page: usize) -> Option<(usize, &'static str)> {
    Some(match page {
        SOUND_PAGE => (BT_PAGE, t!("Подключить наушники", "Connect headphones", ja: "ヘッドホンを接続", pt: "Conectar fones de ouvido", zh: "连接耳机")),
        BT_PAGE => (SOUND_PAGE, t!("Где играет звук", "Where sound plays", ja: "音の出力先", pt: "Onde o som toca", zh: "声音从哪里播放")),
        POWER_PAGE => (0, t!("Яркость экрана", "Screen brightness", ja: "画面の明るさ", pt: "Brilho da tela", zh: "屏幕亮度")),
        STORAGE_PAGE => (APPS_PAGE, t!("Удалить приложения", "Uninstall apps", ja: "アプリをアンインストール", pt: "Desinstalar apps", zh: "卸载应用")),
        PERSONAL_PAGE => (0, t!("Ночной свет", "Night light", ja: "夜間モード", pt: "Luz noturna", zh: "夜间模式")),
        NOTIFY_PAGE => (SOUND_PAGE, t!("Громкость приложений", "Volume per app", ja: "アプリごとの音量", pt: "Volume por app", zh: "应用音量")),
        REGION_PAGE => (KEYBOARD_PAGE, t!("Раскладки клавиатуры", "Keyboard layouts", ja: "キーボード レイアウト", pt: "Layouts de teclado", zh: "键盘布局")),
        DEFAULTS_PAGE => (MENU_PAGE, t!("Меню правой кнопки", "Right-click menu", ja: "右クリック メニュー", pt: "Menu do botão direito", zh: "右键菜单")),
        _ => return None,
    })
}

/// "Section › Page", as the search names a page.
#[must_use]
pub fn path(page: usize) -> String {
    format!("{} \u{203a} {}", name(of(page)), crate::page_title(page))
}
