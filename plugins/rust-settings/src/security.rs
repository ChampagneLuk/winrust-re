//! The Security page: what Windows Security Center and the registry say, Defender's scans, the threat history and putting a
//! quarantined file back. Read only, except for what Defender's own command line tool does with fixed arguments: a scan (and
//! its cancel), an update of the definitions, `-Restore` of one file of the history (through the system's UAC prompt, after a second click). Nothing here
//! turns protection off, adds an exclusion or writes a policy: Tamper Protection leaves that to Windows' own window, which a line opens.
//!
//! The window never reads any of it on its own thread: [`live`] keeps the last reading, worker threads renew it and wake the window.
//! The history holds the names of the user's files: it is shown, never logged and never sent anywhere.
use crate::{
    Cmd, Extra, GAct, Group, Hero, Line, Row, Tile, Tone, look,
    more::{When, when_sentence},
    os::os,
};

/// The definitions are old after this many days (Windows updates them several times a day).
pub const STALE_DAYS: u32 = 7;
/// The detections the history shows.
pub const SHOWN: usize = 5;
/// The end of a path that the history shows (the design's 52 characters with the dots), and beside a Restore button, where
/// the design's line would lose the file's name at the right edge.
const TAIL: usize = 51;
const TAIL_BTN: usize = 40;

/// What the Security Center says of a provider (it counts the products of other vendors too).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Health {
    Good,
    Poor,
    /// No answer: Windows Server has no Security Center.
    #[default]
    Unknown,
}

/// What Defender's command line tool is asked to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Run {
    Quick,
    Full,
    /// The folder the system's chooser returned.
    Folder(String),
    Update,
}

/// A detection of the history, with its latest action.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Threat {
    pub id: String,
    pub name: String,
    /// `2026-12-18`
    pub date: String,
    /// Defender's action id (2 quarantine, 3 remove, 6 allow) and its name as the log has it.
    pub act: u32,
    pub action: String,
    pub path: String,
}

pub const QUARANTINE: u32 = 2;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Log {
    #[default]
    Loading,
    /// Windows did not let the log be read (no rights, the log is off, no `wevtutil`).
    Error,
    /// The latest detections, and how many the log holds.
    List(Vec<Threat>, usize),
}

/// Everything the page shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sec {
    /// False until the first reading is in.
    pub loaded: bool,
    pub av: Health,
    pub fw: Health,
    /// The antivirus and the firewall of another vendor that the Security Center lists as on ("": Windows' own).
    pub av_other: String,
    pub fw_other: String,
    /// Defender's command line tool is there.
    pub defender: bool,
    /// None: no Defender, or another product does it.
    pub realtime: Option<bool>,
    pub sig: String,
    pub sig_when: Option<When>,
    pub smart: bool,
    pub hvci: bool,
    pub secure_boot: bool,
    /// "2.0", "1.2"; None: no TPM.
    pub tpm: Option<&'static str>,
    pub busy: Option<Run>,
    /// The running scan was asked to stop.
    pub stopping: bool,
    /// What the last scan of this window found, until the next one.
    pub found: Option<Found>,
    pub log: Log,
    /// The detection whose file is being put back (Windows is asking, or Defender works).
    pub restoring: Option<String>,
    pub restored: Vec<String>,
}

/// Threats a scan found: which scan, how many, the detections the history has for them, and whether all of them went to quarantine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub run: Run,
    pub n: usize,
    pub ids: Vec<String>,
    pub kept: bool,
}

impl Sec {
    /// None of what was found can run: it all is in quarantine, and nothing was put back since.
    fn kept(&self) -> bool {
        self.found.as_ref().is_some_and(|f| f.kept && !f.ids.iter().any(|i| self.restored.contains(i)))
    }

    /// "Show": the first of the new detections, in the history below.
    fn show(&self) -> Option<Cmd> {
        self.found.as_ref()?.ids.first().map(|i| Cmd::SecShow(i.clone()))
    }

    fn other(&self) -> bool {
        !self.av_other.is_empty()
    }

