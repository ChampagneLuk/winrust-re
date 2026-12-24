//! The groups of the first pages, built from what `os()` says now: Display, Sound, Power, Storage, Network, Bluetooth,
//! Installed apps, Theme, About (the second round's pages are more.rs, Windows Update is wupage.rs), and what they keep
//! between two builds: the adapter whose details show, the radio, the programs read, the Apps page's order and search.

use super::*;

use std::cell::RefCell;

thread_local! { static EXPANDED: RefCell<Option<String>> = const { RefCell::new(None) } } // the adapter whose details show
thread_local! { pub(crate) static RADIO: std::cell::Cell<Option<(bool, bool)>> = const { std::cell::Cell::new(None) } }
thread_local! { static PROGRAMS: RefCell<Option<Vec<ext::App>>> = const { RefCell::new(None) } } // read when the Apps page opens
/// The times the "Pick a time" list of a scheduled restart offers.
pub const WU_TIMES: [&str; 6] = ["18:00", "20:00", "22:00", "23:30", "01:00", "04:00"];

thread_local! { pub(crate) static APP_SORT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) } } // 0 name, 1 size, 2 install date

/// The ways the Apps page orders its list.
pub(crate) const APP_SORTS: [fn() -> &'static str; 3] = [|| t!("Названию", "Name"), || t!("Размеру", "Size"), || t!("Дате установки", "Install date")];

/// "612 MB", "1.2 GB" (KB in); empty when the installer did not say.
fn size_text(kb: u64) -> String {
    match kb {
        0 => String::new(),
        k if k >= 1 << 20 => format!("{:.1} GB", k as f64 / f64::from(1 << 20)),
        k => format!("{} MB", (k / 1024).max(1)),
    }
}

thread_local! { pub(crate) static APP_QUERY: RefCell<String> = const { RefCell::new(String::new()) } } // what the Apps page's own search box holds

/// The Apps page's own search box now holds `q` (the page shows the programs whose name or publisher has it).
pub fn set_app_query(q: &str) {
    APP_QUERY.with_borrow_mut(|a| *a = q.to_string());
}

/// Shows or hides the details of the adapter named `name`.
pub fn toggle_adapter(name: &str) {
    EXPANDED.with_borrow_mut(|e| *e = if e.as_deref() == Some(name) { None } else { Some(name.to_string()) });
}

/// The Apps page reads the installed programs again the next time it is built.
pub fn forget_programs() {
    PROGRAMS.with_borrow_mut(|p| *p = None);
}

/// The Wi-Fi switch: None (drawn disabled) without an adapter or with the hardware switch off.
fn radio_on() -> Option<bool> {
    RADIO.get().filter(|r| r.1).map(|r| r.0)
}

fn sound_muted() -> Option<bool> {
    os().audio_muted(false)
}

fn mic_muted() -> Option<bool> {
    os().audio_muted(true)
}

/// Lit bars (1..=4) for a WLAN signal quality (0..=100).
pub fn bars(q: u32) -> u32 {
    match q {
        0..=19 => 1,
        20..=44 => 2,
        45..=69 => 3,
        _ => 4,
    }
}

fn wifi_note(n: &wifi::Net) -> String {
    use wifi::Sec::*;
    match (n.connected, &n.profile, n.sec) {
        (true, ..) => t!("Подключено  ·  интернет", "Connected  ·  Internet", ja: "接続済み  ·  インターネット", pt: "Conectado  ·  Internet", zh: "已连接  ·  Internet").into(),
        (_, Some(_), _) => t!("Сохранена", "Saved", ja: "保存済み", pt: "Salva", zh: "已保存").into(),
        (_, _, None) if n.eap.is_some() => t!("Корпоративная (802.1X)  ·  имя и пароль", "Enterprise (802.1X)  ·  user name and password", ja: "エンタープライズ (802.1X)  ·  ユーザー名とパスワード", pt: "Empresarial (802.1X)  ·  nome de usuário e senha", zh: "企业级 (802.1X)  ·  用户名和密码").into(),
        (_, _, None) => t!("Корпоративная, сертификатом: не поддерживается", "Enterprise with certificates: not supported", ja: "証明書を使うエンタープライズ: 非対応", pt: "Empresarial com certificados: sem suporte", zh: "证书认证的企业级网络：不支持").into(),
        (_, _, Some(Open | Owe)) => t!("Открытая сеть", "Open network", ja: "オープン ネットワーク", pt: "Rede aberta", zh: "开放网络").into(),
        (_, _, Some(s)) => {
            let kind = match s {
                Wep { .. } => "WEP",
                Wpa { .. } => "WPA",
                Wpa3 => "WPA3",
                _ => "WPA2",
            };
            tf!("Защищена  ·  {}", "Secured  ·  {}", ja: "セキュリティ保護あり  ·  {}", pt: "Protegida  ·  {}", zh: "已加密  ·  {}", kind)
        }
    }
}

/// The status card of the Network page: how this PC is connected, or what to do about it.
#[must_use]
pub fn network_hero(adapters: &[net::Adapter], radio: Option<(bool, bool)>, connected: Option<&wifi::Net>, air: Option<bool>) -> Hero {
    let online = |a: &&net::Adapter| a.up && a.internet != Some(false);
    let line = |a: &net::Adapter, first: &str| {
        let ip = a.ipv4.first().map(|(ip, _)| ip.to_string());
        [Some(first.to_string()), net::speed_text(a.speed), ip, Some(t!("Интернет", "Internet").to_string())].into_iter().flatten().collect::<Vec<_>>().join(" \u{b7} ")
    };
    if let Some(a) = adapters.iter().filter(|a| !a.wifi).find(online) {
        return Hero { d: look::ETHERNET, tone: Tone::Good, title: t!("Подключено по Ethernet", "Connected via Ethernet").into(), sub: line(a, &a.desc), act: None, cmd: None };
    }
    if let Some(a) = adapters.iter().filter(|a| a.wifi).find(online) {
        let first = connected.map_or_else(|| a.name.clone(), |n| n.ssid.clone());
        return Hero { d: look::WIFI, tone: Tone::Good, title: t!("Подключено по Wi-Fi", "Connected via Wi-Fi").into(), sub: line(a, &first), act: None, cmd: None };
    }
    let (sub, act) = if air == Some(true) {
        (t!("Включён режим «в самолёте»", "Airplane mode is on").to_string(), Some((t!("Выключить режим «в самолёте»", "Turn off airplane mode").to_string(), Op::Air)))
    } else if radio.is_none() {
        (t!("Подключите сетевой кабель", "Plug in a network cable").to_string(), None)
    } else if radio.is_some_and(|r| r.0 && r.1) {
        (t!("Выберите сеть Wi-Fi ниже или подключите кабель", "Pick a Wi-Fi network below or plug in a cable").to_string(), None)
    } else {
        (t!("Включите Wi-Fi или подключите сетевой кабель", "Turn on Wi-Fi or plug in a network cable").to_string(), radio.is_some_and(|r| r.1).then(|| (t!("Включить Wi-Fi", "Turn on Wi-Fi").to_string(), Op::Radio)))
    };
    Hero { d: look::WIFI_OFF, tone: Tone::Bad, title: t!("Нет подключения", "Not connected").into(), sub, act, cmd: None }
}

pub(crate) fn network_rows() -> Vec<Group> {
    let o = os();
    let (adapters, radio) = (o.net_adapters(), o.wifi_radio());
    RADIO.set(radio);
    let nets = if radio.is_some() { o.wifi_list() } else { vec![] };
    let air = o.bt_state().air;
    let mut gs = vec![Group::new(t!("Состояние", "Status")).extra(Extra::Hero(network_hero(&adapters, radio, nets.iter().find(|n| n.connected), air)))];
    if !adapters.is_empty() {
        let rows = adapters
            .into_iter()
            .map(|a| {
                let open = EXPANDED.with_borrow(|e| e.as_deref() == Some(a.name.as_str()));
                let (tone, tile) = if a.up && a.internet != Some(false) { (Tone::Good, Tile::Lit(if a.wifi { look::WIFI } else { look::ETHERNET })) } else { (Tone::Dim, Tile::Quiet(if a.wifi { look::WIFI } else { look::ETHERNET })) };
                let sub = format!("{}  ·  {}", a.status(), a.summary());
                Line::new(Row::Adapter(a, open)).subtitle(sub).tone(tone).tile(tile)
            })
            .collect();
        gs.push(Group::new(t!("Подключения", "Connections", ja: "接続", pt: "Conexões", zh: "连接")).rows(rows));
    }
    if let Some((_, hw)) = radio {
        let label: String = if hw { "Wi-Fi".into() } else { t!("Wi-Fi выключен кнопкой на устройстве", "Wi-Fi is off by the hardware switch", ja: "Wi-Fi がハードウェア スイッチでオフになっています", pt: "O Wi-Fi está desligado pela chave de hardware", zh: "Wi-Fi 已被硬件开关关闭").into() };
        let on = radio_on().unwrap_or(false) && air != Some(true);
        let sub = if air == Some(true) { t!("Включён режим «в самолёте»", "Airplane mode is on").to_string() } else if on { nets.iter().find(|n| n.connected).map_or_else(|| t!("Нет подключения", "Not connected").to_string(), |n| tf!("Подключено к {}", "Connected to {}", n.ssid)) } else { t!("Выключен", "Off").to_string() };
        let mut g = Group::new("Wi-Fi").rows(vec![Line::new(Row::Switch(label, radio_on, Op::Radio)).key("wifi-radio").subtitle(sub).tile(Tile::Solid(look::WIFI, 0x2f7bf6))]);
        if air == Some(true) {
            g = g.note(t!("Выключен в режиме «в самолёте»", "Off in airplane mode"));
        }
        gs.push(g);
        if on {
            let mut rows: Vec<Line> = nets
                .into_iter()
                .take(12)
                .map(|n| {
                    let note = wifi_note(&n);
                    let (tile, tone) = if n.connected { (Tile::Lit(look::WIFI), Tone::Good) } else { (Tile::Quiet(look::WIFI), Tone::Dim) };
                    let (q, lock, w, key) = (bars(n.quality), n.sec.is_none_or(|s| s.needs_key()), if n.connected { 600 } else { 500 }, format!("wifi:{}", n.ssid));
                    let mut l = Line::new(Row::Wifi(n, note.clone())).key(key).subtitle(note).tone(tone).tile(tile).weight(w);
                    (l.bars, l.lock) = (Some(q), lock);
                    l
                })
                .collect();
            rows.sort_by_key(|l| !matches!(&l.row, Row::Wifi(n, _) if n.connected));
            if radio.is_some_and(|r| r.0 && r.1) {
                rows.push(Line::new(Row::Cycle(t!("Другая сеть…", "Other network…", ja: "その他のネットワーク…", pt: "Outra rede…", zh: "其他网络…").into(), String::new, Op::Hidden)).key("wifi:other").subtitle(t!("Скрытая сеть: введите её имя", "Hidden network: type its name")).tile(Tile::Quiet(look::PLUS)));
            }
            gs.push(Group::new(t!("Сети", "Networks")).note(t!("Правый клик по сохранённой сети: забыть", "Right click a saved network to forget it")).act(t!("Обновить", "Refresh"), false, GAct::WifiRefresh).rows(rows));
        }
    } else {
        gs.push(Group::new("Wi-Fi").empty(t!("В этом ПК нет адаптера Wi-Fi · USB-адаптер добавит его", "No Wi-Fi adapter in this PC \u{b7} a USB Wi-Fi adapter adds one")));
    }
    let vpns = o.vpns();
    let mut g = Group::new(t!("VPN-подключения", "VPN connections", ja: "VPN 接続", pt: "Conexões VPN", zh: "VPN 连接"));
    if vpns.is_empty() {
        g = g.empty(t!("не настроены", "none set up", ja: "未設定", pt: "nenhuma configurada", zh: "尚未设置"));
    }
    let rows = vpns
        .into_iter()
        .map(|v| {
            let state = if v.on { t!("Подключено", "Connected", ja: "接続済み", pt: "Conectado", zh: "已连接") } else { t!("Отключено", "Disconnected", ja: "切断", pt: "Desconectado", zh: "已断开") };
            let (tone, tile) = if v.on { (Tone::Good, Tile::Lit(look::SHIELD)) } else { (Tone::Dim, Tile::Quiet(look::SHIELD)) };
            Line::new(Row::Item(v.name.clone(), state.into(), Cmd::Vpn(v))).subtitle(state).tone(tone).tile(tile)
        })
        .collect();
    gs.push(g.rows(rows));
    let proxy_row = toggle_row(t!("Использовать прокси-сервер", "Use a proxy server", ja: "プロキシ サーバーを使う", pt: "Usar um servidor proxy", zh: "使用代理服务器"), ext::INET, "ProxyEnable", 1, 0);
    let proxy_on = is_on(o.reg_dword(ext::INET, "ProxyEnable"), 1, 0);
    let mut rows = vec![Line::new(proxy_row).key("proxy").subtitle(if proxy_on { o.proxy_text() } else { t!("Выключен", "Off").to_string() })];
    if proxy_on {
        rows.push(Line::new(Row::Cycle(t!("Адрес прокси-сервера", "Proxy address", ja: "プロキシ アドレス", pt: "Endereço do proxy", zh: "代理地址").into(), proxy_text, Op::Proxy)).key("proxy-addr"));
        rows.push(Line::new(Row::Cycle(t!("Скрипт настройки (PAC)", "Setup script (PAC)", ja: "セットアップ スクリプト (PAC)", pt: "Script de configuração (PAC)", zh: "设置脚本 (PAC)").into(), pac_text, Op::Pac)).key("pac-addr"));
    }
    gs.push(Group::new(t!("Прокси-сервер", "Proxy", ja: "プロキシ", pt: "Proxy", zh: "代理")).rows(rows));
    gs
}

pub(crate) fn toggle_row(label: &str, key: &'static str, name: &'static str, on_when: u32, default: u32) -> Row {
    Row::Toggle { label: label.into(), key, name, on_when, default }
}

pub(crate) fn display_rows() -> Vec<Group> {
    let o = os();
    let layout = o.display_layout();
    let mut gs = vec![];
    if layout.len() > 1 {
        gs.push(Group::new(t!("Дисплеи", "Displays", ja: "ディスプレイ", pt: "Telas", zh: "显示器")).note(tf!("подключено: {}", "{} connected", layout.len())).extra(Extra::Arrange));
    }
    if o.display_connected() > 1 {
        gs.push(Group::new(t!("Несколько экранов", "Multiple displays", ja: "複数のディスプレイ", pt: "Várias telas", zh: "多显示器")).rows(vec![Line::new(Row::Cycle(t!("Когда подключено два экрана", "When two displays are connected").into(), topo_text, Op::Topology)).key("topology")]));
    }
    let (n, name) = o.display_monitor_info().map_or((1, String::new()), |(n, _, name, _)| (n, name));
    let mut rows = Vec::new();
    if o.gauge(more::Gauge::Brightness).is_some() {
        rows.push(Line::new(Row::Gauge(t!("Яркость", "Brightness", ja: "明るさ", pt: "Brilho", zh: "亮度").into(), more::Gauge::Brightness)).key("brightness").tile(Tile::Quiet(look::SUN)));
    }
    rows.extend([
        Line::new(Row::Cycle(t!("Разрешение", "Resolution", ja: "解像度", pt: "Resolução", zh: "分辨率").into(), res_text, Op::Res)),
        Line::new(Row::Cycle(t!("Частота обновления", "Refresh rate", ja: "リフレッシュ レート", pt: "Taxa de atualização", zh: "刷新率").into(), hz_text, Op::Hz)),
        Line::new(Row::Cycle(t!("Масштаб", "Scale", ja: "拡大縮小", pt: "Escala", zh: "缩放").into(), scale_text, Op::Scale)),
        Line::new(Row::Cycle(t!("Ориентация", "Orientation", ja: "向き", pt: "Orientação", zh: "方向").into(), orient_text, Op::Orient)),
    ]);
    if o.display_hdr().is_some() {
        rows.push(Line::new(Row::Switch(t!("HDR", "HDR", ja: "HDR", pt: "HDR", zh: "HDR").into(), hdr_on, Op::Hdr)).subtitle(t!("Ярче блики в играх и видео, которые это поддерживают", "Brighter highlights in games and videos that support it")));
    }
    let mut main = Line::new(Row::Cycle(t!("Основной дисплей", "Main display", ja: "メイン ディスプレイ", pt: "Tela principal", zh: "主显示器").into(), primary_text, Op::Primary));
    if matches!(o.display_monitor_info(), Some((_, _, _, true))) {
        main.badge = Some((main.val.clone(), Tone::Accent));
    }
    rows.push(main);
    gs.push(Group::new(tf!("Дисплей {}", "Display {}", ja: "ディスプレイ {}", pt: "Tela {}", zh: "显示器 {}", n)).note(name).rows(rows));
    let mut colour = vec![Line::new(Row::Switch(t!("Ночной свет", "Night light", ja: "夜間モード", pt: "Luz noturna", zh: "夜间模式").into(), night_on, Op::Night)).subtitle(t!("Тёплые цвета меньше утомляют глаза вечером", "Warmer colours that are easier on the eyes at night")).tile(Tile::Soft(look::MOON, Tone::Warn))];
    if o.night_kelvin() != 0 {
        let mut strength = Line::new(Row::Cycle(t!("Сила", "Strength").into(), night_text, Op::Night)).key("night-strength");
        if let Some(shown) = o.night_limit() {
            strength = strength.subtitle(tf!("Windows не даёт {} K: стоит {} K", "Windows caps {} K at {} K", ja: "{} K は不可。実際は {} K", pt: "O Windows limita {} K a {} K", zh: "{} K 被限制为 {} K", o.night_kelvin(), shown)).tone(Tone::Warn);
        }
        colour.push(strength);
    }
    gs.push(Group::new(t!("Цвет", "Colour", ja: "色", pt: "Cor", zh: "颜色")).rows(colour));
    gs
}

/// `l` with the level its source has now.
fn leveled(mut l: Line, levels: &[(audio::Src, f32)], src: audio::Src) -> Line {
    l.level = levels.iter().find(|v| v.0 == src).map(|v| v.1);
    l
}

pub(crate) fn sound_rows() -> Vec<Group> {
    let o = os();
    let levels = o.meter_levels();
    let bt = o.bt_state();
    let cards: Vec<Dev> = o
        .audio_devices(false)
        .iter()
        .map(|d| {
            let (name, sub) = split_dev(&d.name);
            // a headset the Bluetooth page knows says its battery here too
            let battery = bt.paired.iter().filter(|p| p.connected && !p.name.is_empty() && d.name.contains(&p.name)).find_map(|p| p.battery);
            Dev { name: name.into(), sub: sub.into(), icon: output_icon(&d.name), battery, on: d.default }
        })
        .collect();
    let out = Group::new(t!("Где играет звук", "Play sound on", ja: "音の出力先", pt: "Reproduzir som em", zh: "声音输出到"));
    let out = if cards.is_empty() { out.empty(t!("Нет устройств, на которых можно играть звук", "No device to play sound on", ja: "音を出力できるデバイスがありません", pt: "Nenhum dispositivo para reproduzir som", zh: "没有可播放声音的设备")) } else { out.extra(Extra::Devs(Devs { cards, pick: true })) };
    let mut gs = vec![
        out.hid(vec![Line::new(Row::Cycle(t!("Устройство вывода", "Output device", ja: "出力デバイス", pt: "Dispositivo de saída", zh: "输出设备").into(), out_dev_text, Op::OutDev))]).rows(vec![
            leveled(Line::new(Row::Slider(t!("Громкость", "Volume", ja: "音量", pt: "Volume", zh: "音量").into(), audio::Src::Out)).mute(Op::Mute, sound_muted().unwrap_or(false)), &levels, audio::Src::Out),
        ]),
        Group::new(t!("Ввод", "Input", ja: "入力", pt: "Entrada", zh: "输入")).rows(vec![
            Line::new(Row::Cycle(t!("Устройство ввода", "Input device", ja: "入力デバイス", pt: "Dispositivo de entrada", zh: "输入设备").into(), in_dev_text, Op::InDev)),
            {
                let muted = mic_muted().unwrap_or(false);
                let l = Line::new(Row::Slider(t!("Микрофон", "Microphone", ja: "マイク", pt: "Microfone", zh: "麦克风").into(), audio::Src::Mic)).mute(Op::MicMute, muted);
                if muted { l.subtitle(t!("Выключен · приложения слышат тишину", "Muted \u{b7} apps hear silence")) } else { l }
            },
        ]),
    ];
    let apps = o.audio_apps();
    let mut g = Group::new(t!("Громкость приложений", "Volume per app", ja: "アプリごとの音量", pt: "Volume por app", zh: "应用音量")).note(t!("Приложения со звуком сейчас", "Apps with sound right now"));
    if apps.is_empty() {
        g = g.empty(t!("Приложений со звуком сейчас нет", "No apps are playing sound right now"));
    }
    g = g.rows(
        apps.into_iter()
            .map(|(pid, name)| {
                let l = Line::new(Row::Slider(name, audio::Src::App(pid))).key(format!("app:{pid}")).tile(Tile::Quiet(look::SPEAKER)).mute(Op::AppMute(pid), o.audio_app_muted(pid).unwrap_or(false));
                leveled(l, &levels, audio::Src::App(pid))
            })
            .collect(),
    );
    gs.push(g);
    gs
}

/// "Speakers (Realtek Audio)" and "Speakers · Realtek Audio" as the name of the device and what it is part of.
#[must_use]
pub fn split_dev(name: &str) -> (&str, &str) {
    if let Some((a, b)) = name.split_once(" \u{b7} ") {
        return (a.trim(), b.trim());
    }
    // the part Windows appends is the last one in brackets, with the brackets of its own inside: "Speakers (Realtek(R) Audio)"
    match name.strip_suffix(')').and_then(|n| n.split_once(" (")) {
        Some((a, b)) if !a.trim().is_empty() && !b.is_empty() => (a.trim(), b.trim()),
        _ => (name, ""),
    }
}

/// A glyph for a playback device, guessed from its name.
fn output_icon(name: &str) -> &'static str {
    let n = name.to_lowercase();
    if ["hdmi", "displayport", "nvidia high definition", "display audio", "monitor"].iter().any(|k| n.contains(k)) {
        return look::DESKTOP;
    }
    match device_icon(name) {
        g if g == look::BLUETOOTH => if ["наушник", "ヘッドホン", "fones", "耳机"].iter().any(|k| n.contains(k)) { look::HEADPHONES } else { look::SPEAKER },
        g => g,
    }
}

