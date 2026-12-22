//! The screenshot settings (`%ProgramData%\WinRust\shot.txt`, `key = value` lines, `#` comments), the file name template, the
//! capture hotkey and the upload's command line. No window and no network here, so all of it is tested on the host. The one
//! look at the file is who could have written it: `shot.txt` is in ProgramData, where any user can make it, and the bar that
//! sends screenshots where it says often runs elevated.
//! After upstream's `shotcfg.rs` (17d4895a), with the switches of the page kept in the same file.

/// What the file says. The panel writes the first group; the upload's address and fields are typed into the file by the user.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Cfg {
    /// The capture key: a virtual key with [`CTRL`], [`SHIFT`], [`ALT`], [`WIN`] or-ed in (0: PrtSc).
    pub key: u32,
    /// PrtSc is the bar's under Explorer too.
    pub always: bool,
    pub clip: bool,
    pub file: bool,
    /// Empty: Pictures\Screenshots.
    pub folder: String,
    pub name: String,
    pub format: Format,
    /// The JPG quality, one of [`QUALITIES`].
    pub quality: u32,
    /// "Upload every screenshot". Nothing is sent while this is off or `url` is empty.
    pub upload: bool,
    pub url: String,
    pub method: String,
    pub body: String,
    pub file_field: String,
    pub fields: Vec<(String, String)>,
    pub headers: Vec<(String, String)>,
    /// The json / xml body.
    pub template: String,
    /// Where the picture's address is in a JSON answer ("attachments.0.url"); empty: the whole answer.
    pub link: String,
}

impl Default for Cfg {
    fn default() -> Self {
        Self { key: 0, always: false, clip: true, file: true, folder: String::new(), name: String::new(), format: Format::Png, quality: 90, upload: false, url: String::new(), method: String::new(), body: String::new(), file_field: String::new(), fields: Vec::new(), headers: Vec::new(), template: String::new(), link: String::new() }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Format {
    Png,
    Jpg,
    Webp,
}

impl Format {
    pub const ALL: [Format; 3] = [Format::Png, Format::Jpg, Format::Webp];

    /// The file's extension, which is also what the settings file says.
    pub const fn ext(self) -> &'static str {
        match self {
            Format::Png => "png",
            Format::Jpg => "jpg",
            Format::Webp => "webp",
        }
    }

    pub const fn mime(self) -> &'static str {
        match self {
            Format::Png => "image/png",
            Format::Jpg => "image/jpeg",
            Format::Webp => "image/webp",
        }
    }
}

pub(crate) const DEFAULT_NAME: &str = "Screenshot %Y-%m-%d %H-%M-%S";
pub(crate) const QUALITIES: [u32; 6] = [60, 75, 85, 90, 95, 100];
/// The keys the panel writes: a reset takes them out of the file (the upload's address and fields stay, switched off).
pub(crate) const PANEL_KEYS: [&str; 9] = ["key", "always", "clipboard", "file", "folder", "name", "format", "quality", "upload"];

/// The settings `text` says. While the machine's `shot.txt` is one somebody else could have written, nothing of it is acted on.
pub(crate) fn parse(text: &str) -> Cfg {
    let planted = settings_file().is_some_and(|f| winrust_common::trust::read(&f).is_err_and(|e| e.kind() == std::io::ErrorKind::PermissionDenied));
    if planted { distrusted(fields(text)) } else { fields(text) }
}

fn settings_file() -> Option<std::path::PathBuf> {
    winrust_common::data_file("shot.txt")
}

/// What is left of a file that is not to be trusted: the defaults (its folder could be one its author reads), and the switch
/// and the address, so that the upload it asks for is tried and refused aloud.
fn distrusted(c: Cfg) -> Cfg {
    Cfg { upload: c.upload, url: c.url, ..Cfg::default() }
}