    /// Defender's scans and update cannot be started: another product protects the PC, or there is no Defender.
    #[must_use]
    pub fn no_scans(&self) -> bool {
        self.other() || !self.defender
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// the words

/// The summary: the tone, the glyph, the title, the line under it, and the button.
pub struct Verdict {
    pub tone: Tone,
    pub d: &'static str,
    pub title: String,
    pub sub: String,
    pub act: Option<(String, Cmd)>,
}

fn open_windows() -> (String, Cmd) {
    (t!("Открыть Безопасность Windows", "Open Windows Security", ja: "Windows セキュリティを開く", pt: "Abrir a Segurança do Windows", zh: "打开 Windows 安全中心").into(), Cmd::OpenSecurity)
}

fn lower_first(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or_else(String::new, |f| f.to_lowercase().chain(c).collect())
}

/// What the page says first. "Protected" only when every source answered and none complains: an unknown source is said as unknown.
#[must_use]
pub fn verdict(s: &Sec) -> Verdict {
    let stale = s.sig_when.filter(|w| w.days_ago > STALE_DAYS && !s.no_scans());
    if !s.loaded {
        return Verdict { tone: Tone::Dim, d: look::SHIELD_INFO, title: t!("Читаю состояние защиты…", "Reading the protection state…", ja: "保護の状態を読み込み中…", pt: "Lendo o estado da proteção…", zh: "正在读取保护状态…").into(), sub: String::new(), act: None };
    }
    if s.av == Health::Unknown || s.fw == Health::Unknown {
        let sub = if !s.defender && !s.other() {
            t!("Защитник Windows не установлен, и Windows не сообщает о другом антивирусе", "Microsoft Defender is not installed and Windows reports no other antivirus", ja: "Microsoft Defender がインストールされておらず、他のウイルス対策も報告されていません", pt: "O Microsoft Defender não está instalado e o Windows não informa outro antivírus", zh: "未安装 Microsoft Defender，Windows 也未报告其他防病毒软件")
        } else {
            t!("Центр безопасности Windows не отвечает на этом ПК", "Windows Security Center doesn\u{2019}t answer on this PC", ja: "この PC では Windows セキュリティ センターが応答しません", pt: "A Central de Segurança do Windows não responde neste PC", zh: "此电脑上的 Windows 安全中心没有响应")
        };
        return Verdict { tone: Tone::Dim, d: look::SHIELD_INFO, title: t!("Состояние неизвестно", "Status unknown", ja: "状態不明", pt: "Estado desconhecido", zh: "状态未知").into(), sub: sub.into(), act: None };
    }
    if s.realtime == Some(false) {
        let sub = if s.fw == Health::Poor {
            t!("Защита в реальном времени и брандмауэр выключены на этом ПК", "Real-time protection and the firewall are off on this PC", ja: "この PC ではリアルタイム保護とファイアウォールがオフです", pt: "A proteção em tempo real e o firewall estão desativados neste PC", zh: "此电脑的实时保护和防火墙已关闭")
        } else {
            t!("Защита в реальном времени выключена на этом ПК", "Real-time protection is off on this PC", ja: "この PC ではリアルタイム保護がオフです", pt: "A proteção em tempo real está desativada neste PC", zh: "此电脑的实时保护已关闭")
        };
        return Verdict { tone: Tone::Bad, d: look::SHIELD_OFF, title: t!("Защита выключена", "Protection is off", ja: "保護はオフです", pt: "A proteção está desativada", zh: "保护已关闭").into(), sub: sub.into(), act: Some(open_windows()) };
    }
    let mut why: Vec<String> = Vec::new();
    if s.av == Health::Poor {
        why.push(t!("Антивирус требует внимания", "The antivirus needs attention", ja: "ウイルス対策の確認が必要です", pt: "O antivírus requer atenção", zh: "防病毒软件需要注意").into());
    }
    if s.fw == Health::Poor {
        why.push(t!("Брандмауэр выключен", "The firewall is off", ja: "ファイアウォールがオフです", pt: "O firewall está desativado", zh: "防火墙已关闭").into());
    }
    if let Some(w) = stale {
        why.push(tf!("Вирусным базам {} дн.", "Virus definitions are {} days old", ja: "ウイルス定義は {} 日前のものです", pt: "As definições de vírus têm {} dias", zh: "病毒定义已有 {} 天未更新", w.days_ago));
    }
    if !why.is_empty() {
        let and = t!(" и ", " and ", ja: "、", pt: " e ", zh: "，");
        let sub = why.iter().enumerate().map(|(i, w)| if i == 0 { w.clone() } else { lower_first(w) }).collect::<Vec<_>>().join(and);
        let act = if stale.is_some() { (t!("Обновить базы", "Update definitions", ja: "定義を更新", pt: "Atualizar definições", zh: "更新定义").into(), Cmd::Sec(Run::Update)) } else { open_windows() };
        return Verdict { tone: Tone::Warn, d: look::SHIELD_INFO, title: t!("Нужно внимание", "Needs attention", ja: "確認が必要です", pt: "Requer atenção", zh: "需要注意").into(), sub, act: Some(act) };
    }
    if s.other() {
        return Verdict {
            tone: Tone::Good,
            d: look::SHIELD_OK,
            title: tf!("Защищает {}", "Protected by {}", ja: "{} が保護しています", pt: "Protegido por {}", zh: "由 {} 保护", s.av_other),
            sub: t!("Защитой занимается другая программа · Защитник Windows отдыхает", "Another app handles protection \u{b7} Microsoft Defender is resting", ja: "別のアプリが保護しています \u{b7} Microsoft Defender は待機中", pt: "Outro app cuida da proteção \u{b7} o Microsoft Defender está em repouso", zh: "由其他应用负责保护 \u{b7} Microsoft Defender 处于待命状态").into(),
            act: None,
        };
    }
    if let Some(f) = &s.found {
        let what = match (s.kept(), f.n) {
            (false, _) => t!("Что с ними сделано, видно в журнале", "The history says what was done with them", ja: "処理の内容は履歴で確認できます", pt: "O histórico mostra o que foi feito com elas", zh: "处理结果见历史记录"),
            (_, 1) => t!("Она в карантине и не запустится", "It is in quarantine and can\u{2019}t run", ja: "検疫済みで、実行されません", pt: "Está em quarentena e não pode ser executada", zh: "已隔离，无法运行"),
            (_, 2) => t!("Обе в карантине и не запустятся", "Both are in quarantine and can\u{2019}t run", ja: "2 件とも検疫済みで、実行されません", pt: "Ambas estão em quarentena e não podem ser executadas", zh: "两项均已隔离，无法运行"),
            _ => t!("Все в карантине и не запустятся", "All are in quarantine and can\u{2019}t run", ja: "すべて検疫済みで、実行されません", pt: "Todas estão em quarentena e não podem ser executadas", zh: "全部已隔离，无法运行"),
        };
        let sub = format!("{what} \u{b7} {}", t!("защита включена", "protection is on", ja: "保護はオンです", pt: "a proteção está ativada", zh: "保护已开启"));
        let act = s.show().map(|c| (t!("Показать в журнале", "Show in history", ja: "履歴で表示", pt: "Mostrar no histórico", zh: "在历史记录中显示").to_string(), c));
        return Verdict { tone: Tone::Bad, d: look::SHIELD_INFO, title: count_text(f.n), sub, act };
    }
    let on = t!("Антивирус и брандмауэр включены", "Antivirus and firewall are on", ja: "ウイルス対策とファイアウォールはオンです", pt: "O antivírus e o firewall estão ativados", zh: "防病毒和防火墙已开启");
    let sub = s.sig_when.map_or_else(|| on.to_string(), |w| format!("{on} \u{b7} {}", tf!("базы обновлены {}", "definitions updated {}", ja: "定義の更新: {}", pt: "definições atualizadas {}", zh: "定义更新于 {}", when_sentence(w))));
    Verdict { tone: Tone::Good, d: look::SHIELD_OK, title: t!("Защита в порядке", "Protected", ja: "保護されています", pt: "Protegido", zh: "已受保护").into(), sub, act: None }
}

fn unknown() -> &'static str {
    t!("Неизвестно", "Unknown", ja: "不明", pt: "Desconhecido", zh: "未知")
}

/// "On" / "Off" (the firewall, real-time protection, the device's protections).
fn on_off(on: bool) -> (String, Tone) {
    if on { (t!("Вкл.", "On", ja: "オン", pt: "Ativado", zh: "开").into(), Tone::Good) } else { (t!("Выкл.", "Off", ja: "オフ", pt: "Desativado", zh: "关").into(), Tone::Warn) }
}

fn health_tone(h: Health) -> Tone {
    match h {
        Health::Good => Tone::Good,
        Health::Poor => Tone::Warn,
        Health::Unknown => Tone::Dim,
    }
}

/// The detections the history holds after a command that it did not hold before it (a later action on an old one counts), and how
/// many they are; None when the history could not be read, so nothing is known of what was found.
fn found<'a>(before: &Log, after: &'a Log) -> Option<(Vec<&'a Threat>, usize)> {
    let (Log::List(old, old_total), Log::List(new, new_total)) = (before, after) else { return None };
    let fresh: Vec<&Threat> = new.iter().filter(|t| !old.iter().any(|o| o.id == t.id && o.act == t.act)).collect();
    let n = fresh.len().max(new_total.saturating_sub(*old_total));
    Some((fresh, n))
}

fn count_text(n: usize) -> String {
    tf!("Найдено угроз: {}", "Threats found: {}", ja: "脅威を検出: {} 件", pt: "Ameaças encontradas: {}", zh: "发现威胁: {}", n)
}

/// What the page keeps of a scan that is over: nothing when it found nothing, or the history could not be read.
#[must_use]
pub fn after_scan(run: Run, before: &Log, after: &Log) -> Option<Found> {
    let (fresh, n) = found(before, after)?;
    (n > 0).then(|| Found { run, n, ids: fresh.iter().map(|t| t.id.clone()).collect(), kept: fresh.len() == n && fresh.iter().all(|t| t.act == QUARANTINE) })
}

/// What a command says in the toast when it is over. Defender's exit code 0 means "nothing found" and also "found and dealt with":
/// only the history tells them apart, so it is compared (`before`, `after`), and without it only the end of the scan is said.
#[must_use]
pub fn result_text(what: &Run, ok: bool, before: &Log, after: &Log) -> String {
    let failed = || t!("Не получилось или найдены угрозы: откройте окно защиты", "Failed or threats found: open the protection window", ja: "失敗したか脅威が見つかりました: 保護の画面を開いてください", pt: "Falhou ou há ameaças: abra a janela de proteção", zh: "失败或发现威胁：请打开保护窗口").to_string();
    if *what == Run::Update {
        return if ok { t!("Вирусные базы обновлены", "Virus definitions updated", ja: "ウイルス定義を更新しました", pt: "Definições de vírus atualizadas", zh: "病毒定义已更新").into() } else { failed() };
    }
    match found(before, after) {
        Some((fresh, n)) if n > 0 => {
            if !ok {
                return tf!("Найдено угроз: {} · устранены не все, откройте Безопасность Windows", "Threats found: {} \u{b7} not all dealt with, open Windows Security", ja: "脅威を検出: {} 件 \u{b7} 未処理があります。Windows セキュリティを開いてください", pt: "Ameaças encontradas: {} \u{b7} nem todas tratadas, abra a Segurança do Windows", zh: "发现威胁: {} \u{b7} 尚未全部处理，请打开 Windows 安全中心", n);
            }
            // what was done, as the history words it (9: the event says no action yet)
            let mut done: Vec<String> = fresh.iter().filter(|t| t.act != 9 && t.act != 0).map(|t| lower_first(&action_text(t))).collect();
            done.sort();
            done.dedup();
            let count = count_text(n);
            let below = t!("подробности в журнале ниже", "see the history below", ja: "詳しくは下の履歴へ", pt: "veja o histórico abaixo", zh: "详见下方历史记录");
            let mut parts = vec![count];
            if !done.is_empty() {
                parts.push(done.join(", "));
            }
            parts.push(below.into());
            parts.join(" \u{b7} ")
        }
        _ if !ok => failed(),
        None => t!("Проверка завершена", "The scan has finished", ja: "スキャンが終了しました", pt: "A verificação terminou", zh: "扫描已结束").into(),
        Some(_) => match what {
            Run::Folder(p) => tf!("Готово: в «{}» угроз не найдено", "Done: no threats found in {}", ja: "完了: {} に脅威は見つかりませんでした", pt: "Concluído: nenhuma ameaça encontrada em {}", zh: "完成：在 {} 中未发现威胁", p.trim_end_matches('\\').rsplit('\\').next().unwrap_or(p)),
            _ => t!("Готово: угроз не найдено", "Done: no threats found", ja: "完了: 脅威は見つかりませんでした", pt: "Concluído: nenhuma ameaça encontrada", zh: "完成：未发现威胁").into(),
        },
    }
}

