//! Checks a password with PAM, on a thread of its own. The password lives only in buffers that
//! are wiped when they are dropped, and never reaches a log.

use std::{
    ffi::{CStr, CString, c_char, c_int, c_void},
    path::PathBuf,
    ptr,
};

const PROMPT_ECHO_OFF: c_int = 1;
const PROMPT_ECHO_ON: c_int = 2;
const ERROR_MSG: c_int = 3;
const TEXT_INFO: c_int = 4;
const SUCCESS: c_int = 0;
const CONV_ERR: c_int = 19;
const BUF_ERR: c_int = 5;

#[repr(C)]
struct PamMessage {
    style: c_int,
    text: *const c_char,
}

#[repr(C)]
struct PamResponse {
    resp: *mut c_char,
    retcode: c_int,
}

#[repr(C)]
struct PamConv {
    conv: extern "C" fn(c_int, *mut *const PamMessage, *mut *mut PamResponse, *mut c_void) -> c_int,
    data: *mut c_void,
}

#[link(name = "pam")]
unsafe extern "C" {
    fn pam_start_confdir(
        service: *const c_char,
        user: *const c_char,
        conv: *const PamConv,
        confdir: *const c_char,
        handle: *mut *mut c_void,
    ) -> c_int;
    fn pam_authenticate(handle: *mut c_void, flags: c_int) -> c_int;
    fn pam_end(handle: *mut c_void, status: c_int) -> c_int;
}

/// Text that is wiped from memory when it is dropped.
#[derive(Default)]
pub struct Secret(String);

impl Secret {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn len(&self) -> usize {
        self.0.chars().count()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn push_str(&mut self, text: &str) {
        // Grows into a new buffer, and wipes the old one.
        let mut grown = String::with_capacity((self.0.len() + text.len()).max(64).next_power_of_two());
        grown.push_str(&self.0);
        grown.push_str(text);
        self.clear();
        self.0 = grown;
    }

    pub fn pop(&mut self) {
        if let Some((at, _)) = self.0.char_indices().last() {
            unsafe {
                for b in &mut self.0.as_bytes_mut()[at..] {
                    ptr::write_volatile(b, 0);
                }
            }
            self.0.truncate(at);
        }
    }

    pub fn clear(&mut self) {
        unsafe {
            for b in self.0.as_bytes_mut() {
                ptr::write_volatile(b, 0);
            }
        }
        self.0.clear();
    }