fn fields(text: &str) -> Cfg {
    let mut c = Cfg::default();
    let on = |v: &str| v == "1";
    for line in text.lines().map(|l| l.trim_start_matches('\u{feff}').trim()).filter(|l| !l.starts_with('#')) {
        let Some((k, v)) = line.split_once('=') else { continue };
        let (k, v) = (k.trim(), v.trim().to_string());
        match k {
            "key" => c.key = u32::from_str_radix(v.trim_start_matches("0x"), 16).ok().filter(|&k| hotkey_allowed(k)).unwrap_or(0),
            "always" => c.always = on(&v),
            "clipboard" => c.clip = on(&v),
            "file" => c.file = on(&v),
            "format" => c.format = Format::ALL.into_iter().find(|f| f.ext() == v.to_ascii_lowercase()).unwrap_or(Format::Png),
            "quality" => c.quality = v.parse().ok().filter(|q| QUALITIES.contains(q)).unwrap_or(90),
            "upload" => c.upload = on(&v),
            "folder" => c.folder = v,
            "name" => c.name = v,
            "url" => c.url = v,
            "method" => c.method = v.to_ascii_uppercase(),
            "body" => c.body = v.to_ascii_lowercase(),
            "file_field" => c.file_field = v,
            "template" => c.template = v,
            "link" => c.link = v,
            _ => {
                if let Some(k) = k.strip_prefix("field.") {
                    c.fields.push((k.to_string(), v));
                } else if let Some(k) = k.strip_prefix("header.") {
                    c.headers.push((k.to_string(), v));
                }
            }
        }
    }
    if !c.clip && !c.file {
        c.clip = true; // a screenshot has to go somewhere
    }
    c
}

fn key_of(line: &str) -> Option<&str> {
    line.trim_start_matches('\u{feff}').split_once('=').map(|(k, _)| k.trim())
}

/// The text with `key = value` in place of the key's line (or added at the end).
pub(crate) fn with_line(text: &str, key: &str, value: &str) -> String {
    let new = format!("{key} = {value}");
    let mut done = false;
    let mut out: Vec<String> = text
        .lines()
        .map(|l| {
            let hit = !done && key_of(l) == Some(key);
            done |= hit;
            if hit { new.clone() } else { l.to_string() }
        })
        .collect();
    if !done {
        out.push(new);
    }
    out.join("\r\n") + "\r\n"
}

/// The text without the lines of `keys` (a reset: what is not said is the default).
pub(crate) fn without(text: &str, keys: &[&str]) -> String {
    text.lines().filter(|l| !key_of(l).is_some_and(|k| keys.contains(&k))).map(|l| l.to_string() + "\r\n").collect()
}

/// The file name (no extension) of the template: %Y %m %d %H %M %S, %window (the program in front), %% a percent sign.
/// `t`: year, month, day, hour, minute, second. Characters a file name cannot hold become `_`, and so does the start of a name
/// Windows keeps for a device (`CON`, `NUL`, `COM1`...).
pub(crate) fn file_name(template: &str, t: [u16; 6], window: &str) -> String {
    let template = if template.trim().is_empty() { DEFAULT_NAME } else { template };
    let mut out = String::new();
    let mut rest = template;
    while let Some(at) = rest.find('%') {
        out += &rest[..at];
        rest = &rest[at + 1..];
        if let Some(r) = rest.strip_prefix("window") {
            out += window;
            rest = r;
            continue;
        }
        let Some(c) = rest.chars().next() else {
            out.push('%');
            break;
        };
        rest = &rest[c.len_utf8()..];
        match "YmdHMS".find(c) {
            Some(0) => out += &format!("{:04}", t[0]),
            Some(i) => out += &format!("{:02}", t[i]),
            None if c == '%' => out.push('%'),
            None => out.extend(['%', c]),
        }
    }
    out += rest;
    let out: String = out.chars().map(|c| if c.is_control() || r#"\/:*?"<>|"#.contains(c) { '_' } else { c }).take(150).collect();
    let out = out.trim_start().trim_end_matches(['.', ' ']).to_string(); // Windows drops these, and ".." must not remain
    let stem = out.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    let device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.ends_with(|c: char| c.is_ascii_digit() && c != '0'));
    match (out.is_empty(), device) {
        (true, _) => "Screenshot".to_string(),
        (_, true) => format!("_{out}"),
        _ => out,
    }
}

// ---------- the hotkey ----------