/// The toast of a scan that was stopped: what it had found by then, else only that it was stopped.
#[must_use]
pub fn stopped_text(what: &Run, before: &Log, after: &Log) -> String {
    match found(before, after) {
        Some((_, n)) if n > 0 => result_text(what, true, before, after),
        _ => t!("Проверка остановлена", "Scan stopped", ja: "スキャンを停止しました", pt: "Verificação interrompida", zh: "扫描已停止").into(),
    }
}

/// The tool's own cancel: a quick or a full scan (its help names no other).
pub const STOP_ARGS: [&str; 2] = ["-Scan", "-Cancel"];

#[must_use]
pub fn restore_text(ok: bool) -> String {
    if ok {
        t!("Файл восстановлен", "File restored", ja: "ファイルを復元しました", pt: "Arquivo restaurado", zh: "文件已还原").into()
    } else {
        t!("Не восстановлено: отменено или файла уже нет в карантине", "Not restored: cancelled, or the file is no longer in quarantine", ja: "復元できませんでした: キャンセルされたか、検疫にありません", pt: "Não restaurado: cancelado ou o arquivo não está mais na quarentena", zh: "未还原：已取消，或文件已不在隔离区").into()
    }
}

/// The end of a long path says the most.
#[must_use]
pub fn tail(p: &str) -> String {
    tail_of(p, TAIL)
}

fn tail_of(p: &str, keep: usize) -> String {
    let n = p.chars().count();
    if n > keep + 1 { format!("\u{2026}{}", p.chars().skip(n - keep).collect::<String>()) } else { p.to_string() }
}

/// The line under an armed Restore, and the words under its buttons: where the file goes back to.
#[must_use]
pub fn armed_text() -> &'static str {
    t!("Он может навредить этому ПК", "It can harm this PC", ja: "この PC に害を及ぼす可能性があります", pt: "Pode danificar este PC", zh: "它可能会损害此电脑")
}

#[must_use]
pub fn back_to(path: &str) -> String {
    tf!("Вернётся в {}", "Returns to {}", ja: "{} に戻ります", pt: "Volta para {}", zh: "将还原到 {}", path.rsplit_once('\\').map_or(path, |x| x.0))
}

/// Our restore worked: Defender's tool said so and the file is there. A file that is there proves nothing by itself.
#[must_use]
pub fn restore_ok(exit: Option<u32>, there: bool) -> bool {
    exit == Some(0) && there
}