pub(crate) fn power_rows() -> Vec<Group> {
    let o = os();
    let bat = o.power_battery();
    let plan = Line::new(Row::Cycle(t!("Схема питания", "Power plan", ja: "電源プラン", pt: "Plano de energia", zh: "电源计划").into(), plan_text, Op::Plan));
    // the two times are of the power source the PC runs on: with a battery the page says which
    let source = match bat {
        None => "",
        Some(b) if b.ac => t!("Время выключения и сна: от сети", "Screen and sleep times: plugged in", ja: "画面オフとスリープの時間: 電源接続時", pt: "Tempos de tela e suspensão: na tomada", zh: "关屏和睡眠时间：接通电源时"),
        Some(_) => t!("Время выключения и сна: от батареи", "Screen and sleep times: on battery", ja: "画面オフとスリープの時間: バッテリー使用時", pt: "Tempos de tela e suspensão: na bateria", zh: "关屏和睡眠时间：使用电池时"),
    };
    vec![
        Group::new(if bat.is_some() { t!("Батарея", "Battery", ja: "バッテリー", pt: "Bateria", zh: "电池") } else { t!("Источник питания", "Power source", ja: "電源", pt: "Fonte de energia", zh: "电源") }).extra(Extra::Battery(bat)),
        Group::new(t!("Питание", "Power", ja: "電源", pt: "Energia", zh: "电源")).note(source).rows(vec![
            plan,
            Line::new(Row::Cycle(t!("Отключать экран через", "Turn screen off after", ja: "ディスプレイの電源を切るまでの時間", pt: "Desligar a tela após", zh: "在此时间后关闭屏幕").into(), screen_text, Op::Screen)),
            Line::new(Row::Cycle(t!("Переходить в сон через", "Sleep after", ja: "スリープするまでの時間", pt: "Suspender após", zh: "在此时间后进入睡眠").into(), sleep_text, Op::Sleep)),
        ]),
    ]
}