pub(crate) const CTRL: u32 = 0x100;
pub(crate) const SHIFT: u32 = 0x200;
pub(crate) const ALT: u32 = 0x400;
pub(crate) const WIN: u32 = 0x800;
pub(crate) const PRTSC: u32 = 0x2C;
/// The capture key was taken away on the Shortcuts page of the settings: no key press has this bit.
pub(crate) const NO_KEY: u32 = 0x1000;

/// What a key press captures with the hotkey `set` (vk | modifiers, 0: PrtSc): None, not ours; Some(false), the screen;
/// Some(true), the active window (Alt on top of the hotkey).
pub(crate) fn hotkey(set: u32, vk: u32, mods: u32) -> Option<bool> {
    let set = if set == 0 { PRTSC } else { set };
    if vk != set & 0xFF {
        return None;
    }
    let want = set & !0xFF;
    if mods == want {
        return Some(false);
    }
    (mods == want | ALT).then_some(true)
}

/// The hotkey as key caps, the modifiers in the board's order: Ctrl, Win, Alt, Shift, then the key.
pub(crate) fn key_caps(set: u32) -> Vec<String> {
    let set = if set == 0 { PRTSC } else { set };
    let mut v: Vec<String> = [(CTRL, "Ctrl"), (WIN, "Win"), (ALT, "Alt"), (SHIFT, "Shift")].into_iter().filter(|&(bit, _)| set & bit != 0).map(|(_, n)| n.to_string()).collect();
    v.push(match set & 0xFF {
        PRTSC => "PrtSc".to_string(),
        0 => "\u{2014}".to_string(), // NO_KEY
        0x91 => "ScrollLock".to_string(),
        0x13 => "Pause".to_string(),
        0x2D => "Insert".to_string(),
        0x2E => "Delete".to_string(),
        0x24 => "Home".to_string(),
        0x23 => "End".to_string(),
        0x21 => "PgUp".to_string(),
        0x22 => "PgDn".to_string(),
        0x20 => "Space".to_string(),
        0x0D => "Enter".to_string(),
        0x09 => "Tab".to_string(),
        v @ 0x70..=0x87 => format!("F{}", v - 0x6F),
        v @ (0x30..=0x39 | 0x41..=0x5A) => char::from(v as u8).to_string(),
        v => format!("0x{v:02X}"),
    });
    v
}

/// A key the user may not take alone: it types or moves, and the bar would swallow it everywhere. Shift does not help.
pub(crate) fn hotkey_allowed(set: u32) -> bool {
    let vk = set & 0xFF;
    set & (CTRL | ALT | WIN) != 0 || matches!(vk, PRTSC | 0x13 | 0x91 | 0x70..=0x87)
}

/// The capture the bar makes instead of letting the key through.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Snip {
    Screen,
    Window,
    Region,
}

/// Whether a key press is a capture key of the bar's. `explorer_up`: Explorer's taskbar runs, so it has PrtSc, unless
/// `always`. `set`: the user's hotkey (0: PrtSc); a key of their own is taken under Explorer too. `down`: the key went down
/// (the hotkey is taken on both, its release included). `mods`: the modifier bits above. `other_tool`: a screenshot tool
/// that takes PrtSc is running (`run::watch_capture_tools`): PrtSc is left to it (upstream #1079, #1165).
pub(crate) fn owned(explorer_up: bool, always: bool, other_tool: bool, set: u32, vk: u32, down: bool, mods: u32) -> Option<Snip> {
    if vk == u32::from(b'S') && mods & (WIN | SHIFT) == WIN | SHIFT {
        return down.then_some(Snip::Region);
    }
    if other_tool && vk == PRTSC {
        return None;
    }
    let prtsc = set == 0 || set == PRTSC;
    let window = |alt: bool| if alt { Snip::Window } else { Snip::Screen };
    if prtsc && vk == PRTSC && !explorer_up {
        return Some(window(mods & ALT != 0)); // nobody else takes PrtSc here, whatever is held with it
    }
    if prtsc && !always {
        return None;
    }
    hotkey(set, vk, mods).map(window)
}

// ---------- the upload ----------

