//! The agent of polkit for this session: polkit asks it to prove who the user is, it asks the
//! shell for the password and lets `polkit-agent-helper-1` check it with PAM.
//!
//! `CHILI_POLKIT_PROCESS=<pid>` registers it for one process instead of the session, so it can be
//! tried while another agent serves the session: `pkexec` asks for its parent process.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use tokio::{
    io::{AsyncBufReadExt, AsyncWrite, AsyncWriteExt, BufReader},
    sync::mpsc,
};
use zbus::{Connection, OwnedVariant as OwnedValue, Variant as Value};

use super::pam::Secret;

const PATH: &str = "/org/chilishell/PolkitAgent";
const SOCKET: &str = "/run/polkit/agent-helper.socket";
const HELPER: &str = "/usr/lib/polkit-1/polkit-agent-helper-1";

/// One request of polkit, as the dialog shows it.
#[derive(Debug, Clone, Default)]
pub struct Request {
    pub cookie: String,
    pub action: String,
    pub message: String,
    pub user: String,
}

#[derive(Debug, Clone)]
pub enum Told {
    Registered(bool),
    Begin(Request),
    /// The helper asks; `echo` if the answer may be seen.
    Prompt { cookie: String, text: String, echo: bool },
    Info { cookie: String, text: String, error: bool },
    /// The password was wrong; the next try begins.
    Failed(String),
    /// It is over; whether the password was right.
    Done { cookie: String, passed: bool },
}

pub enum Ask {
    Respond(String, Secret),
    Cancel(String),
}

#[derive(Debug, zbus::DBusError)]
#[zbus(prefix = "org.freedesktop.PolicyKit1.Error")]
enum Error {
    #[zbus(error)]
    ZBus(zbus::Error),
    Failed(String),
    Cancelled(String),
}

type Routes = Arc<Mutex<HashMap<String, mpsc::UnboundedSender<Option<Secret>>>>>;

struct Agent {
    routes: Routes,
    tell: Arc<dyn Fn(Told) + Send + Sync>,
}

fn user_name(uid: u32) -> Option<String> {
    let mut buffer = vec![0 as libc::c_char; 4096];
    let mut entry: libc::passwd = unsafe { std::mem::zeroed() };
    let mut found: *mut libc::passwd = std::ptr::null_mut();
    let code = unsafe { libc::getpwuid_r(uid, &mut entry, buffer.as_mut_ptr(), buffer.len(), &mut found) };
    if code != 0 || found.is_null() {
        return None;
    }
    let name = unsafe { std::ffi::CStr::from_ptr(entry.pw_name) };
    name.to_str().ok().map(str::to_owned)
}

/// Undoes `g_strescape`.
fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some(other) => out.push(other),
            None => {}
        }
    }
    out
}

enum Outcome {
    Passed,
    Failed,
    Cancelled,
}

async fn answer(to: &mut (impl AsyncWrite + Unpin), secret: &Secret) -> std::io::Result<()> {
    to.write_all(secret.as_str().as_bytes()).await?;
    to.write_all(b"\n").await?;
    to.flush().await
}