pub(crate) fn storage_rows() -> Vec<Group> {
    let o = os();
    let drives = o
        .power_drives()
        .into_iter()
        .map(|(l, free, total)| {
            let drive = tf!("Диск {}:", "Drive {}:", ja: "ドライブ {}:", pt: "Unidade {}:", zh: "驱动器 {}:", l);
            Drive {
                name: o.drive_model(l).map_or_else(|| drive.clone(), |m| format!("{drive} \u{b7} {m}")),
                txt: tf!("{} свободно из {}", "{} free of {}", ja: "{} 空き / {}", pt: "{} livres de {}", zh: "{} 可用，共 {}", power::size(free), power::size(total)),
                parts: drive_bar(total.saturating_sub(free), total, o.drive_parts(l)),
            }
        })
        .collect();
    let bin = o.bin_bytes();
    let temp_ready = o.temp_measured();
    let mut temp = Line::new(Row::Item(t!("Временные файлы", "Temporary files", ja: "一時ファイル", pt: "Arquivos temporários", zh: "临时文件").into(), o.temp_text(), Cmd::CleanTemp)).subtitle(t!("Старше суток", "Older than a day", ja: "1 日以上前のもの", pt: "Com mais de um dia", zh: "超过一天的"));
    temp.busy = !temp_ready;
    let bin_text = match bin {
        None => t!("считаю…", "measuring…", ja: "測定中…", pt: "medindo…", zh: "正在计算…").into(),
        Some(0) => t!("пуста", "empty", ja: "空", pt: "vazia", zh: "空").into(),
        Some(b) => power::size(b),
    };
    let mut recycle = Line::new(Row::Item(t!("Корзина", "Recycle Bin", ja: "ごみ箱", pt: "Lixeira", zh: "回收站").into(), bin_text, Cmd::EmptyBin)).subtitle(match bin {
        None | Some(0) => String::new(),
        Some(b) => power::size(b),
    });
    recycle.busy = bin.is_none();
    vec![
        Group::new(t!("Хранилище", "Storage", ja: "ストレージ", pt: "Armazenamento", zh: "存储")).extra(Extra::Drives(drives)),
        Group::new(t!("Очистка", "Clean up", ja: "ディスク クリーンアップ", pt: "Limpeza de disco", zh: "磁盘清理")).rows(vec![
            Line::new(toggle_row(t!("Контроль памяти", "Storage Sense", ja: "ストレージ センサー", pt: "Sensor de Armazenamento", zh: "存储感知"), STORAGE_SENSE, "01", 1, 0)).key("storage-sense").subtitle(t!("Сам удаляет временные файлы и старое из корзины", "Removes temporary files and old Recycle Bin items on its own", ja: "一時ファイルとごみ箱の古い項目を自動で削除します", pt: "Remove sozinho arquivos temporários e itens antigos da Lixeira", zh: "自动删除临时文件和回收站中的旧项目")),
            temp,
            recycle,
        ]),
    ]
}