/// The host of an address, for the page: `https://catbox.moe/user/api.php` is `catbox.moe`. Empty for what is not http(s).
pub(crate) fn host(url: &str) -> &str {
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://")).unwrap_or("");
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    host.rsplit('@').next().unwrap_or("") // never the name and password of `user:pass@host`
}

fn base64(data: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            out.push(if i <= c.len() { A[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

/// The arguments of curl.exe for this upload and what goes to its standard input; an error names what stops it (`off`: the
/// switch, `url`: no http(s) address). The settings file is the user's to write and the bar may run elevated, so nothing from
/// it may make curl read a local file or speak anything but HTTP(S): values go through `--form-string`, the picture through
/// standard input, and the arguments are a list, never a command line for a shell.
pub(crate) fn upload(c: &Cfg, name: &str, mime: &str, picture: &[u8]) -> Result<(Vec<String>, Vec<u8>), &'static str> {
    let made = command(c, name, mime, picture)?;
    vouched(c, settings_file().and_then(|f| winrust_common::trust::read(&f).ok()))?;
    Ok(made)
}

/// Sent only as a file that nobody below the bar could have written says, read here again.
fn vouched(c: &Cfg, file: Option<String>) -> Result<(), &'static str> {
    if file.is_some_and(|text| fields(&text) == *c) {
        return Ok(());
    }
    Err(winrust_common::t!(
        "не отправлено: этот файл мог записать не администратор. Проверьте адрес в нём, удалите файл и настройте заново",
        "not sent: someone other than an administrator could have written this file. Check the address in it, delete the file and set it up again",
        ja: "送信しませんでした: このファイルは管理者以外が書き込んだ可能性があります。中のアドレスを確認し、ファイルを削除して設定し直してください",
        pt: "não enviado: alguém que não é administrador pode ter gravado este arquivo. Confira o endereço nele, exclua o arquivo e configure de novo",
        zh: "未发送：此文件可能由非管理员写入。请检查其中的地址，删除该文件后重新设置",
    ))
}

fn command(c: &Cfg, name: &str, mime: &str, picture: &[u8]) -> Result<(Vec<String>, Vec<u8>), &'static str> {
    if !c.upload {
        return Err("off");
    }
    let method = if c.method.is_empty() { "POST" } else { &c.method };
    if !["GET", "POST", "PUT", "PATCH"].contains(&method) {
        return Err("method");
    }
    let url = c.url.replace("%name", &name.replace('%', "%25").replace(' ', "%20").replace('#', "%23").replace('?', "%3F").replace('&', "%26"));
    if host(&url).is_empty() {
        return Err("url");
    }
    // -q first: no .curlrc from the user's profile
    let mut a: Vec<String> = ["-q", "-sS", "--fail-with-body", "--max-time", "60", "--proto", "=http,https", "--globoff", "-X", method].map(String::from).to_vec();
    let header = |a: &mut Vec<String>, k: &str, v: &str| {
        if !k.starts_with('@') {
            a.extend(["-H".to_string(), format!("{k}: {v}")]);
        }
    };
    for (k, v) in &c.headers {
        header(&mut a, k, v);
    }
    let body = if c.body.is_empty() { "multipart" } else { &c.body };
    let fill = |v: &str| if v.contains("%base64") { v.replace("%base64", &base64(picture)).replace("%name", name) } else { v.replace("%name", name) };
    let mut stdin = Vec::new();
    match body {
        _ if method == "GET" => {}
        "multipart" => {
            for (k, v) in &c.fields {
                a.extend(["--form-string".to_string(), format!("{k}={}", v.replace("%name", name))]);
            }
            let field = if c.file_field.is_empty() { "file" } else { &c.file_field };
            if field.contains(['=', ';']) {
                return Err("file_field");
            }
            let safe = name.replace(['"', ';', ','], "_");
            a.extend(["-F".to_string(), format!("{field}=@-;filename=\"{safe}\";type={mime}")]);
            stdin = picture.to_vec();
        }
        "form" | "json" | "xml" | "binary" => {
            let kind = match body {
                "form" => "application/x-www-form-urlencoded",
                "json" => "application/json",
                "xml" => "application/xml",
                _ => mime,
            };
            if !c.headers.iter().any(|(k, _)| k.eq_ignore_ascii_case("content-type")) {
                header(&mut a, "Content-Type", kind);
            }
            stdin = match body {
                "binary" => picture.to_vec(),
                "form" => c.fields.iter().map(|(k, v)| format!("{}={}", percent(k), percent(&fill(v)))).collect::<Vec<_>>().join("&").into_bytes(),
                _ => fill(&c.template).into_bytes(),
            };
            a.extend(["--data-binary".to_string(), "@-".to_string()]);
        }
        _ => return Err("body"),
    }
    a.extend(["--url".to_string(), url]);
    Ok((a, stdin))
}

fn percent(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// The string at `path` ("attachments.0.url") of a JSON answer: object keys and array places, down to a string.
pub(crate) fn json_at(body: &str, path: &str) -> Option<String> {
    let mut p = Json { s: body.as_bytes(), i: 0 };
    let mut keys = path.split('.').peekable();
    while let Some(key) = keys.next() {
        p.space();
        match p.s.get(p.i)? {
            b'{' => {
                p.i += 1;
                loop {
                    p.space();
                    let k = p.string()?;
                    p.space();
                    (p.s.get(p.i) == Some(&b':')).then_some(())?;
                    p.i += 1;
                    if k == key {
                        break;
                    }
                    p.skip()?;
                    p.space();
                    (p.s.get(p.i) == Some(&b',')).then_some(())?;
                    p.i += 1;
                }
            }
            b'[' => {
                p.i += 1;
                for _ in 0..key.parse::<usize>().ok()? {
                    p.skip()?;
                    p.space();
                    (p.s.get(p.i) == Some(&b',')).then_some(())?;
                    p.i += 1;
                }
            }
            _ => return None,
        }
        if keys.peek().is_none() {
            p.space();
            return p.string();
        }
    }
    None
}

/// Just enough of a JSON reader to walk to one string.
struct Json<'a> {
    s: &'a [u8],
    i: usize,
}

impl Json<'_> {
    fn space(&mut self) {
        while self.s.get(self.i).is_some_and(u8::is_ascii_whitespace) {
            self.i += 1;
        }
    }

    fn string(&mut self) -> Option<String> {
        (self.s.get(self.i) == Some(&b'"')).then_some(())?;
        self.i += 1;
        let mut out = Vec::new();
        loop {
            let b = *self.s.get(self.i)?;
            self.i += 1;
            match b {
                b'"' => return String::from_utf8(out).ok(),
                b'\\' => {
                    let e = *self.s.get(self.i)?;
                    self.i += 1;
                    match e {
                        b'n' => out.push(b'\n'),
                        b't' => out.push(b'\t'),
                        b'r' => out.push(b'\r'),
                        b'u' => {
                            let hex = std::str::from_utf8(self.s.get(self.i..self.i + 4)?).ok()?;
                            self.i += 4;
                            let ch = char::from_u32(u32::from_str_radix(hex, 16).ok()?).unwrap_or('\u{fffd}'); // a lone surrogate: an address has none
                            out.extend(ch.encode_utf8(&mut [0; 4]).as_bytes());
                        }
                        other => out.push(other), // \" \\ \/
                    }
                }
                _ => out.push(b),
            }
        }
    }

    /// Steps over one value.
    fn skip(&mut self) -> Option<()> {
        self.space();
        match *self.s.get(self.i)? {
            b'"' => self.string().map(|_| ()),
            open @ (b'{' | b'[') => {
                let close = if open == b'{' { b'}' } else { b']' };
                let mut depth = 0usize;
                loop {
                    match *self.s.get(self.i)? {
                        b'"' => {
                            self.string()?;
                            continue;
                        }
                        b if b == open => depth += 1,
                        b if b == close => depth -= 1,
                        _ => {}
                    }
                    self.i += 1;
                    if depth == 0 {
                        return Some(());
                    }
                }
            }
            _ => {
                while self.s.get(self.i).is_some_and(|b| !matches!(b, b',' | b'}' | b']')) {
                    self.i += 1;
                }
                Some(())
            }
        }
    }
}

