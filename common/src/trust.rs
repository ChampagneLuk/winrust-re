//! Any user can make a file in %ProgramData% or a named pipe, and our elevated programs read some of them: they act on
//! one only when nobody with fewer rights than their own could have written it.
use std::{
    ffi::c_void,
    fs::{File, OpenOptions},
    io::{self, Read, Write},
    os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
    path::Path,
    ptr::null_mut,
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE, LocalFree},
    Security::{
        ACCESS_ALLOWED_ACE, ACE_HEADER, ACL, Authorization::{GetSecurityInfo, SE_FILE_OBJECT, SE_KERNEL_OBJECT, SE_OBJECT_TYPE},
        CreateWellKnownSid, DACL_SECURITY_INFORMATION, EqualSid, GetAce, GetTokenInformation, IsWellKnownSid, OWNER_SECURITY_INFORMATION, PSID, SetTokenInformation,
        TOKEN_ADJUST_DEFAULT, TOKEN_OWNER, TOKEN_QUERY, TokenOwner,
        TOKEN_USER, TokenUser, WinBuiltinAdministratorsSid, WinCreatorOwnerRightsSid, WinCreatorOwnerSid, WinLocalSystemSid,
    },
    Storage::FileSystem::{BY_HANDLE_FILE_INFORMATION, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT, GetFileInformationByHandle, GetFinalPathNameByHandleW},
    System::Threading::{GetCurrentProcess, OpenProcessToken},
};

/// FILE_WRITE_DATA, FILE_APPEND_DATA, DELETE, WRITE_DAC, WRITE_OWNER, GENERIC_WRITE, GENERIC_ALL.
const CHANGES: u32 = 0x2 | 0x4 | 0x1_0000 | 0x4_0000 | 0x8_0000 | 0x4000_0000 | 0x1000_0000;

fn well_known_admin(sid: PSID) -> bool {
    // SAFETY: a SID out of a security descriptor that is alive.
    unsafe { IsWellKnownSid(sid, WinLocalSystemSid) != 0 || IsWellKnownSid(sid, WinBuiltinAdministratorsSid) != 0 }
}

/// The user of this process's token (the SID sits in the buffer it points into).
fn user_token() -> Option<Box<[u64; 16]>> {
    // SAFETY: the token is closed, the buffer is big enough for a TOKEN_USER and its SID and aligned for it.
    unsafe {
        let mut t: HANDLE = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t) == 0 {
            return None;
        }
        let (mut buf, mut n) = (Box::new([0u64; 16]), 0u32);
        let ok = GetTokenInformation(t, TokenUser, buf.as_mut_ptr().cast(), 128, &mut n);
        CloseHandle(t);
        (ok != 0).then_some(buf)
    }
}

/// Owner and, for a file, everybody who may change it: SYSTEM, the administrators, or `me`.
fn vouched(h: HANDLE, kind: SE_OBJECT_TYPE, me: Option<PSID>, check_dacl: bool) -> bool {
    let (mut owner, mut acl, mut sd): (PSID, *mut ACL, *mut c_void) = (null_mut(), null_mut(), null_mut());
    // SAFETY: `owner` and `acl` point into `sd`, which is freed once at the end; every ACE is read within its size.
    unsafe {
        if GetSecurityInfo(h, kind, OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION, &mut owner, null_mut(), &mut acl, null_mut(), &mut sd) != 0 {
            return false;
        }
        let trusted = |sid: PSID| well_known_admin(sid) || me.is_some_and(|me| EqualSid(sid, me) != 0);
        // no DACL at all means everyone has full access
        let ok = trusted(owner)
            && (!check_dacl
                || (!acl.is_null()
                    && (0..u32::from((*acl).AceCount)).all(|i| {
                        let mut ace: *mut c_void = null_mut();
                        if GetAce(acl, i, &mut ace) == 0 {
                            return false;
                        }
                        let head = &*(ace as *const ACE_HEADER);
                        match head.AceType {
                            1 | 6 | 10 | 12 => true, // the deny kinds take rights away
                            0 | 9 => {
                                let a = &*(ace as *const ACCESS_ALLOWED_ACE);
                                let sid = (&raw const a.SidStart) as PSID;
                                head.AceFlags & 0x8 != 0 // inherit-only: not about this object
                                    || a.Mask & CHANGES == 0
                                    || trusted(sid)
                                    || IsWellKnownSid(sid, WinCreatorOwnerSid) != 0
                                    || IsWellKnownSid(sid, WinCreatorOwnerRightsSid) != 0
                            }
                            _ => false,
                        }
                    })));
        LocalFree(sd);
        ok
    }
}