/// The bar of a drive: programs and files, Windows' own, and what the cleanup rows below could free (the last two only
/// where there is any; together with the first they are the used space).
pub(crate) fn drive_bar(used: u64, total: u64, (system, cleanable): (u64, u64)) -> Vec<(f32, Hue, String)> {
    let share = |b: u64| if total == 0 { 0.0 } else { b as f32 / total as f32 };
    let system = system.min(used);
    let cleanable = cleanable.min(used - system);
    let files = used - system - cleanable;
    let mut v = vec![(share(files), Hue::Accent, tf!("Приложения и файлы {}", "Apps and files {}", ja: "アプリとファイル {}", pt: "Apps e arquivos {}", zh: "应用和文件 {}", power::size(files)))];
    if system > 0 {
        v.push((share(system), Hue::Soft, tf!("Система {}", "System {}", ja: "システム {}", pt: "Sistema {}", zh: "系统 {}", power::size(system))));
    }
    if cleanable >= 1 << 20 {
        v.push((share(cleanable), Hue::Yellow, tf!("Можно очистить {}", "Can be cleaned {}", ja: "削除できる項目 {}", pt: "Pode ser limpo {}", zh: "可清理 {}", power::size(cleanable))));
    }
    v
}

/// A glyph for a Bluetooth device, guessed from its name (the radio API gives no kind).
#[must_use]
pub fn device_icon(name: &str) -> &'static str {
    let n = name.to_lowercase();
    let has = |ks: &[&str]| ks.iter().any(|k| n.contains(k));
    if has(&["keyboard", "keychron", "k3", "mx keys"]) {
        "M3 7h18v10H3zM7 11h.01M11 11h.01M15 11h.01M8 14h8"
    } else if has(&["mouse", "master", "mx "]) {
        "M12 3a6 6 0 0 1 6 6v6a6 6 0 0 1-12 0V9a6 6 0 0 1 6-6zM12 7v3"
    } else if has(&["car", "jvc", "auto"]) {
        "M5 16l1.5-5h11L19 16M4 16h16v3H4zM7.5 17.5h.01M16.5 17.5h.01"
    } else if has(&["tab", "ipad"]) {
        "M6 3h12v18H6zM11.5 18h1"
    } else if has(&["buds", "airpods", "pods"]) {
        "M8 6a3 3 0 0 1 3 3v6H8a3 3 0 0 1 0-6zM16 6a3 3 0 0 0-3 3v6h3a3 3 0 0 0 0-6z"
    } else if has(&["wh-", "head", "wf-", "bose"]) {
        look::HEADPHONES
    } else if has(&["speaker", "flip", "jbl", "boom"]) {
        "M7 3h10v18H7zM12 14a2.5 2.5 0 1 0 0 .01M12 7h.01"
    } else if has(&["pixel", "iphone", "galaxy s", "phone"]) {
        "M8 3h8v18H8zM11.5 18h1"
    } else {
        look::BLUETOOTH
    }
}