/// What the server answered, as the picture's address: the whole answer, or the string at `link` of a JSON one. Only an
/// http(s) address without spaces is one.
pub(crate) fn link_of(body: &str, link: &str) -> Option<String> {
    let l = if link.is_empty() { Some(body.trim().to_string()) } else { json_at(body, link) }?;
    (!host(&l).is_empty() && !l.contains(char::is_whitespace)).then_some(l)
}

#[cfg(test)]
mod tests {
    use super::{*, fields as parse}; // the text alone, whatever this machine's shot.txt is

    const T: [u16; 6] = [2026, 12, 17, 15, 51, 0];

    #[test]
    fn names_follow_the_template_and_stay_valid_file_names() {
        assert_eq!(file_name("%Y-%m-%d_%H-%M-%S_%window", T, "Discord"), "2026-12-17_15-51-00_Discord");
        assert_eq!(file_name("", T, "x"), "Screenshot 2026-12-17 15-51-00");
        assert_eq!(file_name("   ", T, "x"), "Screenshot 2026-12-17 15-51-00");
        assert_eq!(file_name(r"..\..\a:b %q %% %", T, ""), ".._.._a_b %q % %", "no way out of the folder");
        assert_eq!(file_name("..", T, ""), "Screenshot");
        assert_eq!(file_name("%window", T, "a/b"), "a_b");
        assert_eq!(file_name("Shot %window %Y-%m-%d %H-%M", [2026, 12, 20, 14, 5, 33], "Explorer"), "Shot Explorer 2026-12-20 14-05");
        assert_eq!(file_name(&"x".repeat(400), T, "").len(), 150);
        assert_eq!(file_name("name. . ", T, ""), "name");
        // the names Windows keeps for devices
        assert_eq!(file_name("con", T, ""), "_con");
        assert_eq!(file_name("NUL.txt", T, ""), "_NUL.txt");
        assert_eq!(file_name("%window", T, "COM1"), "_COM1");
        assert_eq!(file_name("COM0", T, ""), "COM0");
        assert_eq!(file_name("console", T, ""), "console");
    }