/// One talk with the helper, until it says whether the password was right.
async fn session(
    user: &str,
    cookie: &str,
    answers: &mut mpsc::UnboundedReceiver<Option<Secret>>,
    tell: &(dyn Fn(Told) + Send + Sync),
) -> std::io::Result<Outcome> {
    let (reader, mut writer): (Box<dyn tokio::io::AsyncRead + Unpin + Send>, Box<dyn AsyncWrite + Unpin + Send>);
    let mut child = None;
    match tokio::net::UnixStream::connect(SOCKET).await {
        Ok(stream) => {
            let (r, w) = stream.into_split();
            reader = Box::new(r);
            writer = Box::new(w);
            writer.write_all(format!("{user}\n").as_bytes()).await?;
        }
        Err(error) => {
            log::debug!("no helper socket ({error}), the helper is started");
            let mut spawned = tokio::process::Command::new(HELPER)
                .arg(user)
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .kill_on_drop(true)
                .spawn()?;
            reader = Box::new(spawned.stdout.take().expect("piped"));
            writer = Box::new(spawned.stdin.take().expect("piped"));
            child = Some(spawned);
        }
    }
    writer.write_all(format!("{cookie}\n").as_bytes()).await?;
    writer.flush().await?;
    let mut lines = BufReader::new(reader).lines();
    let outcome = loop {
        tokio::select! {
            line = lines.next_line() => {
                let Some(line) = line? else { break Outcome::Failed };
                let line = unescape(&line);
                let cookie = cookie.to_owned();
                if let Some(text) = line.strip_prefix("PAM_PROMPT_ECHO_OFF ") {
                    tell(Told::Prompt { cookie, text: text.to_owned(), echo: false });
                } else if let Some(text) = line.strip_prefix("PAM_PROMPT_ECHO_ON ") {
                    tell(Told::Prompt { cookie, text: text.to_owned(), echo: true });
                } else if let Some(text) = line.strip_prefix("PAM_ERROR_MSG ") {
                    tell(Told::Info { cookie, text: text.to_owned(), error: true });
                } else if let Some(text) = line.strip_prefix("PAM_TEXT_INFO ") {
                    tell(Told::Info { cookie, text: text.to_owned(), error: false });
                } else if line.starts_with("SUCCESS") {
                    break Outcome::Passed;
                } else {
                    // FAILURE, or a line that is not known.
                    break Outcome::Failed;
                }
            }
            given = answers.recv() => {
                match given {
                    Some(Some(secret)) => answer(&mut writer, &secret).await?,
                    _ => break Outcome::Cancelled,
                }
            }
        }
    };
    drop(writer);
    if let Some(mut child) = child {
        let _ = child.kill().await;
    }
    Ok(outcome)
}

#[zbus::interface(name = "org.freedesktop.PolicyKit1.AuthenticationAgent")]
impl Agent {
    async fn begin_authentication(
        &self,
        action_id: String,
        message: String,
        _icon_name: String,
        _details: HashMap<String, String>,
        cookie: String,
        identities: Vec<(String, HashMap<String, OwnedValue>)>,
    ) -> Result<(), Error> {
        let me = unsafe { libc::getuid() };
        let uids: Vec<u32> = identities
            .iter()
            .filter(|(kind, _)| kind == "unix-user")
            .filter_map(|(_, details)| details.get("uid").and_then(|v| u32::try_from(v).ok()))
            .collect();
        let uid = uids.iter().copied().find(|u| *u == me).or(uids.first().copied());
        let Some(user) = uid.and_then(user_name) else {
            return Err(Error::Failed("no user to ask for".into()));
        };
        log::info!("polkit asks for {action_id} as {user}");
        let (send, mut answers) = mpsc::unbounded_channel();
        self.routes.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(cookie.clone(), send);
        (self.tell)(Told::Begin(Request {
            cookie: cookie.clone(),
            action: action_id,
            message,
            user: user.clone(),
        }));
        let result = loop {
            match session(&user, &cookie, &mut answers, &*self.tell).await {
                Ok(Outcome::Passed) => break Ok(()),
                Ok(Outcome::Failed) => (self.tell)(Told::Failed(cookie.clone())),
                Ok(Outcome::Cancelled) => break Err(Error::Cancelled("cancelled".into())),
                Err(error) => {
                    log::warn!("polkit helper: {error}");
                    break Err(Error::Failed(error.to_string()));
                }
            }
        };
        self.routes.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(&cookie);
        (self.tell)(Told::Done { cookie, passed: result.is_ok() });
        result
    }

    fn cancel_authentication(&self, cookie: String) {
        if let Some(route) = self.routes.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(&cookie) {
            let _ = route.send(None);
        }
    }
}