/// What kind of device a Bluetooth device is, guessed from its name as `device_icon` guesses its glyph (the radio API gives no kind).
#[must_use]
pub fn device_kind(name: &str) -> &'static str {
    let n = name.to_lowercase();
    let has = |ks: &[&str]| ks.iter().any(|k| n.contains(k));
    if has(&["keyboard", "keychron", "k3", "mx keys"]) {
        t!("Клавиатура", "Keyboard", ja: "キーボード", pt: "Teclado", zh: "键盘")
    } else if has(&["mouse", "master", "mx "]) {
        t!("Мышь", "Mouse", ja: "マウス", pt: "Mouse", zh: "鼠标")
    } else if has(&["buds", "airpods", "pods"]) {
        t!("Наушники-вкладыши", "Earbuds", ja: "イヤホン", pt: "Fones intra-auriculares", zh: "耳塞式耳机")
    } else if has(&["wh-", "head", "wf-", "bose"]) {
        t!("Наушники", "Headphones", ja: "ヘッドホン", pt: "Fones de ouvido", zh: "耳机")
    } else if has(&["car", "jvc", "auto"]) {
        t!("Автомагнитола", "Car audio", ja: "カーオーディオ", pt: "Áudio automotivo", zh: "车载音响")
    } else if has(&["speaker", "flip", "jbl", "boom"]) {
        t!("Колонка", "Speaker", ja: "スピーカー", pt: "Caixa de som", zh: "扬声器")
    } else if has(&["tab", "ipad"]) {
        t!("Планшет", "Tablet", ja: "タブレット", pt: "Tablet", zh: "平板电脑")
    } else if has(&["pixel", "iphone", "galaxy s", "phone"]) {
        t!("Телефон", "Phone", ja: "スマートフォン", pt: "Telefone", zh: "手机")
    } else {
        t!("Устройство Bluetooth", "Bluetooth device", ja: "Bluetooth デバイス", pt: "Dispositivo Bluetooth", zh: "蓝牙设备")
    }
}

