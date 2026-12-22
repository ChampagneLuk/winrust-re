//! Fetching a calendar feed: one HTTPS GET with Windows' own client (WinHTTP), on the thread of `calendars` that asked.
//!
//! The address of a private calendar is a secret, so nothing here writes it anywhere and [`Fail`] carries no text. Only
//! `https://` is spoken (`webcal://` is the same thing by another name): no other scheme, no file, no address with a user name
//! in it, no bare IP or one-word host. A redirect may lead to another HTTPS address and never down to HTTP, at most five times.
//! Certificates are checked as Windows checks them; nothing turns that off. Cookies and sign-in answers are off. Every step has
//! its time limit, the whole download another, and a body over [`MAX_BODY`] is refused instead of kept.
use std::ffi::c_void;
use windows_sys::Win32::Foundation::GetLastError;
use windows_sys::Win32::Networking::WinHttp::*;

/// The largest feed that is read: 4 MiB (a busy calendar of several years is a few hundred KiB).
pub(crate) const MAX_BODY: usize = 4 << 20;
/// Resolve, connect, send, and each wait for more of the answer: ms.
const STEP_MS: i32 = 10_000;
/// The whole download.
const ALL_MS: u128 = 30_000;

/// Why a feed did not arrive. No variant holds any part of the address.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fail {
    /// The server knows no such calendar or does not let us in (401, 403, 404, 410): the address stopped working.
    Address,
    /// No network, no such host, no answer in time.
    Offline,
    /// The server's certificate did not pass.
    Cert,
    /// The server answered with an error of its own.
    Server,
    TooBig,
    /// What came is not a calendar.
    NotCalendar,
}

/// Where a calendar address leads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Target {
    pub host: String,
    pub port: u16,
    /// The path with its query, from the first `/`.
    pub path: String,
}

/// Reads a calendar address; `None` for anything that is not `https://host.name/path` (or `webcal://`).
///
/// ponytail: a host has to be ASCII (an international name works in its `xn--` form); IPv6 literals are not taken.
pub(crate) fn target(url: &str) -> Option<Target> {
    let u = url.trim();
    if u.len() > 2048 || u.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return None;
    }
    let (scheme, rest) = u.split_once("://")?;
    if !scheme.eq_ignore_ascii_case("https") && !scheme.eq_ignore_ascii_case("webcal") {
        return None;
    }
    let (auth, path) = rest.split_at(rest.find('/')?);
    let path = path.split('#').next()?;
    let (host, port) = match auth.rsplit_once(':') {
        Some((h, p)) => (h, p.parse::<u16>().ok().filter(|&p| p != 0)?),
        None => (auth, 443),
    };
    let labels = || host.split('.');
    let named = labels().count() >= 2
        && labels().all(|l| !l.is_empty() && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
        && labels().next_back().is_some_and(|l| l.chars().any(|c| c.is_ascii_alphabetic()));
    (named && path.len() > 1).then(|| Target { host: host.to_ascii_lowercase(), port, path: path.to_string() })
}

/// An open WinHTTP handle, closed when it goes.
struct Handle(*mut c_void);

