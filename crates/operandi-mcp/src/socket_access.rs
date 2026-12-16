//! Who may connect to the bridge's socket: the user running the app, and
//! nobody else (docs/MCP_BRIDGE.md, "Socket").
//!
//! macOS and Linux: the socket file is made owner-only (0600).
//!
//! Windows: an AF_UNIX connect needs write access to the socket file, so
//! the file gets a protected access list with a single entry, full control
//! for the user the app runs as; nothing is inherited from its folder.
//! Checked on Windows 11 (2026-12-12): a connect the list doesn't allow
//! fails with WSAEACCES (10013). The per-user temp folder is not enough on
//! its own: its inherited list can grant other accounts (a sandbox group,
//! for one), and `OPERANDI_MCP_SOCKET` can name any folder.
use std::path::Path;

/// Let only the current user connect to the socket file at `path`.
#[cfg(unix)]
pub(crate) fn restrict_to_owner(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
}

/// Let only the current user connect to the socket file at `path`.
#[cfg(windows)]
pub(crate) fn restrict_to_owner(path: &Path) -> std::io::Result<()> {
    let sid = win::current_user_sid()?;
    win::set_protected_dacl(path, &owner_only_sddl(&sid))
}

/// The access list (SDDL) that allows `sid` full control and nobody else:
/// `P` protects it from inheriting the folder's entries.
#[cfg(windows)]
pub fn owner_only_sddl(sid: &str) -> String {
    format!("D:P(A;;FA;;;{sid})")
}

/// The user this process runs as, as an SID string (`S-1-5-21-…`).
#[cfg(windows)]
pub fn current_user_sid() -> std::io::Result<String> {
    win::current_user_sid()
}

/// The Win32 calls. Each `unsafe` block passes only pointers to buffers it
/// owns or that the previous call handed back, and frees what Windows
/// allocated exactly once.
#[cfg(windows)]
mod win {
    use std::ffi::OsStr;
    use std::io;
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use std::ptr::null_mut;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, LocalFree};
    use windows_sys::Win32::Security::Authorization::{
        ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
        SDDL_REVISION_1,
    };
    use windows_sys::Win32::Security::{
        DACL_SECURITY_INFORMATION, GetTokenInformation, PROTECTED_DACL_SECURITY_INFORMATION,
        PSECURITY_DESCRIPTOR, SetFileSecurityW, TOKEN_QUERY, TOKEN_USER, TokenUser,
    };
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    /// `s` as a NUL-terminated UTF-16 string for a W function.
    fn wide(s: &OsStr) -> Vec<u16> {
        s.encode_wide().chain(Some(0)).collect()
    }

    pub(super) fn current_user_sid() -> io::Result<String> {
        let mut token: HANDLE = null_mut();
        // SAFETY: GetCurrentProcess returns a pseudo-handle (never closed);
        // `token` is a valid place for the opened handle.
        if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let sid = token_user_sid(token);
        // SAFETY: `token` was opened above and is closed once, here.
        unsafe { CloseHandle(token) };
        sid
    }

    fn token_user_sid(token: HANDLE) -> io::Result<String> {
        let mut len = 0u32;
        // SAFETY: a null buffer of length 0 only asks for the size needed,
        // which is written to `len`; the call "fails" by design.
        unsafe { GetTokenInformation(token, TokenUser, null_mut(), 0, &mut len) };
        if len == 0 {
            return Err(io::Error::last_os_error());
        }
        // u64s keep the buffer aligned for TOKEN_USER.
        let mut buf = vec![0u64; (len as usize).div_ceil(8)];
        // SAFETY: `buf` holds at least `len` bytes.
        let ok = unsafe {
            GetTokenInformation(token, TokenUser, buf.as_mut_ptr().cast(), len, &mut len)
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: the call succeeded, so `buf` starts with a TOKEN_USER
        // whose SID points into `buf`, which lives past its last use below.
        let sid = unsafe { (*buf.as_ptr().cast::<TOKEN_USER>()).User.Sid };
        let mut text = null_mut();
        // SAFETY: `sid` is valid (above); `text` receives a LocalAlloc'd string.
        if unsafe { ConvertSidToStringSidW(sid, &mut text) } == 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: on success `text` is NUL-terminated; it is read, then
        // freed once.
        let s = unsafe {
            let len = (0..).take_while(|&i| *text.add(i) != 0).count();
            let s = String::from_utf16_lossy(std::slice::from_raw_parts(text, len));
            LocalFree(text.cast());
            s
        };
        Ok(s)
    }

    pub(super) fn set_protected_dacl(path: &Path, sddl: &str) -> io::Result<()> {
        let sddl = wide(OsStr::new(sddl));
        let mut sd: PSECURITY_DESCRIPTOR = null_mut();
        // SAFETY: `sddl` is NUL-terminated; `sd` receives a LocalAlloc'd
        // descriptor; its size isn't wanted (null).
        let ok = unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                sddl.as_ptr(),
                SDDL_REVISION_1,
                &mut sd,
                null_mut(),
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        let path = wide(path.as_os_str());
        let what = DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION;
        // SAFETY: `path` is NUL-terminated and `sd` is the valid descriptor
        // made above.
        let set = unsafe { SetFileSecurityW(path.as_ptr(), what, sd) };
        let result = if set == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        };
        // SAFETY: `sd` came from the conversion above and is freed once.
        unsafe { LocalFree(sd) };
        result
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn the_access_list_allows_one_user_and_inherits_nothing() {
        let sddl = owner_only_sddl("S-1-5-21-1-2-3-1001");
        assert_eq!(sddl, "D:P(A;;FA;;;S-1-5-21-1-2-3-1001)");
        assert_eq!(sddl.matches("(A;").count(), 1);
        assert!(current_user_sid().unwrap().starts_with("S-1-"));
    }
}