/// What the history says a detection's action was.
fn action_text(t: &Threat) -> String {
    match t.act {
        QUARANTINE => t!("В карантине", "In quarantine", ja: "検疫済み", pt: "Em quarentena", zh: "已隔离").into(),
        3 => t!("Удалено", "Removed", ja: "削除済み", pt: "Removido", zh: "已删除").into(),
        6 => t!("Разрешено вами", "Allowed by you", ja: "許可済み", pt: "Permitido por você", zh: "已由你允许").into(),
        _ => t.action.clone(),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// the page

fn info(label: &str, val: impl Into<String>, sub: impl Into<String>, glyph: &'static str, tone: Tone) -> Line {
    Line::new(Row::Info(label.into(), val.into())).subtitle(sub).tile(Tile::Soft(glyph, tone))
}

fn badged(mut l: Line, text: impl Into<String>, tone: Tone) -> Line {
    l.badge = Some((text.into(), tone));
    l
}

fn action(s: &Sec, key: &str, label: &str, sub: &str, btn: &str, glyph: &'static str, what: Run) -> Line {
    let busy = s.busy.as_ref().is_some_and(|b| std::mem::discriminant(b) == std::mem::discriminant(&what));
    let stop = busy && matches!(what, Run::Quick | Run::Full);
    // the last scan of this kind found something: its button leads to it
    let hit = s.found.as_ref().filter(|f| !busy && std::mem::discriminant(&f.run) == std::mem::discriminant(&what)).map(|f| f.n).zip(s.show());
    if let Some((n, show)) = hit {
        let what = if s.kept() { t!("перемещены в карантин", "moved to quarantine", ja: "検疫に移動しました", pt: "movidas para a quarentena", zh: "已移至隔离区") } else { t!("подробности в журнале ниже", "see the history below", ja: "詳しくは下の履歴へ", pt: "veja o histórico abaixo", zh: "详见下方历史记录") };
        let mut l = Line::new(Row::Item(label.into(), t!("Показать", "Show", ja: "表示", pt: "Mostrar", zh: "显示").into(), show)).key(key).subtitle(format!("{} \u{b7} {what}", count_text(n))).tile(Tile::Soft(glyph, Tone::Bad));
        l.tone = Tone::Bad;
        return l;
    }
    let mut l = if stop {
        let text = if s.stopping { t!("Останавливаю…", "Stopping…", ja: "停止しています…", pt: "Parando…", zh: "正在停止…") } else { t!("Остановить", "Stop", ja: "停止", pt: "Parar", zh: "停止") };
        Line::new(Row::Item(label.into(), text.into(), Cmd::SecStop)).key(key)
    } else {
        Line::new(Row::Item(label.into(), btn.into(), Cmd::Sec(what))).key(key)
    };
    if busy {
        // (Defender's tool does not say how far it has got)
        let doing = if s.busy == Some(Run::Update) { t!("Загружаю с сайта Microsoft…", "Downloading from Microsoft…", ja: "Microsoft からダウンロード中…", pt: "Baixando da Microsoft…", zh: "正在从 Microsoft 下载…") } else { t!("Проверяю…", "Scanning…", ja: "スキャン中…", pt: "Verificando…", zh: "正在扫描…") };
        l = l.subtitle(doing).tile(Tile::Lit(glyph)).busy(true);
    } else {
        l = l.subtitle(sub).tile(Tile::Quiet(glyph));
    }
    l.dis = if stop { s.stopping } else { s.no_scans() || s.busy.is_some() };
    l
}

fn log_rows(s: &Sec) -> Vec<Line> {
    let defender_log = "Microsoft Defender \u{b7} Operational";
    match &s.log {
        Log::Loading => vec![Line::new(Row::Info(t!("Читаю журнал…", "Reading the log…", ja: "ログを読み込み中…", pt: "Lendo o registro…", zh: "正在读取日志…").into(), String::new())).key("lg:l").subtitle(defender_log).busy(true)],
        Log::Error => vec![info(
            t!("Журнал недоступен", "The log is not available", ja: "ログを利用できません", pt: "O registro não está disponível", zh: "日志不可用"),
            "",
            t!("Windows не дала прочитать журнал Защитника", "Windows didn\u{2019}t let us read the Defender log", ja: "Windows が Defender のログの読み取りを許可しませんでした", pt: "O Windows não permitiu ler o registro do Defender", zh: "Windows 不允许读取 Defender 日志"),
            look::WARN,
            Tone::Dim,
        )
        .key("lg:e")],
        Log::List(list, _) if list.is_empty() => vec![info(
            t!("Угроз не было", "No threats found", ja: "脅威はありません", pt: "Nenhuma ameaça", zh: "没有发现威胁"),
            "",
            t!("Защитник Windows ничего не находил на этом ПК", "Microsoft Defender hasn\u{2019}t found anything on this PC", ja: "Microsoft Defender はこの PC で何も検出していません", pt: "O Microsoft Defender não encontrou nada neste PC", zh: "Microsoft Defender 未在此电脑上发现任何威胁"),
            look::SHIELD_OK,
            Tone::Good,
        )
        .key("lg:0")],
        Log::List(list, _) => list
            .iter()
            .map(|t| {
                let key = format!("lg:{}", t.id);
                let restored = s.restored.contains(&t.id);
                let plain = format!("{} \u{b7} {}", t.date, tail(&t.path));
                if s.restoring.as_deref() == Some(t.id.as_str()) {
                    return Line::new(Row::Info(t.name.clone(), String::new()))
                        .key(key)
                        .subtitle(t!("Возвращаем… \u{b7} подтвердите в запросе Windows", "Restoring… \u{b7} confirm in the Windows prompt", ja: "復元中… \u{b7} Windows の確認画面で許可してください", pt: "Restaurando… \u{b7} confirme no aviso do Windows", zh: "正在还原… \u{b7} 请在 Windows 提示中确认"))
                        .tile(Tile::Quiet(look::SHIELD_INFO))
                        .busy(true);
                }
                // a file can be put back only out of quarantine, by Defender, and not while it is busy with something else
                if t.act == QUARANTINE && !restored && !t.path.is_empty() && s.defender {
                    let mut l = Line::new(Row::Item(t.name.clone(), t!("Вернуть…", "Restore…", ja: "復元…", pt: "Restaurar…", zh: "还原…").into(), Cmd::SecRestore(t.id.clone(), t.path.clone())))
                        .key(key)
                        .subtitle(format!("{} \u{b7} {} \u{b7} {}", t.date, action_text(t), tail_of(&t.path, TAIL_BTN)))
                        .tile(Tile::Quiet(look::SHIELD_INFO));
                    l.dis = s.restoring.is_some();
                    return l;
                }
                let what = if restored { t!("Возвращён", "Restored", ja: "復元済み", pt: "Restaurado", zh: "已还原").to_string() } else { action_text(t) };
                badged(Line::new(Row::Info(t.name.clone(), String::new())).key(key).subtitle(plain).tile(Tile::Quiet(look::SHIELD_INFO)), what, Tone::Dim)
            })
            .collect(),
    }
}

/// The groups of the page.
#[must_use]
pub fn rows() -> Vec<Group> {
    let s = os().sec();
    let v = verdict(&s);
    let hero = Group::new("").extra(Extra::Hero(Hero { d: v.d, tone: v.tone, title: v.title, sub: v.sub, act: None, cmd: v.act }));
    if !s.loaded {
        return vec![hero];
    }
    let other = s.other();
    let defender = "Microsoft Defender";
    let none = t!("Windows не сообщает о нём", "Windows doesn\u{2019}t report one", ja: "Windows から報告がありません", pt: "O Windows não informa nenhum", zh: "Windows 未报告");
    let av_badge = match s.av {
        Health::Good => t!("В порядке", "OK", ja: "正常", pt: "OK", zh: "正常"),
        Health::Poor => t!("Требует внимания", "Needs attention", ja: "要確認", pt: "Requer atenção", zh: "需要注意"),
        Health::Unknown => unknown(),
    };
    let fw_badge = match s.fw {
        Health::Good => on_off(true).0,
        Health::Poor => on_off(false).0,
        Health::Unknown => unknown().into(),
    };
    let (rt_badge, rt_tone) = s.realtime.map_or_else(|| (unknown().to_string(), Tone::Dim), on_off);
    let stale = s.sig_when.is_some_and(|w| w.days_ago > STALE_DAYS);
    let sig_sub = match s.sig_when {
        _ if !s.defender => t!("На этом ПК нет Защитника", "No Defender on this PC", ja: "この PC に Defender はありません", pt: "Não há Defender neste PC", zh: "此电脑没有 Defender").to_string(),
        Some(w) if w.days_ago > 1 && w.days_ago < 60 => tf!("Обновлены {} дн. назад", "Updated {} days ago", ja: "{} 日前に更新", pt: "Atualizadas há {} dias", zh: "{} 天前更新", w.days_ago),
        Some(w) => tf!("Обновлены {}", "Updated {}", ja: "更新: {}", pt: "Atualizadas {}", zh: "更新于 {}", when_sentence(w)),
        None => String::new(),
    };
    let mut sig = info(t!("Версия вирусных баз", "Virus definitions", ja: "ウイルス定義", pt: "Definições de vírus", zh: "病毒定义版本"), if s.sig.is_empty() { unknown().to_string() } else { s.sig.clone() }, sig_sub, look::REFRESH, if stale { Tone::Warn } else if s.sig.is_empty() { Tone::Dim } else { Tone::Good }).key("sp:sig");
    if stale {
        sig = sig.tone(Tone::Warn);
    }
    let protection = vec![
        badged(info(t!("Антивирус", "Antivirus", ja: "ウイルス対策", pt: "Antivírus", zh: "防病毒"), "", if other { s.av_other.as_str() } else if s.defender { defender } else { none }, look::SHIELD_PLAIN, health_tone(s.av)).key("sp:av"), av_badge, health_tone(s.av)),
        badged(
            info(t!("Брандмауэр", "Firewall", ja: "ファイアウォール", pt: "Firewall", zh: "防火墙"), "", if s.fw_other.is_empty() { t!("Брандмауэр Защитника Windows", "Windows Defender Firewall", ja: "Windows Defender ファイアウォール", pt: "Firewall do Windows Defender", zh: "Windows Defender 防火墙") } else { s.fw_other.as_str() }, look::FLAME, health_tone(s.fw))
                .key("sp:fw"),
            fw_badge,
            health_tone(s.fw),
        ),
        badged(
            info(
                t!("Защита в реальном времени", "Real-time protection", ja: "リアルタイム保護", pt: "Proteção em tempo real", zh: "实时保护"),
                "",
                if other { tf!("Этим занимается {}", "Handled by {}", ja: "{} が担当", pt: "A cargo de {}", zh: "由 {} 负责", s.av_other) } else { t!("Проверяет файлы, когда они открываются", "Checks files as they open", ja: "ファイルを開くときに確認します", pt: "Verifica os arquivos ao abrir", zh: "在打开文件时进行检查").to_string() },
                look::BOLT,
                rt_tone,
            )
            .key("sp:rt"),
            rt_badge,
            rt_tone,
        ),
        sig,
    ];
    let scan = t!("Проверить", "Scan", ja: "スキャン", pt: "Verificar", zh: "扫描");
    let actions = vec![
        action(&s, "sa:quick", t!("Быстрая проверка", "Quick scan", ja: "クイック スキャン", pt: "Verificação rápida", zh: "快速扫描"), t!("Места, где обычно прячется вредоносное ПО \u{b7} несколько минут", "Places malware usually hides \u{b7} a few minutes", ja: "マルウェアが潜みやすい場所 \u{b7} 数分", pt: "Onde o malware costuma se esconder \u{b7} alguns minutos", zh: "恶意软件常藏身之处 \u{b7} 几分钟"), scan, look::SEARCH, Run::Quick),
        action(&s, "sa:full", t!("Полная проверка", "Full scan", ja: "フル スキャン", pt: "Verificação completa", zh: "全面扫描"), t!("Каждый файл на каждом диске \u{b7} может идти часами", "Every file on every drive \u{b7} can take hours", ja: "すべてのドライブの全ファイル \u{b7} 数時間かかることがあります", pt: "Todos os arquivos de todas as unidades \u{b7} pode levar horas", zh: "每个驱动器上的每个文件 \u{b7} 可能需要数小时"), scan, look::DISK, Run::Full),
        action(&s, "sa:folder", t!("Проверить папку…", "Scan a folder…", ja: "フォルダーをスキャン…", pt: "Verificar uma pasta…", zh: "扫描文件夹…"), t!("Выберите папку, Защитник её проверит", "Pick a folder, Defender checks it", ja: "フォルダーを選ぶと Defender が確認します", pt: "Escolha uma pasta e o Defender a verifica", zh: "选择文件夹，Defender 将进行检查"), t!("Выбрать…", "Choose…", ja: "選択…", pt: "Escolher…", zh: "选择…"), look::FOLDER, Run::Folder(String::new())),
        action(&s, "sa:upd", t!("Обновить вирусные базы", "Update virus definitions", ja: "ウイルス定義を更新", pt: "Atualizar definições de vírus", zh: "更新病毒定义"), t!("Обычно это делает сам Центр обновления", "Usually Windows Update does this by itself", ja: "通常は Windows Update が自動で行います", pt: "Normalmente o Windows Update faz isso sozinho", zh: "通常由 Windows 更新自动完成"), t!("Обновить", "Update", ja: "更新", pt: "Atualizar", zh: "更新"), look::REFRESH, Run::Update),
        Line::new(Row::Item(t!("Включить или выключить защиту…", "Turn protection on or off…", ja: "保護のオン/オフを切り替える…", pt: "Ativar ou desativar a proteção…", zh: "开启或关闭保护…").into(), String::new(), Cmd::SecSettings))
            .key("sa:tgl")
            .subtitle(t!("Откроется Безопасность Windows \u{b7} менять это может только она", "Opens Windows Security \u{b7} only it can change this", ja: "Windows セキュリティが開きます \u{b7} 変更できるのはそこだけです", pt: "Abre a Segurança do Windows \u{b7} só ela pode mudar isso", zh: "将打开 Windows 安全中心 \u{b7} 只有它能更改此项"))
            .tile(Tile::Quiet(look::POWER_KNOB)),
    ];
    let actions_note = if !s.defender && !other {
        t!("Защитник Windows не установлен", "Microsoft Defender is not installed", ja: "Microsoft Defender がインストールされていません", pt: "O Microsoft Defender não está instalado", zh: "未安装 Microsoft Defender").to_string()
    } else if other {
        tf!("Пока ПК защищает {}, проверки идут в нём", "Scans run in {} while it protects this PC", ja: "この PC を保護している間、スキャンは {} で行います", pt: "As verificações rodam no {} enquanto ele protege este PC", zh: "由 {} 保护此电脑时，扫描在其中进行", s.av_other)
    } else {
        t!("По одному за раз \u{b7} Защитник Windows выполняет их в фоне", "One at a time \u{b7} Microsoft Defender runs them in the background", ja: "一度に 1 つ \u{b7} Microsoft Defender がバックグラウンドで実行します", pt: "Um de cada vez \u{b7} o Microsoft Defender os executa em segundo plano", zh: "一次一项 \u{b7} Microsoft Defender 在后台运行").to_string()
    };
    let onoff = |label: &str, on: bool, sub: &str, glyph: &'static str| {
        let (b, tone) = on_off(on);
        badged(info(label, "", sub, glyph, tone), b, tone)
    };
    let device = vec![
        onoff("SmartScreen", s.smart, t!("Предупреждает перед запуском неизвестных приложений и загрузок", "Warns before unknown apps and downloads run", ja: "不明なアプリやダウンロードの実行前に警告します", pt: "Avisa antes de apps e downloads desconhecidos rodarem", zh: "在运行未知应用和下载内容前发出警告"), look::SHIELD_DASH).key("sd:smart"),
        onoff(
            t!("Целостность памяти", "Memory integrity", ja: "メモリ整合性", pt: "Integridade da memória", zh: "内存完整性"),
            s.hvci,
            if s.hvci { t!("Не пускает вредоносные драйверы", "Blocks malicious drivers", ja: "悪意のあるドライバーをブロックします", pt: "Bloqueia drivers maliciosos", zh: "阻止恶意驱动程序") } else { t!("Выключена \u{b7} ей могут мешать старые драйверы", "Off \u{b7} some old drivers may block it", ja: "オフ \u{b7} 古いドライバーが妨げている可能性があります", pt: "Desativada \u{b7} drivers antigos podem impedi-la", zh: "已关闭 \u{b7} 可能被旧驱动程序阻止") },
            look::CHIP,
        )
        .key("sd:hvci"),
        onoff(t!("Безопасная загрузка", "Secure Boot", ja: "セキュア ブート", pt: "Inicialização segura", zh: "安全启动"), s.secure_boot, t!("ПК запускают только подписанные загрузчики", "Only signed loaders start the PC", ja: "署名されたローダーだけが PC を起動します", pt: "Só carregadores assinados iniciam o PC", zh: "只有已签名的加载程序才能启动电脑"), look::LOCK).key("sd:boot"),
        info("TPM", s.tpm.map_or_else(|| t!("нет", "none", ja: "なし", pt: "ausente", zh: "无").to_string(), str::to_string), t!("Чип безопасности для ключей и BitLocker", "Security chip for keys and BitLocker", ja: "キーと BitLocker 用のセキュリティ チップ", pt: "Chip de segurança para chaves e BitLocker", zh: "用于密钥和 BitLocker 的安全芯片"), look::CHIP, if s.tpm.is_some() { Tone::Good } else { Tone::Dim }).key("sd:tpm"),
    ];
    let private = t!("Только на этом ПК, никуда не отправляется", "Only on this PC, never sent anywhere", ja: "この PC 内のみ。どこにも送信されません", pt: "Só neste PC, nunca enviado a lugar nenhum", zh: "仅保存在此电脑上，绝不外发");
    let log_note = match &s.log {
        Log::List(l, total) if !l.is_empty() => format!("{} \u{b7} {}", tf!("Последние {} из {}", "Last {} of {}", ja: "最新 {} 件 / 全 {} 件", pt: "Últimas {} de {}", zh: "最近 {} 条，共 {} 条", l.len(), (*total).max(l.len())), lower_first(private)),
        _ => private.to_string(),
    };
    vec![
        hero,
        Group::new(t!("Защита", "Protection", ja: "保護", pt: "Proteção", zh: "保护"))
            .note(if other { t!("Защитой занимается другая программа \u{b7} WinRust только показывает, что сообщает Windows", "Another app handles protection \u{b7} WinRust only shows what Windows reports", ja: "別のアプリが保護しています \u{b7} WinRust は Windows の報告を表示するだけです", pt: "Outro app cuida da proteção \u{b7} o WinRust só mostra o que o Windows informa", zh: "由其他应用负责保护 \u{b7} WinRust 仅显示 Windows 报告的内容") } else { t!("Что сообщает Центр безопасности Windows", "What Windows Security Center reports", ja: "Windows セキュリティ センターの報告", pt: "O que a Central de Segurança do Windows informa", zh: "Windows 安全中心报告的内容") })
            .rows(protection),
        Group::new(t!("Действия", "Actions", ja: "操作", pt: "Ações", zh: "操作")).note(actions_note).rows(actions),
        Group::new(t!("Защита устройства", "Device protection", ja: "デバイスの保護", pt: "Proteção do dispositivo", zh: "设备保护")).note(t!("Управляется в Windows и в прошивке", "Managed in Windows and in firmware", ja: "Windows とファームウェアで管理されます", pt: "Gerenciado no Windows e no firmware", zh: "由 Windows 和固件管理")).rows(device),
        Group::new(t!("Журнал угроз", "Threat history", ja: "脅威の履歴", pt: "Histórico de ameaças", zh: "威胁历史记录")).note(log_note).act(t!("Обновить", "Reload", ja: "再読み込み", pt: "Recarregar", zh: "重新加载"), s.log == Log::Loading, GAct::Cmd(Cmd::SecReload)).rows(log_rows(&s)),
    ]
}

/// The Privacy page's line: the verdict, and a click opens this page.
#[must_use]
pub fn summary_row() -> Line {
    let v = verdict(&os().sec());
    Line::new(Row::Item(v.title, t!("Открыть «Безопасность»", "Open Security", ja: "セキュリティを開く", pt: "Abrir Segurança", zh: "打开安全").into(), Cmd::SecPage)).key("sec:sum").subtitle(v.sub).tile(Tile::Soft(v.d, v.tone))
}

// ---------------------------------------------------------------------------------------------------------------------
// what is read and started (never from the window's thread, never by `--render`, `--bench`, `--selftest` or a test)

/// The arguments of Defender's tool for `what`: a scan or an update of the definitions, nothing else.
#[must_use]
pub fn run_args(what: &Run) -> Vec<String> {
    let v: &[&str] = match what {
        Run::Quick => &["-Scan", "-ScanType", "1"],
        Run::Full => &["-Scan", "-ScanType", "2"],
        Run::Folder(_) => &["-Scan", "-ScanType", "3", "-File"],
        Run::Update => &["-SignatureUpdate"],
    };
    let mut v: Vec<String> = v.iter().map(|s| (*s).to_string()).collect();
    if let Run::Folder(p) = what {
        v.push(p.clone());
    }
    v
}

/// The parameters that put `path` back out of quarantine; None for a path that cannot be quoted (a Windows path holds no quote).
#[must_use]
pub fn restore_params(path: &str) -> Option<String> {
    (!path.is_empty() && !path.contains(['"', '\r', '\n', '\0'])).then(|| format!("-Restore -FilePath \"{path}\""))
}

/// The product of another vendor that is on, out of what the Security Center lists: (name, on).
#[must_use]
pub fn other_product(list: &[(String, bool)]) -> String {
    let ours = |n: &str| {
        let n = n.to_lowercase();
        n.contains("defender") || n.starts_with("windows ") || n.starts_with("microsoft ")
    };
    list.iter().find(|(n, on)| *on && !ours(n)).map_or_else(String::new, |p| p.0.clone())
}

/// The latest detections out of `wevtutil ... /f:xml` (newest event first; one detection logs several events, the first of
/// them seen is its latest), and how many detections there are.
#[must_use]
pub fn parse(xml: &str) -> (Vec<Threat>, usize) {
    let (mut seen, mut out) = (Vec::new(), Vec::new());
    for event in xml.split("<Event ").skip(1) {
        let data = |name: &str| {
            let start = format!("<Data Name='{name}'>");
            let v = event.split_once(&start).and_then(|x| x.1.split_once("</Data>")).map_or("", |x| x.0);
            v.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
        };
        let id = data("Detection ID");
        if id.is_empty() || seen.contains(&id) {
            continue;
        }
        seen.push(id.clone());
        if out.len() == SHOWN {
            continue;
        }
        let path = data("Path");
        // one detection may list several things ("file:_a; process:_..."): the first is the file
        let first = path.split("; ").next().unwrap_or("");
        out.push(Threat { id, name: data("Threat Name"), date: data("Detection Time").chars().take(10).collect(), act: data("Action ID").trim().parse().unwrap_or(0), action: data("Action Name"), path: first.split_once(":_").map_or(first, |x| x.1).to_string() });
    }
    (out, seen.len())
}

pub mod live {
    //! The real system. The last reading is kept here; a worker thread renews it and says when.
    use super::{Health, Log, Run, STOP_ARGS, Sec, after_scan, other_product, parse, restore_ok, restore_params, restore_text, result_text, run_args, stopped_text};
    use crate::{
        os::{Note, Ping},
        sys, sysx,
    };
    use std::{
        os::windows::process::CommandExt,
        path::PathBuf,
        process::{Command, Stdio},
        sync::{
            Mutex,
            atomic::{AtomicBool, Ordering::SeqCst},
        },
    };
    use windows_sys::Win32::System::Registry::HKEY_LOCAL_MACHINE;

    static STATE: Mutex<Option<Sec>> = Mutex::new(None);
    static READING: AtomicBool = AtomicBool::new(false);
    static READING_LOG: AtomicBool = AtomicBool::new(false);
    const NO_WINDOW: u32 = 0x0800_0000;
    const DEFENDER: &str = r"SOFTWARE\Microsoft\Windows Defender";

    fn with<R>(f: impl FnOnce(&mut Sec) -> R) -> R {
        f(STATE.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get_or_insert_with(Sec::default))
    }

    /// The last reading.
    pub fn get() -> Sec {
        with(|s| s.clone())
    }

    fn mpcmdrun() -> PathBuf {
        crate::folders::program_files().join(r"Windows Defender\MpCmdRun.exe")
    }

    #[link(name = "wscapi")]
    unsafe extern "system" {
        fn WscGetSecurityProviderHealth(providers: u32, health: *mut i32) -> i32;
    }

    /// wscapi.dll exists (Windows Server has none). It is delay-loaded (build.rs), so calling into a missing one would end the process.
    fn security_center() -> bool {
        use windows_sys::Win32::System::LibraryLoader::{LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
        static OK: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        // SAFETY: a constant name, looked for in System32 only.
        *OK.get_or_init(|| !unsafe { LoadLibraryExW(windows_sys::w!("wscapi.dll"), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32) }.is_null())
    }

    /// 1 = firewall, 4 = antivirus.
    fn health(provider: u32) -> Health {
        let mut h = -1;
        // SAFETY: `h` outlives the call; the DLL is there (asked first).
        let result = if security_center() { unsafe { WscGetSecurityProviderHealth(provider, &mut h) } } else { -1 };
        match (result, h) {
            (0, 0) => Health::Good,
            (0, _) => Health::Poor,
            _ => Health::Unknown,
        }
    }

    /// The products the Security Center lists for a provider: (name, on).
    fn products(provider: windows::Win32::System::SecurityCenter::WSC_SECURITY_PROVIDER) -> Vec<(String, bool)> {
        use windows::Win32::System::{
            Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
            SecurityCenter::{IWSCProductList, WSC_SECURITY_PRODUCT_STATE_ON, WSCProductList},
        };
        if !security_center() {
            return Vec::new();
        }
        // SAFETY: COM is initialized on this thread (`read`); every call checks its result.
        unsafe {
            let Ok(list) = CoCreateInstance::<_, IWSCProductList>(&WSCProductList, None, CLSCTX_INPROC_SERVER) else { return Vec::new() };
            if list.Initialize(provider).is_err() {
                return Vec::new();
            }
            (0..list.Count().unwrap_or(0).max(0) as u32).filter_map(|i| list.get_Item(i).ok()).filter_map(|p| Some((p.ProductName().ok()?.to_string(), p.ProductState().ok()? == WSC_SECURITY_PRODUCT_STATE_ON))).collect()
        }
    }

    #[repr(C)]
    #[derive(Default)]
    struct TpmInfo {
        struct_version: u32,
        tpm_version: u32,
        interface: u32,
        revision: u32,
    }

    #[link(name = "tbs")]
    unsafe extern "system" {
        fn Tbsi_GetDeviceInfo(size: u32, info: *mut TpmInfo) -> u32;
    }

    fn tpm() -> Option<&'static str> {
        let mut i = TpmInfo::default();
        // SAFETY: the structure is ours and its size is given.
        (unsafe { Tbsi_GetDeviceInfo(size_of::<TpmInfo>() as u32, &mut i) } == 0).then_some(if i.tpm_version == 2 { "2.0" } else { "1.2" })
    }

    fn read_state() -> Sec {
        use windows::Win32::System::{
            Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize},
            SecurityCenter::{WSC_SECURITY_PROVIDER_ANTIVIRUS, WSC_SECURITY_PROVIDER_FIREWALL},
        };
        let dword = |key: &str, name: &str| sys::dword(HKEY_LOCAL_MACHINE, key, name);
        // SAFETY: a worker thread of our own; balanced below when it succeeded.
        let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
        let (av_other, fw_other) = (other_product(&products(WSC_SECURITY_PROVIDER_ANTIVIRUS)), other_product(&products(WSC_SECURITY_PROVIDER_FIREWALL)));
        if com {
            // SAFETY: pairs with the successful CoInitializeEx above; the COM objects are gone.
            unsafe { CoUninitialize() };
        }
        let defender = mpcmdrun().is_file();
        let (sig, sig_when) = sysx::signatures();
        Sec {
            loaded: true,
            av: health(4),
            fw: health(1),
            defender,
            realtime: (defender && av_other.is_empty()).then(|| dword(&format!(r"{DEFENDER}\Real-Time Protection"), "DisableRealtimeMonitoring") != Some(1)),
            av_other,
            fw_other,
            sig,
            sig_when,
            // absent means on; "Off" or the policy turn it off
            smart: sys::string(HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer", "SmartScreenEnabled").is_none_or(|v| v != "Off") && dword(r"SOFTWARE\Policies\Microsoft\Windows\System", "EnableSmartScreen") != Some(0),
            hvci: dword(r"SYSTEM\CurrentControlSet\Control\DeviceGuard\Scenarios\HypervisorEnforcedCodeIntegrity", "Enabled") == Some(1),
            secure_boot: dword(r"SYSTEM\CurrentControlSet\Control\SecureBoot\State", "UEFISecureBootEnabled") == Some(1),
            tpm: tpm(),
            ..Sec::default()
        }
    }

    fn store_state() {
        let st = read_state();
        with(|s| *s = Sec { busy: s.busy.take(), stopping: s.stopping, found: s.found.take(), log: std::mem::take(&mut s.log), restoring: s.restoring.take(), restored: std::mem::take(&mut s.restored), ..st });
    }

    /// The history as the Defender log holds it now.
    fn read_threats() -> Log {
        let exe = winrust_common::system::tool_path("wevtutil");
        let args = ["qe", "Microsoft-Windows-Windows Defender/Operational", "/q:*[System[(EventID=1116 or EventID=1117)]]", "/c:100", "/rd:true", "/f:xml", "/uni:true"];
        match Command::new(exe).args(args).stdin(Stdio::null()).stderr(Stdio::null()).creation_flags(NO_WINDOW).output() {
            Ok(o) if o.status.success() => {
                let wide: Vec<u16> = o.stdout.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
                let (list, total) = parse(&String::from_utf16_lossy(&wide));
                Log::List(list, total)
            }
            _ => Log::Error,
        }
    }

    fn store_log() -> Log {
        let log = read_threats();
        with(|s| s.log = log.clone());
        log
    }

    /// Reads the state again, off the caller's thread; `done` says it is in.
    pub fn read(done: Ping) {
        if READING.swap(true, SeqCst) {
            return;
        }
        std::thread::spawn(move || {
            store_state();
            READING.store(false, SeqCst);
            done();
        });
    }

    /// Reads the threat history again, off the caller's thread; `done` says it is in.
    pub fn read_log(done: Ping) {
        if READING_LOG.swap(true, SeqCst) {
            return;
        }
        with(|s| s.log = Log::Loading);
        std::thread::spawn(move || {
            store_log();
            READING_LOG.store(false, SeqCst);
            done();
        });
    }

    /// Runs Defender's tool in the background, one command at a time; `done` gets what to say when it is over.
    pub fn run(what: Run, done: Note) {
        if with(|s| s.busy.is_some() || s.no_scans() || s.busy.replace(what.clone()).is_some()) {
            return;
        }
        if what != Run::Update {
            with(|s| s.found = None);
        }
        std::thread::spawn(move || {
            // the history before the scan: what is new in it afterwards was found by it
            let before = if what == Run::Update { Log::Error } else { read_threats() };
            let ok = tool(&run_args(&what));
            let stopped = with(|s| {
                s.busy = None;
                std::mem::take(&mut s.stopping)
            });
            store_state();
            let after = store_log();
            if what != Run::Update {
                with(|s| s.found = after_scan(what.clone(), &before, &after));
            }
            done(if stopped { stopped_text(&what, &before, &after) } else { result_text(&what, ok, &before, &after) });
        });
    }

    /// Runs Defender's tool with `args` and waits; true when it says it did what was asked.
    fn tool<S: AsRef<std::ffi::OsStr>>(args: &[S]) -> bool {
        Command::new(mpcmdrun()).args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(NO_WINDOW).status().is_ok_and(|s| s.success())
    }

    /// Asks Defender to cancel the scan that runs: the thread of `run` then says it was stopped.
    pub fn stop(done: Note) {
        if !with(|s| matches!(s.busy, Some(Run::Quick | Run::Full)) && !std::mem::replace(&mut s.stopping, true)) {
            return;
        }
        std::thread::spawn(move || {
            if !tool(&STOP_ARGS) {
                with(|s| s.stopping = false);
                done(t!("Не удалось остановить проверку: это можно сделать в Безопасности Windows", "Could not stop the scan: Windows Security can", ja: "スキャンを停止できませんでした。Windows セキュリティから停止できます", pt: "Não foi possível parar a verificação: use a Segurança do Windows", zh: "无法停止扫描：请在 Windows 安全中心停止").into());
            }
        });
    }

    /// Puts the quarantined file of detection `id` back. Defender allows that to an administrator only, so Windows asks (UAC);
    /// this process is not elevated and does not try to be.
    pub fn restore(id: String, path: String, done: Note) {
        let Some(params) = restore_params(&path) else { return done(restore_text(false)) };
        if with(|s| s.restoring.is_some() || s.restoring.replace(id.clone()).is_some()) {
            return;
        }
        std::thread::spawn(move || {
            use windows_sys::Win32::{
                Foundation::CloseHandle,
                System::Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject},
                UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW},
            };
            let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
            let (verb, exe, args) = (wide("runas"), wide(&mpcmdrun().to_string_lossy()), wide(&params));
            let mut exit = None; // none: Windows' prompt was declined, or nothing started
            // SAFETY: a zeroed SHELLEXECUTEINFOW is valid; the strings outlive the call; the process handle is closed here.
            unsafe {
                let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
                info.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
                info.fMask = SEE_MASK_NOCLOSEPROCESS;
                info.nShow = 0; // SW_HIDE: no console window
                (info.lpVerb, info.lpFile, info.lpParameters) = (verb.as_ptr(), exe.as_ptr(), args.as_ptr());
                if ShellExecuteExW(&mut info) != 0 && !info.hProcess.is_null() {
                    WaitForSingleObject(info.hProcess, INFINITE);
                    let mut code = 0;
                    exit = (GetExitCodeProcess(info.hProcess, &mut code) != 0).then_some(code);
                    CloseHandle(info.hProcess);
                }
            }
            let ok = restore_ok(exit, std::path::Path::new(&path).is_file());
            with(|s| {
                s.restoring = None;
                if ok && !s.restored.contains(&id) {
                    s.restored.push(id);
                }
            });
            done(restore_text(ok));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok() -> Sec {
        Sec { loaded: true, av: Health::Good, fw: Health::Good, defender: true, realtime: Some(true), sig: "1.2".into(), sig_when: Some(When { days_ago: 0, hour: 15, min: 12, day: 22, month: 12 }), smart: true, hvci: true, secure_boot: true, tpm: Some("2.0"), ..Sec::default() }
    }

    #[test]
    fn one_row_per_detection_with_its_latest_action() {
        let event = |id: &str, action: &str, act: u32| format!("<Event xmlns='x'><EventData><Data Name='Detection ID'>{id}</Data><Data Name='Detection Time'>2026-12-10T13:31:22Z</Data><Data Name='Threat Name'>Trojan:A&amp;B</Data><Data Name='Path'>file:_C:\\x.dll; process:_pid:4</Data><Data Name='Action Name'>{action}</Data><Data Name='Action ID'>{act}</Data></EventData></Event>");
        let (got, total) = parse(&(event("1", "Quarantine", 2) + &event("1", "Not Applicable", 9) + &event("2", "Remove", 3)));
        assert_eq!((got.len(), total), (2, 2));
        assert_eq!(got[0], Threat { id: "1".into(), name: "Trojan:A&B".into(), date: "2026-12-10".into(), act: 2, action: "Quarantine".into(), path: r"C:\x.dll".into() });
        assert_eq!(parse(""), (Vec::new(), 0));
        // more detections than the page shows: the latest are kept, all are counted
        let many: String = (0..9).map(|i| event(&i.to_string(), "Remove", 3)).collect();
        let (got, total) = parse(&many);
        assert_eq!((got.len(), total, got[0].id.as_str()), (SHOWN, 9, "0"));
    }

    #[test]
    fn the_tool_is_only_asked_to_scan_update_or_restore() {
        for r in [Run::Quick, Run::Full, Run::Folder(r"C:\My Folder".into()), Run::Update] {
            let a = run_args(&r);
            assert!(a[0] == "-Scan" || a[0] == "-SignatureUpdate", "{a:?}");
            assert!(!a.iter().any(|x| { let x = x.to_lowercase(); x.contains("exclusion") || x.contains("disable") || x.contains("remove") || x.contains("preference") }), "{a:?}");
        }
        assert_eq!(run_args(&Run::Folder(r"C:\My Folder".into())), ["-Scan", "-ScanType", "3", "-File", r"C:\My Folder"], "the folder is one argument, whatever it holds");
        assert_eq!(restore_params(r"C:\a b\x.exe").as_deref(), Some(r#"-Restore -FilePath "C:\a b\x.exe""#));
        assert_eq!(restore_params("C:\\a\" -DisableRealtimeMonitoring \"x"), None, "a quote cannot close the path and add a switch");
        assert_eq!(restore_params(""), None);
    }

    #[test]
    fn the_verdict_never_says_protected_on_a_doubt() {
        assert_eq!(verdict(&ok()).tone, Tone::Good);
        assert!(verdict(&ok()).act.is_none());
        assert_eq!(verdict(&Sec::default()).tone, Tone::Dim, "nothing read yet");
        // Windows Server: no Security Center
        assert_eq!(verdict(&Sec { av: Health::Unknown, fw: Health::Unknown, ..ok() }).tone, Tone::Dim);
        assert_eq!(verdict(&Sec { fw: Health::Unknown, ..ok() }).tone, Tone::Dim);
        // off: only Windows' window can turn it on again
        let off = verdict(&Sec { realtime: Some(false), av: Health::Poor, ..ok() });
        assert!(off.tone == Tone::Bad && matches!(off.act, Some((_, Cmd::OpenSecurity))));
        // old definitions: the button updates them
        let old = Sec { sig_when: Some(When { days_ago: 9, hour: 1, min: 2, day: 13, month: 12 }), fw: Health::Poor, ..ok() };
        let v = verdict(&old);
        assert!(v.tone == Tone::Warn && matches!(v.act, Some((_, Cmd::Sec(Run::Update)))), "{}", v.sub);
        assert!(v.sub.contains('9'), "{}", v.sub);
        assert!(matches!(verdict(&Sec { fw: Health::Poor, ..ok() }).act, Some((_, Cmd::OpenSecurity))));
        // another vendor's antivirus: named, and Defender's old definitions are not its business
        let other = Sec { av_other: "Kaspersky Standard".into(), realtime: None, ..old };
        let v = verdict(&Sec { fw: Health::Good, ..other });
        assert!(v.tone == Tone::Good && v.title.contains("Kaspersky"), "{}", v.title);
    }

    #[test]
    fn windows_own_products_are_not_another_vendor() {
        let l = |v: &[(&str, bool)]| v.iter().map(|(n, on)| ((*n).to_string(), *on)).collect::<Vec<_>>();
        assert_eq!(other_product(&l(&[("Microsoft Defender Antivirus", true)])), "");
        assert_eq!(other_product(&l(&[("Windows Defender", false), ("Kaspersky Standard", true)])), "Kaspersky Standard");
        assert_eq!(other_product(&l(&[("Windows Firewall", true), ("Old AV", false)])), "", "a product that is off does not protect");
        assert_eq!(other_product(&[]), "");
    }

    #[test]
    fn no_threats_found_is_said_only_when_the_history_shows_it() {
        let threat = |id: &str, act: u32| Threat { id: id.into(), name: format!("Trojan:{id}"), act, ..Threat::default() };
        let log = |v: &[Threat]| Log::List(v.to_vec(), v.len());
        let (old, new) = (threat("old", 3), threat("new", QUARANTINE));
        let said = |ok, before: &Log, after: &Log| result_text(&Run::Quick, ok, before, after);
        let clean = |t: &str| t.contains("угроз не найдено");
        // the history is the same as before the scan: nothing was found
        assert!(clean(&said(true, &log(&[]), &log(&[]))));
        assert!(clean(&said(true, &log(std::slice::from_ref(&old)), &log(std::slice::from_ref(&old)))));
        // exit code 0 also means "found and dealt with": the history says so
        let t = said(true, &log(std::slice::from_ref(&old)), &log(&[new.clone(), old.clone()]));
        assert!(!clean(&t) && t.contains("1") && t.contains("в карантине") && t.contains("журнал"), "{t}");
        // the same detection with a later action counts too
        assert!(!clean(&said(true, &log(&[threat("new", 9)]), &log(std::slice::from_ref(&new)))));
        // not dealt with: Windows' own window is asked for
        let t = said(false, &log(&[]), &log(std::slice::from_ref(&new)));
        assert!(t.contains("1") && t.contains("Безопасность Windows"), "{t}");
        // the history cannot be read: only that the scan is over
        for (b, a) in [(Log::Error, log(&[])), (log(&[]), Log::Error), (Log::Loading, Log::Loading)] {
            assert_eq!(said(true, &b, &a), "Проверка завершена");
            assert!(!clean(&result_text(&Run::Folder(r"C:\a\b".into()), true, &b, &a)));
        }
        assert!(!clean(&result_text(&Run::Folder(r"C:\a\b".into()), true, &log(&[]), &log(std::slice::from_ref(&new)))));
        // more new detections than the page shows are all counted
        let t = said(true, &Log::List(vec![old.clone()], 1), &Log::List(vec![new.clone()], 8));
        assert!(t.contains('7'), "{t}");
    }

    #[test]
    fn what_a_scan_found_stays_on_the_page_and_says_quarantine_only_when_all_of_it_is_there() {
        let threat = |id: &str, act: u32| Threat { id: id.into(), act, ..Threat::default() };
        let log = |v: &[Threat]| Log::List(v.to_vec(), v.len());
        let after = |v: &[Threat]| after_scan(Run::Quick, &log(&[]), &log(v));
        assert_eq!(after(&[]), None);
        assert_eq!(after_scan(Run::Quick, &Log::Error, &log(&[threat("a", 2)])), None, "nothing is known");
        let say = |v: &[Threat], restored: &[&str]| {
            let v = verdict(&Sec { found: after(v), restored: restored.iter().map(ToString::to_string).collect(), ..ok() });
            (v.tone, v.title, v.sub, v.act.is_some())
        };
        let two = [threat("a", QUARANTINE), threat("b", QUARANTINE)];
        assert_eq!(say(&two, &[]), (Tone::Bad, "Найдено угроз: 2".into(), "Обе в карантине и не запустятся \u{b7} защита включена".into(), true));
        assert!(!say(&two, &["b"]).2.contains("карантин"), "one was put back");
        assert!(!say(&[threat("a", QUARANTINE), threat("b", 6)], &[]).2.contains("карантин"), "one was allowed");
        assert!(!verdict(&Sec { found: after(&two), realtime: Some(false), ..ok() }).title.contains("угроз"), "protection that is off comes first");
    }

    #[test]
    fn a_stopped_scan_never_reads_as_clean() {
        let new = Threat { id: "n".into(), act: QUARANTINE, ..Threat::default() };
        let none = Log::List(Vec::new(), 0);
        for after in [&none, &Log::Error] {
            assert_eq!(stopped_text(&Run::Full, &none, after), "Проверка остановлена");
        }
        // what it found before the stop is still said
        let t = stopped_text(&Run::Full, &none, &Log::List(vec![new], 1));
        assert!(t.contains("1") && t.contains("в карантине"), "{t}");
        assert_eq!(STOP_ARGS, ["-Scan", "-Cancel"]);
    }

    #[test]
    fn going_back_is_warned_of_and_only_our_own_restore_marks_it() {
        assert_eq!((armed_text(), back_to(r"C:\Users\Lime\Downloads\x.exe").as_str()), ("Он может навредить этому ПК", r"Вернётся в C:\Users\Lime\Downloads"), "before the second click");
        assert!(restore_ok(Some(0), true));
        // Windows' prompt declined or Defender failed, with a new clean file at the same path meanwhile
        assert!(!restore_ok(None, true) && !restore_ok(Some(2), true));
        assert!(!restore_ok(Some(0), false));
        // nothing else marks a detection as restored (reading the history used to, for any file at the path)
        assert_eq!(include_str!("security.rs").matches(concat!("restored", ".push(")).count(), 1);
    }

    #[test]
    fn a_long_path_keeps_its_end() {
        assert_eq!(tail(r"C:\x.exe"), r"C:\x.exe");
        let p = format!(r"C:\{}\setup_helper.exe", "a".repeat(80));
        let t = tail(&p);
        assert!(t.starts_with('\u{2026}') && t.ends_with("setup_helper.exe") && t.chars().count() == 52, "{t}");
    }
}