pub(crate) fn bt_rows() -> Vec<Group> {
    let o = os();
    let s = o.bt_state();
    let on = s.bt == Some(true) && s.air != Some(true);
    let label: String = if s.bt.is_some() { "Bluetooth".into() } else { t!("Bluetooth: адаптера нет", "Bluetooth: no adapter", ja: "Bluetooth: アダプターなし", pt: "Bluetooth: sem adaptador", zh: "蓝牙：没有适配器").into() };
    let pc = o.computer_name();
    let sub = if s.air == Some(true) { t!("Выключен в режиме «в самолёте»", "Off in airplane mode").to_string() } else if on { tf!("Виден устройствам рядом как {}", "Visible to nearby devices as {}", pc) } else { t!("Выключен", "Off").to_string() };
    let mut gs = vec![Group::new("").rows(vec![
        Line::new(Row::Switch(label, bt_on, Op::Bt)).key("bt-radio").subtitle(sub).tile(Tile::Solid(look::BLUETOOTH, 0x2563eb)),
        Line::new(Row::Switch(t!("Режим «в самолёте»", "Airplane mode", ja: "機内モード", pt: "Modo avião", zh: "飞行模式").into(), air_on, Op::Air)).subtitle(t!("Выключает Wi-Fi и Bluetooth", "Turns off Wi-Fi and Bluetooth")).tile(Tile::Solid(look::PLANE, 0xf08c1a)),
    ])];
    // the cards say what a line has no room for: the name and the state apart, the battery as a bar
    let cards = s
        .paired
        .iter()
        .map(|d| Dev {
            name: d.name.clone(),
            sub: if !on { t!("Bluetooth выключен", "Bluetooth is off", ja: "Bluetooth はオフです", pt: "O Bluetooth está desativado", zh: "蓝牙已关闭") } else if d.connected { t!("Подключено", "Connected", ja: "接続済み", pt: "Conectado", zh: "已连接") } else { t!("Не подключено", "Not connected", ja: "未接続", pt: "Não conectado", zh: "未连接") }.into(),
            icon: device_icon(&d.name),
            battery: d.battery.filter(|_| on && d.connected),
            on: on && d.connected,
        })
        .collect();
    let paired: Vec<Line> = s
        .paired
        .iter()
        .map(|d| {
            let st: String = if !on {
                t!("Bluetooth выключен", "Bluetooth is off", ja: "Bluetooth はオフです", pt: "O Bluetooth está desativado", zh: "蓝牙已关闭").into()
            } else if d.connected {
                let st = t!("Подключено", "Connected", ja: "接続済み", pt: "Conectado", zh: "已连接");
                d.battery.map_or_else(|| st.to_string(), |b| tf!("{} · батарея {}%", "{} \u{b7} battery {}%", ja: "{} \u{b7} バッテリー {}%", pt: "{} \u{b7} bateria {}%", zh: "{} \u{b7} 电量 {}%", st, b))
            } else {
                t!("Сопряжено · не подключено", "Paired \u{b7} not connected").into()
            };
            let live = on && d.connected;
            let mut l = Line::new(Row::Item(d.name.clone(), st.clone(), Cmd::BtUnpair(d.id.clone()))).key(format!("bt:{}", d.id)).subtitle(st).tone(if live { Tone::Good } else { Tone::Dim }).tile(if live { Tile::Lit(device_icon(&d.name)) } else { Tile::Quiet(device_icon(&d.name)) });
            // the unfolded line's first button: 0 connects, 1 disconnects (only what the audio driver can let go)
            l.cur = if !d.connected { Some(0) } else { d.audio.then_some(1) };
            l
        })
        .collect();
    let g = Group::new(t!("Сопряжённые устройства", "Paired devices", ja: "ペアリング済みデバイス", pt: "Dispositivos pareados", zh: "已配对设备"));
    gs.push(if paired.is_empty() {
        g.empty(t!("Сопряжённых устройств пока нет", "No paired devices yet", ja: "ペアリング済みのデバイスはまだありません", pt: "Nenhum dispositivo pareado ainda", zh: "还没有已配对的设备"))
    } else {
        g.note(t!("Нажмите на устройство, чтобы подключить, отключить или удалить его", "Click a device to connect, disconnect or remove it", ja: "デバイスをクリックして接続、切断、削除します", pt: "Clique em um dispositivo para conectar, desconectar ou remover", zh: "点击设备可连接、断开或删除")).extra(Extra::Devs(Devs { cards, pick: false })).rows(paired)
    });
    if on {
        let near: Vec<Line> = s
            .nearby
            .iter()
            .filter(|d| !s.paired.iter().any(|p| p.id == d.id))
            .map(|d| Line::new(Row::Item(d.name.clone(), t!("Сопрячь", "Pair", ja: "ペアリング", pt: "Parear", zh: "配对").into(), Cmd::BtPair(d.id.clone()))).key(format!("near:{}", d.id)).subtitle(t!("Готово к сопряжению", "Ready to pair", ja: "ペアリングの準備ができました", pt: "Pronto para parear", zh: "可以配对")).tile(Tile::Quiet(device_icon(&d.name))))
            .collect();
        let mut g = Group::new(t!("Устройства поблизости", "Nearby devices", ja: "近くのデバイス", pt: "Dispositivos próximos", zh: "附近的设备")).act(if s.scanning { t!("Поиск", "Searching") } else { t!("Найти устройства", "Find devices", ja: "デバイスを検索", pt: "Procurar dispositivos", zh: "查找设备") }, s.scanning, GAct::Cmd(Cmd::BtScan));
        g.radar = s.scanning;
        g.empty = if !s.scanning && near.is_empty() { t!("Нажмите «Найти устройства» и переведите своё в режим сопряжения", "Press Find devices and put yours in pairing mode").into() } else { String::new() };
        gs.push(g.rows(near));
    }
    gs
}