fn start_time(pid: u32) -> u64 {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
    let rest = stat.rsplit_once(')').map_or("", |(_, r)| r);
    // The start time is the 22nd field; the rest begins at the 3rd.
    rest.split_whitespace().nth(19).and_then(|n| n.parse().ok()).unwrap_or(0)
}

async fn subject(conn: &Connection) -> (String, HashMap<String, Value<'static>>) {
    if let Some(pid) = std::env::var("CHILI_POLKIT_PROCESS").ok().and_then(|p| p.parse::<u32>().ok()) {
        let mut details = HashMap::new();
        details.insert("pid".to_owned(), Value::from(pid));
        details.insert("start-time".to_owned(), Value::from(start_time(pid)));
        return ("unix-process".into(), details);
    }
    let mut id = std::env::var("XDG_SESSION_ID").unwrap_or_default();
    if id.is_empty()
        && let Ok(reply) = conn
            .call_method(
                Some("org.freedesktop.login1"),
                "/org/freedesktop/login1",
                Some("org.freedesktop.login1.Manager"),
                "GetSessionByPID",
                &(std::process::id()),
            )
            .await
        && let Ok(path) = reply.body().deserialize::<zbus::OwnedObjectPath>()
        && let Ok(found) = super::dbus::all(conn, "org.freedesktop.login1", path.as_str(), "org.freedesktop.login1.Session").await
    {
        id = super::dbus::text(&found, "Id");
    }
    let mut details = HashMap::new();
    details.insert("session-id".to_owned(), Value::from(id));
    ("unix-session".into(), details)
}

/// Serves polkit; the shell answers through the sender.
pub fn spawn(runtime: &tokio::runtime::Handle, tell: impl Fn(Told) + Send + Sync + 'static) -> mpsc::UnboundedSender<Ask> {
    let (send, asks) = mpsc::unbounded_channel::<Ask>();
    let tell: Arc<dyn Fn(Told) + Send + Sync> = Arc::new(tell);
    let asks = Arc::new(tokio::sync::Mutex::new(asks));
    chili_services::keep::task(runtime, "polkit", move || {
        let tell = tell.clone();
        let asks = asks.clone();
        async move {
            let mut asks = asks.lock_owned().await;
            let routes: Routes = Arc::default();
            let registered = async {
                let conn = Connection::system().await?;
                conn.object_server().at(PATH, Agent { routes: routes.clone(), tell: tell.clone() }).await?;
                let subject = subject(&conn).await;
                let locale = std::env::var("LANG").unwrap_or_else(|_| "en_US.UTF-8".into());
                conn.call_method(
                    Some("org.freedesktop.PolicyKit1"),
                    "/org/freedesktop/PolicyKit1/Authority",
                    Some("org.freedesktop.PolicyKit1.Authority"),
                    "RegisterAuthenticationAgent",
                    &(subject, locale, PATH),
                )
                .await?;
                zbus::Result::Ok(conn)
            }
            .await;
            let _conn = match registered {
                Ok(conn) => {
                    log::info!("the polkit agent is registered");
                    tell(Told::Registered(true));
                    conn
                }
                Err(error) => {
                    log::warn!("no polkit agent: {error}");
                    tell(Told::Registered(false));
                    return;
                }
            };
            while let Some(ask) = asks.recv().await {
                let (cookie, given) = match ask {
                    Ask::Respond(cookie, secret) => (cookie, Some(secret)),
                    Ask::Cancel(cookie) => (cookie, None),
                };
                if let Some(route) = routes.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(&cookie) {
                    let _ = route.send(given);
                }
            }
        }
    });
    send
}

#[cfg(test)]
mod tests {
    #[test]
    fn unescapes() {
        assert_eq!(super::unescape(r"Password: "), "Password: ");
        assert_eq!(super::unescape(r"a\nb\\c"), "a\nb\\c");
    }
}