    #[test]
    fn the_file_keeps_what_the_panel_and_the_user_wrote() {
        let text = "\u{feff}# c\nname = %window\nmethod=put\nfield.reqtype = fileupload\nheader.X = a=b\nkey = 0x57b\nformat = JPG\nquality = 75\nupload = 1\nfile = 0\n";
        let c = parse(text);
        assert_eq!((c.name.as_str(), c.method.as_str()), ("%window", "PUT"));
        assert_eq!(c.fields, [("reqtype".into(), "fileupload".into())]);
        assert_eq!(c.headers, [("X".into(), "a=b".into())]);
        assert_eq!((c.key, c.format, c.quality, c.upload, c.file, c.clip), (CTRL | ALT | 0x7B, Format::Jpg, 75, true, false, true));
        assert_eq!(parse(&with_line(text, "name", "n")).name, "n");
        assert_eq!(parse(&with_line(text, "folder", r"D:\s")).folder, r"D:\s");
        // nothing said: as before the page existed
        assert_eq!(parse(""), Cfg::default());
        let d = Cfg::default();
        assert!(d.clip && d.file && !d.upload && d.key == 0 && d.format == Format::Png && d.quality == 90);
        // a reset takes the panel's lines and leaves the server's, switched off
        let reset = parse(&without(&with_line(text, "url", "https://x.test"), &PANEL_KEYS));
        assert_eq!(reset, Cfg { url: "https://x.test".into(), method: "PUT".into(), fields: c.fields.clone(), headers: c.headers.clone(), ..Cfg::default() });
        // what cannot be: both off, a key that types, a quality not offered
        let odd = parse("clipboard = 0\nfile = 0\nkey = 41\nquality = 3\nformat = bmp");
        assert_eq!((odd.clip, odd.file, odd.key, odd.quality, odd.format), (true, false, 0, 90, Format::Png));
    }