impl Handle {
    fn new(h: *mut c_void) -> Option<Self> {
        (!h.is_null()).then_some(Self(h))
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: a handle WinHTTP gave us, closed once.
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// What WinHTTP's last error means for the user.
fn failed() -> Fail {
    // SAFETY: reads the thread's last error.
    match unsafe { GetLastError() } {
        ERROR_WINHTTP_SECURE_FAILURE => Fail::Cert,
        ERROR_WINHTTP_REDIRECT_FAILED | ERROR_WINHTTP_INVALID_SERVER_RESPONSE => Fail::Server,
        _ => Fail::Offline,
    }
}

/// The body at `t`. Blocks for up to half a minute: never call it on the thread that paints.
pub(crate) fn get(t: &Target) -> Result<Vec<u8>, Fail> {
    let began = std::time::Instant::now();
    let set = |h: &Handle, option: u32, value: u32| {
        // SAFETY: a DWORD option read from a local.
        unsafe { WinHttpSetOption(h.0, option, std::ptr::from_ref(&value).cast(), 4) != 0 }
    };
    // SAFETY: the documented WinHTTP sequence with NUL-terminated strings and buffers that are locals; every handle is closed
    // by its `Handle`, the request before its connection and that before the session (the reverse of their making).
    unsafe {
        let session = Handle::new(WinHttpOpen(wide("WinRust").as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, std::ptr::null(), std::ptr::null(), 0)).ok_or(Fail::Offline)?;
        WinHttpSetTimeouts(session.0, STEP_MS, STEP_MS, STEP_MS, STEP_MS);
        let connect = Handle::new(WinHttpConnect(session.0, wide(&t.host).as_ptr(), t.port, 0)).ok_or(Fail::Offline)?;
        let request = Handle::new(WinHttpOpenRequest(connect.0, wide("GET").as_ptr(), wide(&t.path).as_ptr(), std::ptr::null(), std::ptr::null(), std::ptr::null(), WINHTTP_FLAG_SECURE)).ok_or(Fail::Offline)?;
        // never from HTTPS down to HTTP, a few hops at most, no cookies kept, no credentials offered
        let safe = set(&request, WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP)
            && set(&request, WINHTTP_OPTION_MAX_HTTP_AUTOMATIC_REDIRECTS, 5)
            && set(&request, WINHTTP_OPTION_DISABLE_FEATURE, WINHTTP_DISABLE_COOKIES)
            && set(&request, WINHTTP_OPTION_DISABLE_FEATURE, WINHTTP_DISABLE_AUTHENTICATION);
        if !safe {
            return Err(Fail::Offline); // without the limits nothing is sent
        }
        if WinHttpSendRequest(request.0, std::ptr::null(), 0, std::ptr::null(), 0, 0, 0) == 0 || WinHttpReceiveResponse(request.0, std::ptr::null_mut()) == 0 {
            return Err(failed());
        }
        let (mut status, mut size) = (0u32, 4u32);
        if WinHttpQueryHeaders(request.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, std::ptr::null(), std::ptr::from_mut(&mut status).cast(), &mut size, std::ptr::null_mut()) == 0 {
            return Err(Fail::Server);
        }
        match status {
            200 => {}
            401 | 403 | 404 | 410 => return Err(Fail::Address),
            _ => return Err(Fail::Server),
        }
        let mut body = Vec::new();
        let mut chunk = vec![0u8; 64 << 10];
        loop {
            let mut got = 0u32;
            if WinHttpReadData(request.0, chunk.as_mut_ptr().cast(), chunk.len() as u32, &mut got) == 0 {
                return Err(failed());
            }
            if got == 0 {
                return Ok(body);
            }
            body.extend_from_slice(chunk.get(..got as usize).unwrap_or(&[]));
            if body.len() > MAX_BODY {
                return Err(Fail::TooBig);
            }
            if began.elapsed().as_millis() > ALL_MS {
                return Err(Fail::Offline);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "downloads a public holiday calendar from the internet"]
    fn a_public_calendar_is_downloaded_and_a_wrong_address_is_told_apart() {
        let get = |u: &str| get(&target(u).unwrap());
        let body = get("https://calendar.google.com/calendar/ical/en.usa%23holiday%40group.v.calendar.google.com/public/basic.ics").unwrap();
        assert!(body.starts_with(b"BEGIN:VCALENDAR") && body.windows(6).any(|w| w == b"VEVENT"), "{} bytes", body.len());
        println!("{} bytes", body.len());
        assert_eq!(get("https://calendar.google.com/calendar/ical/nobody%40example.com/private-0/basic.ics"), Err(Fail::Address));
        assert_eq!(get("https://no-such-host.invalid/a.ics"), Err(Fail::Offline));
        assert_eq!(get("https://expired.badssl.com/a.ics"), Err(Fail::Cert));
    }

    #[test]
    fn only_https_addresses_of_named_hosts_are_taken() {
        let t = |host: &str, port: u16, path: &str| Some(Target { host: host.into(), port, path: path.into() });
        assert_eq!(target("https://calendar.google.com/calendar/ical/a%40b.com/private-1/basic.ics"), t("calendar.google.com", 443, "/calendar/ical/a%40b.com/private-1/basic.ics"));
        // webcal is https by another name; the case of the scheme and the host does not matter; a fragment is not sent
        assert_eq!(target("  webcal://p52-caldav.iCloud.com/published/2/MTk2?x=1#top \n"), t("p52-caldav.icloud.com", 443, "/published/2/MTk2?x=1"));
        assert_eq!(target("HTTPS://example.org:8443/team.ics"), t("example.org", 8443, "/team.ics"));
        for bad in [
            "",
            "calendar.google.com/settings",          // no scheme
            "http://example.org/a.ics",              // not secure
            "file:///C:/Users/me/secret.ics",        // a file
            "ftp://example.org/a.ics",
            "https://example.org",                   // no path
            "https://example.org/",
            "https:///a.ics",                        // no host
            "https://localhost/a.ics",               // a one-word host
            "https://192.168.1.1/a.ics",             // a bare address
            "https://[::1]/a.ics",
            "https://user:pass@example.org/a.ics",   // a name and password in the address
            "https://example.org:0/a.ics",
            "https://example.org:99999/a.ics",
            "https://exa mple.org/a.ics",
            "https://example.org/a b.ics",
            "https://example..org/a.ics",
            "https://пример.рф/a.ics",
            "https://example.org/a.ics\r\nHost: evil.example",
        ] {
            assert_eq!(target(bad), None, "{bad}");
        }
        assert_eq!(target(&format!("https://example.org/{}", "a".repeat(3000))), None);
    }
}