/// The kernel object behind `h` (a named pipe) belongs to SYSTEM or the administrators: a standard user's process can
/// give nothing either owner.
#[must_use]
pub fn admin_owned(h: &impl AsRawHandle) -> bool {
    vouched(h.as_raw_handle() as HANDLE, SE_KERNEL_OBJECT, None, false)
}

/// Whether the open `file` is a plain file with one name: not a link, nor one of several names of a file elsewhere.
fn is_plain(file: &File) -> bool {
    // SAFETY: a plain query into a local struct.
    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    unsafe { GetFileInformationByHandle(file.as_raw_handle() as HANDLE, &mut info) != 0 && info.dwFileAttributes & (FILE_ATTRIBUTE_REPARSE_POINT | FILE_ATTRIBUTE_DIRECTORY) == 0 && info.nNumberOfLinks == 1 }
}

/// Whether the open file or folder is `rest` under `base` itself. A link at `base` or above it counts as part of `base`; one below
/// it (a junction in a folder of the user's) leads somewhere else, and [`plain`] does not see it: it looks at the last name only.
#[must_use]
pub fn lands_at(file: &impl AsRawHandle, base: &Path, rest: &Path) -> bool {
    let Ok(base) = std::fs::canonicalize(base) else { return false };
    let mut buf = vec![0u16; 32768];
    // SAFETY: the buffer is given with its size.
    let n = unsafe { GetFinalPathNameByHandleW(file.as_raw_handle() as HANDLE, buf.as_mut_ptr(), buf.len() as u32, 0) } as usize;
    n > 0 && n < buf.len() && String::from_utf16_lossy(&buf[..n]).to_lowercase() == base.join(rest).to_string_lossy().to_lowercase()
}

/// Whether the open file is owned by this process's user, SYSTEM or the administrators: not another user's.
#[must_use]
pub fn own(file: &impl AsRawHandle) -> bool {
    let token = user_token();
    // SAFETY: the buffer holds a TOKEN_USER that GetTokenInformation filled.
    let me = token.as_ref().map(|b| unsafe { (*(b.as_ptr() as *const TOKEN_USER)).User.Sid });
    vouched(file.as_raw_handle() as HANDLE, SE_FILE_OBJECT, me, false)
}

/// Opens a file of the user's own without following a link: a program with more rights than the user must not be led to write to a
/// file the user could not. What is in it is still anybody's word. A folder above may still be a link: [`lands_at`].
pub fn plain(path: &Path, options: &mut OpenOptions) -> io::Result<File> {
    let file = options.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT).open(path)?;
    if is_plain(&file) { Ok(file) } else { Err(io::Error::from(io::ErrorKind::PermissionDenied)) }
}

/// Opens a file without following a link, and only when it is a plain file with one name that nobody but SYSTEM and the
/// administrators owns or may change. A caller that is not elevated also takes its own user's: nothing is gained there.
pub fn open(path: &Path, options: &mut OpenOptions) -> io::Result<File> {
    let file = options.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT).open(path)?;
    let h = file.as_raw_handle() as HANDLE;
    let plain = is_plain(&file);
    let token = if crate::proc::elevated() { None } else { user_token() };
    // SAFETY: the buffer holds a TOKEN_USER that GetTokenInformation filled.
    let me = token.as_ref().map(|b| unsafe { (*(b.as_ptr() as *const TOKEN_USER)).User.Sid });
    if plain && vouched(h, SE_FILE_OBJECT, me, true) {
        return Ok(file);
    }
    Err(io::Error::new(
        io::ErrorKind::PermissionDenied,
        crate::t!(
            "файл мог записать не администратор, поэтому он не используется",
            "not used: someone other than an administrator could have written this file",
            ja: "管理者以外が書き込めるファイルのため、使用しません",
            pt: "não usado: alguém que não é administrador pode ter gravado este arquivo",
            zh: "非管理员也可能写入过此文件，因此不使用",
        ),
    ))
}