    #[test]
    fn hotkeys() {
        assert_eq!(hotkey(0, PRTSC, 0), Some(false));
        assert_eq!(hotkey(0, PRTSC, ALT), Some(true)); // Alt+PrtSc: the window only
        assert_eq!(hotkey(0, PRTSC, WIN), None);
        assert_eq!(hotkey(CTRL | 0x41, 0x41, CTRL), Some(false));
        assert_eq!(hotkey(CTRL | 0x41, 0x41, CTRL | ALT), Some(true));
        assert_eq!(hotkey(CTRL | 0x41, 0x41, 0), None);
        assert_eq!(key_caps(CTRL | SHIFT | 0x34), ["Ctrl", "Shift", "4"]);
        assert_eq!(key_caps(CTRL | ALT | 0x78), ["Ctrl", "Alt", "F9"]);
        assert_eq!(key_caps(SHIFT | WIN | ALT | CTRL | 0x41), ["Ctrl", "Win", "Alt", "Shift", "A"]);
        assert_eq!(key_caps(0), ["PrtSc"]);
        assert!(hotkey_allowed(0x7B) && hotkey_allowed(CTRL | 0x41) && hotkey_allowed(0x13) && hotkey_allowed(0x91) && hotkey_allowed(PRTSC));
        assert!(!hotkey_allowed(0x41) && !hotkey_allowed(SHIFT | 0x41), "a letter, alone or with Shift, types");
    }

    #[test]
    fn the_bar_takes_only_its_own_capture_keys() {
        let s = u32::from(b'S');
        assert_eq!(owned(true, false, false, 0, s, true, WIN | SHIFT), Some(Snip::Region), "Win+Shift+S, under Explorer too");
        assert_eq!(owned(true, false, false, 0, s, false, WIN | SHIFT), None, "its release is not taken");
        assert_eq!(owned(true, false, false, 0, s, true, WIN), None);
        // PrtSc: ours without Explorer, Explorer's with it unless "always"
        assert_eq!(owned(false, false, false, 0, PRTSC, true, 0), Some(Snip::Screen));
        assert_eq!(owned(false, false, false, 0, PRTSC, true, ALT), Some(Snip::Window));
        assert_eq!(owned(false, false, false, 0, PRTSC, false, 0), Some(Snip::Screen), "the release too, so nobody else sees half a key");
        assert_eq!(owned(true, false, false, 0, PRTSC, true, 0), None);
        assert_eq!(owned(true, true, false, 0, PRTSC, true, 0), Some(Snip::Screen));
        assert_eq!(owned(true, true, false, 0, PRTSC, true, ALT), Some(Snip::Window));
        // a key of the user's own is taken under Explorer too, and PrtSc is left alone then
        let f9 = CTRL | ALT | 0x78;
        assert_eq!(owned(true, false, false, f9, 0x78, true, CTRL | ALT), Some(Snip::Screen));
        assert_eq!(owned(true, false, false, f9, 0x78, true, CTRL), None);
        assert_eq!(owned(true, false, false, f9, PRTSC, true, 0), None);
        assert_eq!(owned(true, false, false, CTRL | 0x41, 0x41, true, CTRL | ALT), Some(Snip::Window));
        // a screenshot tool that runs has PrtSc, whatever is held; the other keys stay ours
        for mods in [0, ALT, CTRL] {
            assert_eq!(owned(false, false, true, 0, PRTSC, true, mods), None);
            assert_eq!(owned(false, false, true, 0, PRTSC, false, mods), None);
        }
        assert_eq!(owned(true, true, true, 0, PRTSC, true, 0), None);
        assert_eq!(owned(false, false, true, 0, s, true, WIN | SHIFT), Some(Snip::Region));
        assert_eq!(owned(true, false, true, f9, 0x78, true, CTRL | ALT), Some(Snip::Screen));
    }