pub(crate) fn apps_rows(q: &str) -> Vec<Group> {
    let list = PROGRAMS.with_borrow_mut(|p| p.get_or_insert_with(|| os().programs()).clone());
    let q = q.trim().to_lowercase();
    let shown: Vec<&ext::App> = list.iter().filter(|a| q.is_empty() || format!("{} {}", a.name, a.publisher).to_lowercase().contains(&q)).collect();
    let mut shown = shown;
    match APP_SORT.get() {
        1 => shown.sort_by_key(|a| std::cmp::Reverse(a.size_kb)),
        2 => shown.sort_by_key(|a| std::cmp::Reverse(a.date)),
        _ => {}
    }
    let rows = shown
        .iter()
        .take(400)
        .map(|a| {
            let sub = if a.publisher.is_empty() { a.version.clone() } else { format!("{} · {}", a.publisher, a.version) };
            // "612 MB · 21 Jul" at the right, as the design has it
            let val = [Some(size_text(a.size_kb)).filter(|s| !s.is_empty()), a.date.map(|(_, m, d)| format!("{d} {}", more::month_name(m as u8)))].into_iter().flatten().collect::<Vec<_>>().join(" \u{b7} ");
            let mut line = Line::new(Row::Item(a.name.clone(), val, Cmd::Uninstall(Box::new((*a).clone())))).subtitle(sub).tile(Tile::Solid(look::APP_GRID, 0x6b7187));
            line.icon_src = appicon::sources(&a.icon, &a.uninstall);
            line.icon = os().app_icon(&line.icon_src).unwrap_or(0);
            line
        })
        .collect();
    let count = if q.is_empty() { String::new() } else { tf!("{} из {}", "{} of {}", ja: "{} / {}", pt: "{} de {}", zh: "{} / {}", shown.len(), list.len()) };
    let total: u64 = list.iter().map(|a| a.size_kb).sum();
    let mut head = Group::new(tf!("Приложений: {}", "{} apps", list.len())).extra(Extra::Search(count)).rows(vec![Line::new(Row::Cycle(t!("Сортировать по", "Sort by", ja: "並べ替え", pt: "Ordenar por", zh: "排序方式").into(), String::new, Op::AppSort)).key("app-sort")]);
    if total > 0 {
        head = head.note(tf!("{} всего", "{} in total", size_text(total)));
    }
    let mut g = Group::new("").rows(rows);
    if shown.is_empty() && !list.is_empty() {
        g = g.empty(tf!("Нет приложений по запросу «{}». Попробуйте часть названия или издателя.", "No apps match “{}”. Try part of the name or the publisher.", ja: "「{}」に一致するアプリはありません。名前または発行元の一部をお試しください。", pt: "Nenhum app corresponde a “{}”. Tente parte do nome ou do editor.", zh: "没有与“{}”匹配的应用。请尝试名称或发布者的一部分。", q));
    }
    vec![head, g]
}