    pub fn copy(&self) -> Secret {
        let mut copy = Secret::default();
        copy.push_str(&self.0);
        copy
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        self.clear();
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret(..)")
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Passed,
    /// The words PAM said, or what went wrong.
    Failed(String),
    /// PAM could not check at all.
    Broken(String),
}

struct Talk {
    password: Option<Secret>,
    said: String,
}

extern "C" fn converse(
    count: c_int,
    messages: *mut *const PamMessage,
    responses: *mut *mut PamResponse,
    data: *mut c_void,
) -> c_int {
    if count <= 0 || messages.is_null() || responses.is_null() || data.is_null() {
        return CONV_ERR;
    }
    let talk = unsafe { &mut *(data as *mut Talk) };
    let replies = unsafe { libc::calloc(count as usize, std::mem::size_of::<PamResponse>()) } as *mut PamResponse;
    if replies.is_null() {
        return BUF_ERR;
    }
    for i in 0..count as usize {
        // Linux-PAM passes an array of pointers.
        let message = unsafe { &**messages.add(i) };
        let text = if message.text.is_null() {
            String::new()
        } else {
            unsafe { CStr::from_ptr(message.text) }.to_string_lossy().into_owned()
        };
        match message.style {
            PROMPT_ECHO_OFF | PROMPT_ECHO_ON => {
                // Only the first question gets the password.
                let Some(password) = talk.password.take() else {
                    unsafe { free_replies(replies, i) };
                    return CONV_ERR;
                };
                let Ok(c) = CString::new(password.as_str()) else {
                    unsafe { free_replies(replies, i) };
                    return CONV_ERR;
                };
                let copy = unsafe { libc::strdup(c.as_ptr()) };
                // The CString is wiped before it goes.
                let mut bytes = c.into_bytes();
                for b in &mut bytes {
                    unsafe { ptr::write_volatile(b, 0) };
                }
                if copy.is_null() {
                    unsafe { free_replies(replies, i) };
                    return BUF_ERR;
                }
                unsafe { (*replies.add(i)).resp = copy };
            }
            ERROR_MSG | TEXT_INFO => {
                if !text.is_empty() {
                    talk.said = text;
                }
            }
            _ => {
                unsafe { free_replies(replies, i) };
                return CONV_ERR;
            }
        }
    }
    unsafe { *responses = replies };
    SUCCESS
}

unsafe fn free_replies(replies: *mut PamResponse, filled: usize) {
    for i in 0..filled {
        let reply = unsafe { &mut *replies.add(i) };
        if !reply.resp.is_null() {
            let len = unsafe { libc::strlen(reply.resp) };
            for j in 0..len {
                unsafe { ptr::write_volatile(reply.resp.add(j), 0) };
            }
            unsafe { libc::free(reply.resp as *mut c_void) };
        }
    }
    unsafe { libc::free(replies as *mut c_void) };
}

/// Where the shell keeps its PAM services.
pub fn directory() -> PathBuf {
    if let Some(dir) = std::env::var_os("CHILI_PAM_DIR") {
        return dir.into();
    }
    let installed = PathBuf::from("/usr/share/chili-shell/lock/pam");
    if installed.is_dir() {
        return installed;
    }
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../shell/lock/pam"))
}

/// Asks a PAM service; `password` is `None` for one that asks for nothing, as the fingerprint.
pub fn check(service: &str, password: Option<Secret>) -> Outcome {
    let user = std::env::var("USER").unwrap_or_default();
    let (Ok(service), Ok(user), Ok(dir)) = (
        CString::new(service),
        CString::new(user),
        CString::new(directory().to_string_lossy().into_owned()),
    ) else {
        return Outcome::Broken("Cannot check the password".into());
    };
    let mut talk = Talk { password, said: String::new() };
    let conv = PamConv {
        conv: converse,
        data: &mut talk as *mut Talk as *mut c_void,
    };
    let mut handle = ptr::null_mut();
    let started = unsafe { pam_start_confdir(service.as_ptr(), user.as_ptr(), &conv, dir.as_ptr(), &mut handle) };
    if started != SUCCESS || handle.is_null() {
        return Outcome::Broken("Cannot check the password".into());
    }
    let result = unsafe { pam_authenticate(handle, 0) };
    unsafe { pam_end(handle, result) };
    drop(talk.password.take());
    match result {
        SUCCESS => Outcome::Passed,
        // Wrong password, unknown user, too many tries, refused.
        6 | 7 | 8 | 9 | 10 | 11 => Outcome::Failed(if talk.said.is_empty() { "Wrong password".into() } else { talk.said }),
        _ => Outcome::Broken(if talk.said.is_empty() { "Cannot check the password".into() } else { talk.said }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn service(dir: &std::path::Path, name: &str, rule: &str) {
        std::fs::write(dir.join(name), format!("auth required {rule}\n")).unwrap();
    }

    #[test]
    fn asks_pam() {
        let dir = std::env::temp_dir().join(format!("chili-pam-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        service(&dir, "yes", "pam_permit.so");
        service(&dir, "no", "pam_deny.so");
        unsafe { std::env::set_var("CHILI_PAM_DIR", &dir) };
        let mut secret = Secret::default();
        secret.push_str("not a password");
        assert_eq!(check("yes", Some(secret.copy())), Outcome::Passed);
        assert!(matches!(check("no", Some(secret)), Outcome::Failed(_)));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn secret_edits() {
        let mut s = Secret::default();
        s.push_str("аб");
        s.push_str("c");
        s.pop();
        assert_eq!(s.as_str(), "аб");
        assert_eq!(s.len(), 2);
    }
}