    #[test]
    fn nothing_is_sent_until_the_switch_is_on_and_an_address_is_typed() {
        let off = parse("url = https://x.test/u");
        assert_eq!(command(&off, "a.png", "image/png", b"PNG"), Err("off"), "an address alone sends nothing");
        assert_eq!(command(&Cfg::default(), "a.png", "image/png", b"PNG"), Err("off"), "a new machine sends nothing");
        assert_eq!(command(&parse("upload = 1"), "a.png", "image/png", b"PNG"), Err("url"), "the switch alone sends nothing");
        assert_eq!(command(&parse("upload = 1\nurl = file:///c:/x"), "a", "image/png", b""), Err("url"));
        assert_eq!(command(&parse("upload = 1\nurl = ftp://x.test"), "a", "image/png", b""), Err("url"));
        assert_eq!(command(&parse("upload = 1\nurl = https://x.test\nmethod = DELETE"), "a", "image/png", b""), Err("method"));
        assert!(command(&parse("upload = 1\nurl = https://x.test/u"), "a.png", "image/png", b"PNG").is_ok());
    }

    #[test]
    fn the_upload_is_an_argument_list_that_reads_no_local_file() {
        assert_eq!(base64(b"Ma"), "TWE=");
        let c = parse("upload = 1\nurl = https://x.test/u?n=%name\nfile_field = fileToUpload\nfield.userhash = @C:\\secret\nfield.note = a\" & calc.exe");
        let (a, stdin) = command(&c, "a b.png", "image/png", b"PNG").unwrap();
        assert!(a.windows(2).any(|w| w == ["--form-string", "userhash=@C:\\secret"]), "never read as a file");
        assert!(a.windows(2).any(|w| w == ["--form-string", "note=a\" & calc.exe"]), "one argument, whatever is in it");
        assert!(a.contains(&"fileToUpload=@-;filename=\"a b.png\";type=image/png".to_string()));
        assert!(a.contains(&"https://x.test/u?n=a%20b.png".to_string()));
        assert!(a.windows(2).any(|w| w == ["--proto", "=http,https"]) && a[0] == "-q");
        assert_eq!(stdin, b"PNG");
        let j = parse("upload = 1\nurl = https://x.test\nbody = json\ntemplate = {\"i\":\"%base64\"}\nheader.@f = x");
        let (a, stdin) = command(&j, "a", "image/png", b"Ma").unwrap();
        assert_eq!(stdin, b"{\"i\":\"TWE=\"}");
        assert!(!a.iter().any(|x| x.starts_with("@f")));
    }

    #[test]
    fn the_address_is_read_from_the_answer() {
        assert_eq!(link_of(" https://files.catbox.moe/k3v9x2.png\n", ""), Some("https://files.catbox.moe/k3v9x2.png".into()));
        assert_eq!(link_of("<html>error</html>", ""), None);
        assert_eq!(link_of("https://a.test/x y", ""), None);
        let body = r#"{"id": 7, "nested": {"a": [1, {"b": "]"}]}, "attachments": [{"url": "https:\/\/cdn.test\/a.png", "w": 1}, {"url": "https://cdn.test/b.png"}]}"#;
        assert_eq!(link_of(body, "attachments.0.url"), Some("https://cdn.test/a.png".into()));
        assert_eq!(link_of(body, "attachments.1.url"), Some("https://cdn.test/b.png".into()));
        assert_eq!(link_of(body, "attachments.2.url"), None);
        assert_eq!(link_of(body, "id"), None, "not a string");
        assert_eq!(link_of(body, "nope"), None);
        assert_eq!(json_at(r#"{"a":"\u0041\n"}"#, "a"), Some("A\n".into()));
        assert_eq!(host("https://user:pass@catbox.moe/user/api.php"), "catbox.moe");
        assert_eq!((host("https://catbox.moe"), host("catbox.moe"), host("file:///c:/x")), ("catbox.moe", "", ""));
    }

    #[test]
    fn only_what_a_trusted_file_says_is_sent() {
        let text = "upload = 1\nurl = https://example.com/u\nfolder = C:\\Users\\Public\n";
        let c = fields(text);
        assert!(vouched(&c, Some(text.into())).is_ok());
        assert!(vouched(&c, None).is_err(), "no file that may be trusted");
        assert!(vouched(&c, Some(text.replace("example.com", "evil.test"))).is_err(), "the file says something else");
        let left = distrusted(c);
        assert!(left.upload && left.url == "https://example.com/u" && left.folder.is_empty(), "the refusal is heard, nothing else counts");
    }
}