pub(crate) fn personal_rows() -> Vec<Group> {
    let o = os();
    vec![
        // the two switches the four pictures stand for: the search finds them by their names
        Group::new(t!("Тема", "Theme", ja: "テーマ", pt: "Tema", zh: "主题")).extra(Extra::Theme(Desk::now())).hid(vec![
            Line::new(toggle_row(t!("Тёмная тема для приложений", "Dark theme for apps", ja: "アプリのダーク テーマ", pt: "Tema escuro para apps", zh: "应用深色主题"), PERSONALIZE, "AppsUseLightTheme", 0, 1)).subtitle(t!("Это окно, файловый менеджер, диспетчер задач", "This window, the file manager, Task Manager")),
            Line::new(toggle_row(t!("Тёмная тема для системы", "Dark theme for the system", ja: "システムのダーク テーマ", pt: "Tema escuro para o sistema", zh: "系统深色主题"), PERSONALIZE, "SystemUsesLightTheme", 0, 1)).subtitle(t!("Панель, Пуск и уведомления", "The bar, Start and notifications")),
        ]),
        Group::new(t!("Оформление", "Appearance", ja: "外観", pt: "Aparência", zh: "外观")).rows(vec![
            Line::new(toggle_row(t!("Эффекты прозрачности", "Transparency effects", ja: "透明効果", pt: "Efeitos de transparência", zh: "透明效果"), PERSONALIZE, "EnableTransparency", 1, 1)),
            Line::new(toggle_row(t!("Акцентный цвет на заголовках окон", "Accent colour on title bars", ja: "タイトル バーにアクセント カラーを表示", pt: "Cor de destaque nas barras de título", zh: "标题栏上的强调色"), DWM, "ColorPrevalence", 1, 0)),
            {
                let mut l = Line::new(Row::Cycle(t!("Акцентный цвет", "Accent colour", ja: "アクセント カラー", pt: "Cor de destaque", zh: "强调色").into(), String::new, Op::Accent)).key("accent");
                l.h = Some(48.0);
                l
            },
        ]),
        Group::new(t!("Фон рабочего стола", "Desktop background", ja: "デスクトップの背景", pt: "Plano de fundo", zh: "桌面背景")).note(o.wallpaper_name()).extra(Extra::Walls(o.wallpapers())),
    ]
}

pub(crate) fn about_rows() -> Vec<Group> {
    let o = os();
    let reg = |n: &str| o.windows_value(n);
    let build: u32 = reg("CurrentBuild").parse().unwrap_or(0);
    let a = o.about_info();
    let info = |l: &str, v: String| Line::new(Row::Info(l.into(), v));
    let name = o.computer_name();
    let mut pc = Line::new(Row::Item(t!("Имя компьютера", "Computer name", ja: "コンピューター名", pt: "Nome do computador", zh: "计算机名").into(), t!("Переименовать", "Rename").into(), Cmd::Rename)).key("pcname");
    pc.sub = match &a.pc_pending {
        Some(n) => tf!("{} · после перезагрузки: {}", "{} \u{b7} after a restart: {}", name, n),
        None => name,
    };
    if a.pc_pending.is_some() {
        pc.tone = Tone::Warn;
    }
    let mut device = vec![pc];
    let mut push = |label: &str, v: String| {
        if !v.is_empty() {
            device.push(info(label, v));
        }
    };
    push(t!("Процессор", "Processor", ja: "プロセッサ", pt: "Processador", zh: "处理器"), a.cpu.clone());
    push(t!("Установленная память", "Installed memory", ja: "実装メモリ", pt: "Memória instalada", zh: "已安装的内存"), if a.ram.is_empty() { o.ram_text() } else { a.ram.clone() });
    for (i, g) in a.gpus.iter().enumerate() {
        let label = t!("Графика", "Graphics", ja: "グラフィックス", pt: "Gráficos", zh: "显卡");
        push(&if i == 0 { label.to_string() } else { format!("{label} {}", i + 1) }, g.clone());
    }
    push(t!("Тип системы", "System type", ja: "システムの種類", pt: "Tipo de sistema", zh: "系统类型"), a.sys_type.clone());
    // one row per fixed drive: how much of it is used (the Power page shows the same drives by their free space)
    let storage: Vec<Line> = o.power_drives().into_iter().map(|(l, free, total)| info(&tf!("Диск {}:", "Drive {}:", ja: "ドライブ {}:", pt: "Unidade {}:", zh: "驱动器 {}:", l), drive_used(free, total))).collect();
    let mut windows = vec![
        info(t!("Выпуск", "Edition", ja: "エディション", pt: "Edição", zh: "发行版"), os_name(&reg("ProductName"), build)),
        info(t!("Версия", "Version", ja: "バージョン", pt: "Versão", zh: "版本"), reg("DisplayVersion")),
        info(t!("Сборка", "Build", ja: "ビルド", pt: "Compilação", zh: "内部版本"), if a.build.is_empty() { reg("CurrentBuild") } else { a.build.clone() }),
    ];
    if !a.winrust.is_empty() {
        windows.push(info("WinRust", a.winrust.clone()));
    }
    // only where WinRust is installed: the installer keeps the choice, and is what changes it
    if o.flag(&more::Flag::AutoUpdate).is_some() {
        windows.push(Line::new(Row::Flag(t!("Обновлять автоматически", "Update automatically", ja: "自動的に更新する", pt: "Atualizar automaticamente", zh: "自动更新").into(), more::Flag::AutoUpdate)));
    }
    let mut gs = vec![Group::new(t!("Устройство", "Device", ja: "デバイス", pt: "Dispositivo", zh: "设备")).act(t!("Копировать", "Copy"), false, GAct::Copy).rows(device)];
    if !storage.is_empty() {
        gs.push(Group::new(t!("Хранилище", "Storage", ja: "ストレージ", pt: "Armazenamento", zh: "存储")).rows(storage));
    }
    gs.push(Group::new("Windows").rows(windows));
    gs
}

/// "300.0 GB из 500.0 GB занято" for one fixed drive.
pub(crate) fn drive_used(free: u64, total: u64) -> String {
    tf!("{} из {} занято", "{} of {} used", ja: "{} 中 {} を使用", pt: "{} de {} usado", zh: "已用 {} / 共 {}", power::size(total.saturating_sub(free)), power::size(total))
}