/// The text of a file that passes [`open`].
pub fn read(path: &Path) -> io::Result<String> {
    let mut s = String::new();
    open(path, OpenOptions::new().read(true))?.read_to_string(&mut s)?;
    Ok(s)
}

/// Makes the administrators, not the user, the owner of what this elevated process creates from here on. Windows does so by itself,
/// but not where UAC is off: a file made there was the user's, and [`open`] refused our own settings the next time.
fn as_administrators() {
    if !crate::proc::elevated() {
        return;
    }
    // SAFETY: the SID is made in a buffer of the greatest size a SID has, the token is closed once.
    unsafe {
        let (mut sid, mut n) = ([0u64; 9], 72u32);
        let mut t: HANDLE = null_mut();
        if CreateWellKnownSid(WinBuiltinAdministratorsSid, null_mut(), sid.as_mut_ptr().cast(), &mut n) != 0
            && OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_DEFAULT, &mut t) != 0
        {
            let owner = TOKEN_OWNER { Owner: sid.as_mut_ptr().cast() };
            SetTokenInformation(t, TokenOwner, (&raw const owner).cast(), size_of::<TOKEN_OWNER>() as u32);
            CloseHandle(t);
        }
    }
}

/// A new file for [`append`] and [`write`].
fn create(path: &Path, options: &mut OpenOptions) -> io::Result<File> {
    as_administrators();
    options.create_new(true).open(path)
}

/// To add to a file that passes [`open`], or to a new one.
pub fn append(path: &Path) -> io::Result<File> {
    match open(path, OpenOptions::new().append(true)) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => create(path, OpenOptions::new().append(true)),
        r => r,
    }
}

/// Puts `text` in place of what a file holds that passes [`open`], or into a new one.
pub fn write(path: &Path, text: &str) -> io::Result<()> {
    let mut f = match open(path, OpenOptions::new().write(true)) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => create(path, OpenOptions::new().write(true))?,
        r => r?,
    };
    f.set_len(0)?;
    f.write_all(text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn icacls(f: &Path, args: &[&str]) {
        let o = crate::system::tool("icacls").arg(f).args(args).output().unwrap();
        assert!(o.status.success(), "icacls {args:?}: {}", String::from_utf8_lossy(&o.stdout));
    }

    // only on files of a temp folder
    #[test]
    fn only_what_nobody_below_the_reader_could_write_is_read() {
        let dir = std::env::temp_dir().join(format!("winrust-trust-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let me = String::from_utf8_lossy(&crate::system::tool("whoami").output().unwrap().stdout).trim().to_string();
        if !crate::proc::elevated() {
            // the temp folder may let other accounts write (sandboxes add theirs): here it is the user's alone
            icacls(&dir, &["/inheritance:r", "/grant:r", &format!("{me}:(OI)(CI)F")]);
        }
        let (f, other) = (dir.join("a.txt"), dir.join("b.txt"));
        let denied = |f: &Path| read(f).unwrap_err().kind() == io::ErrorKind::PermissionDenied;
        assert_eq!(read(&f).unwrap_err().kind(), io::ErrorKind::NotFound);
        write(&f, "x").unwrap();
        if crate::proc::elevated() {
            // the temp folder grants the user: what an administrator's file in ProgramData has
            icacls(&f, &["/reset"]); // the temp folder of GitHub's runners gives the user rights that are not inherited
            icacls(&f, &["/inheritance:r", "/grant:r", "*S-1-5-32-544:F", "*S-1-5-18:F"]);
        }
        assert_eq!(read(&f).unwrap(), "x");
        write(&f, "y").unwrap();
        append(&f).unwrap().write_all(b"z").unwrap();
        assert_eq!(read(&f).unwrap(), "yz");
        fs::hard_link(&f, &other).unwrap();
        assert!(denied(&f), "a second name of a file");
        fs::remove_file(&other).unwrap();
        icacls(&f, &["/grant", "*S-1-1-0:(W)"]);
        assert!(denied(&f), "everyone may write it");
        assert!(write(&f, "no").is_err() && append(&f).is_err());
        assert_eq!(fs::read_to_string(&f).unwrap(), "yz", "and it is left as it is");
        if crate::proc::elevated() {
            icacls(&f, &["/remove", "*S-1-1-0"]);
            icacls(&f, &["/setowner", &me]);
            assert!(denied(&f), "a standard process of the same user owns it");
        }
        fs::remove_dir_all(&dir).unwrap();
    }
}
