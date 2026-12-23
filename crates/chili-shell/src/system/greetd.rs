//! The login: greetd checks the password and starts the session of the user, the shell only asks.
//! A message is its length in four bytes and then JSON, both ways.

use std::{
    io::{Read, Write},
    os::unix::net::UnixStream,
    path::{Path, PathBuf},
    time::Duration,
};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

use super::pam::{Outcome, Secret};

/// PAM may wait before it says that a password is wrong.
const PATIENCE: Duration = Duration::from_secs(60);
const LONGEST: usize = 1 << 20;
const FAILED: &str = "Cannot log in";

/// Whether this process is the login screen, and not the shell of a user.
pub fn greets() -> bool {
    std::env::args_os().nth(1).is_some_and(|arg| arg == "--greeter")
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Ask<'a> {
    CreateSession { username: &'a str },
    PostAuthMessageResponse { response: Option<&'a str> },
    StartSession { cmd: [&'a str; 1], env: &'a [String] },
    CancelSession,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Told {
    Success,
    Error { error_type: String, #[serde(default)] description: String },
    AuthMessage { auth_message_type: String, #[serde(default)] auth_message: String },
}

fn wipe(bytes: &mut [u8]) {
    for byte in bytes {
        unsafe { std::ptr::write_volatile(byte, 0) };
    }
}

fn talk(stream: &mut UnixStream, ask: &Ask) -> Result<Told> {
    // Long enough for any password, so that it does not grow and leave a copy behind.
    let mut text = Vec::with_capacity(16 * 1024);
    let sent = serde_json::to_writer(&mut text, ask)
        .map_err(anyhow::Error::from)
        .and_then(|()| Ok(stream.write_all(&u32::try_from(text.len())?.to_ne_bytes())?))
        .and_then(|()| Ok(stream.write_all(&text)?));
    wipe(&mut text);
    sent?;
    let mut length = [0; 4];
    stream.read_exact(&mut length)?;
    let length = u32::from_ne_bytes(length) as usize;
    ensure!(length <= LONGEST, "an answer of {length} bytes");
    let mut answer = vec![0; length];
    stream.read_exact(&mut answer)?;
    Ok(serde_json::from_slice(&answer)?)
}

/// Checks the password, and if it is right asks for the session. It starts once this process is gone.
fn login(socket: &Path, user: &str, password: &Secret, session: &Session) -> Result<Outcome> {
    let mut stream = UnixStream::connect(socket).with_context(|| format!("{}", socket.display()))?;
    stream.set_read_timeout(Some(PATIENCE))?;
    let mut password = Some(password);
    let mut said = String::new();
    let mut told = talk(&mut stream, &Ask::CreateSession { username: user })?;
    loop {
        told = match told {
            Told::Success => break,
            Told::Error { error_type, description } => {
                log::warn!("greetd: {error_type}: {description}");
                let _ = talk(&mut stream, &Ask::CancelSession);
                return Ok(match error_type.as_str() {
                    "auth_error" => Outcome::Failed(if said.is_empty() { "Wrong password".into() } else { said }),
                    _ => Outcome::Broken(FAILED.into()),
                });
            }
            Told::AuthMessage { auth_message_type, auth_message } => match auth_message_type.as_str() {
                "secret" | "visible" => {
                    // Only the first question gets the password.
                    let Some(password) = password.take() else {
                        log::warn!("greetd asks for more: {auth_message}");
                        let _ = talk(&mut stream, &Ask::CancelSession);
                        return Ok(Outcome::Broken("It asks for more than a password".into()));
                    };
                    talk(&mut stream, &Ask::PostAuthMessageResponse { response: Some(password.as_str()) })?
                }
                _ => {
                    if !auth_message.trim().is_empty() {
                        said = auth_message.trim().to_owned();
                    }
                    talk(&mut stream, &Ask::PostAuthMessageResponse { response: None })?
                }
            },
        };
    }
    let start = Ask::StartSession { cmd: [&session.quiet()], env: &session.env() };
    match talk(&mut stream, &start)? {
        Told::Success => Ok(Outcome::Passed),
        other => {
            log::error!("greetd does not start {}: {other:?}", session.name);
            let _ = talk(&mut stream, &Ask::CancelSession);
            Ok(Outcome::Broken("Cannot start the session".into()))
        }
    }
}

/// Something that can be started after the login.
#[derive(Debug, Clone, PartialEq)]
pub struct Session {
    /// The name of its file.
    pub id: String,
    pub name: String,
    pub command: String,
    desktops: String,
}

impl Session {
    fn read(id: &str, text: &str) -> Option<Self> {
        let mut inside = false;
        let mut session = Self { id: id.to_owned(), name: id.to_owned(), command: String::new(), desktops: String::new() };
        for line in text.lines() {
            if let Some(group) = line.trim().strip_prefix('[') {
                inside = group == "Desktop Entry]";
            }
            let Some((key, word)) = line.split_once('=').filter(|_| inside) else { continue };
            let word = word.trim();
            match key.trim() {
                "Name" => session.name = word.to_owned(),
                "Exec" => session.command = word.split(' ').filter(|part| !part.starts_with('%')).collect::<Vec<_>>().join(" "),
                "DesktopNames" => session.desktops = word.trim_end_matches(';').replace(';', ":"),
                "Hidden" | "NoDisplay" if word == "true" => return None,
                _ => {}
            }
        }
        (!session.command.is_empty()).then_some(session)
    }

    /// What it prints goes to the journal. greetd gives it the console, and there the first words of a
    /// compositor would be seen all over the screen until it draws. greetd runs this with a shell.
    fn quiet(&self) -> String {
        format!("systemd-cat --identifier=chili-session {}", self.command)
    }

    fn env(&self) -> Vec<String> {
        let desktops = if self.desktops.is_empty() { &self.id } else { &self.desktops };
        vec![
            "XDG_SESSION_TYPE=wayland".into(),
            format!("XDG_CURRENT_DESKTOP={desktops}"),
            format!("XDG_SESSION_DESKTOP={}", self.id),
        ]
    }
}

fn sessions(dirs: &[PathBuf]) -> Vec<Session> {
    let mut found: Vec<Session> = Vec::new();
    for path in dirs.iter().filter_map(|dir| std::fs::read_dir(dir).ok()).flatten().flatten().map(|entry| entry.path()) {
        let Some(id) = path.file_name().and_then(|name| name.to_str()).and_then(|name| name.strip_suffix(".desktop")) else { continue };
        if found.iter().any(|one| one.id == id) {
            continue;
        }
        if let Some(session) = std::fs::read_to_string(&path).ok().and_then(|text| Session::read(id, &text)) {
            found.push(session);
        }
    }
    found.sort_by(|a, b| a.name.cmp(&b.name));
    found
}

/// People, and not the users of the services.
fn users(passwd: &str) -> Vec<String> {
    passwd
        .lines()
        .filter_map(|line| {
            let mut parts = line.split(':');
            let name = parts.next()?;
            let id: u32 = parts.nth(1)?.parse().ok()?;
            let shell = parts.next_back()?;
            let person = (1000..60000).contains(&id) && !shell.ends_with("/nologin") && !shell.ends_with("/false");
            person.then(|| name.to_owned())
        })
        .collect()
}

/// Who logged in last, and into what.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Last {
    user: String,
    session: String,
}

/// The next one of so many, or the one before; after the last comes the first.
fn turned(at: usize, count: usize, back: bool) -> usize {
    let count = count.max(1);
    (at + if back { count - 1 } else { 1 }) % count
}

/// What is chosen on the login screen.
pub struct Greeter {
    users: Vec<String>,
    sessions: Vec<Session>,
    user: usize,
    session: usize,
    home: PathBuf,
}

impl Greeter {
    pub fn new() -> Self {
        let passwd = std::fs::read_to_string("/etc/passwd").unwrap_or_default();
        let dirs = ["/usr/local/share/wayland-sessions".into(), "/usr/share/wayland-sessions".into()];
        Self::with(users(&passwd), sessions(&dirs), chili_services::greeter::home())
    }

    fn with(users: Vec<String>, sessions: Vec<Session>, home: PathBuf) -> Self {
        let last: Last = std::fs::read_to_string(home.join("last.json")).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
        Self {
            user: users.iter().position(|name| *name == last.user).unwrap_or(0),
            session: sessions.iter().position(|one| one.id == last.session).unwrap_or(0),
            users,
            sessions,
            home,
        }
    }

    pub fn user(&self) -> &str {
        self.users.get(self.user).map_or("", String::as_str)
    }

    pub fn session(&self) -> &str {
        self.sessions.get(self.session).map_or("No sessions", |one| &one.name)
    }

    pub fn several_users(&self) -> bool {
        self.users.len() > 1
    }

    /// The names of all of them.
    pub fn sessions(&self) -> Vec<&str> {
        self.sessions.iter().map(|one| one.name.as_str()).collect()
    }

    pub fn current_session(&self) -> usize {
        self.session
    }

    pub fn pick_session(&mut self, index: usize) {
        if index < self.sessions.len() {
            self.session = index;
        }
    }

    pub fn turn_user(&mut self, back: bool) {
        self.user = turned(self.user, self.users.len(), back);
    }

    pub fn turn_session(&mut self, back: bool) {
        self.session = turned(self.session, self.sessions.len(), back);
    }

    /// Runs on a thread of its own, for PAM takes its time.
    pub fn login(&self) -> impl FnOnce(Secret) -> Outcome + Send + 'static {
        let chosen = self.users.get(self.user).cloned().zip(self.sessions.get(self.session).cloned());
        let home = self.home.clone();
        move |password| {
            let Some((user, session)) = chosen else {
                return Outcome::Broken("There is nobody to log in, or no session".into());
            };
            let Some(socket) = std::env::var_os("GREETD_SOCK") else {
                return Outcome::Broken("greetd is not here".into());
            };
            let outcome = login(Path::new(&socket), &user, &password, &session).unwrap_or_else(|error| {
                log::error!("greetd: {error:#}");
                Outcome::Broken(FAILED.into())
            });
            if outcome == Outcome::Passed {
                let last = Last { user, session: session.id };
                if let Err(error) = serde_json::to_vec(&last).map_err(anyhow::Error::from).and_then(|text| Ok(std::fs::write(home.join("last.json"), text)?)) {
                    log::warn!("the next login will not know who it was: {error:#}");
                }
            }
            outcome
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixListener;

    fn session() -> Session {
        Session::read("hyprland", "[Desktop Entry]\nName=Hyprland\nExec=start-hyprland %U\nDesktopNames=Hyprland;wlroots;\n[Other]\nExec=no\n").unwrap()
    }

    /// Answers as it is told, and gives back what it was asked.
    fn greetd(name: &str, answers: Vec<&'static str>) -> (PathBuf, std::thread::JoinHandle<Vec<serde_json::Value>>) {
        let path = std::env::temp_dir().join(format!("chili-greetd-{name}-{}", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let listener = UnixListener::bind(&path).unwrap();
        let thread = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut asked = Vec::new();
            for answer in answers {
                let mut length = [0; 4];
                stream.read_exact(&mut length).unwrap();
                let mut text = vec![0; u32::from_ne_bytes(length) as usize];
                stream.read_exact(&mut text).unwrap();
                asked.push(serde_json::from_slice(&text).unwrap());
                stream.write_all(&(answer.len() as u32).to_ne_bytes()).unwrap();
                stream.write_all(answer.as_bytes()).unwrap();
            }
            asked
        });
        (path, thread)
    }

    fn password() -> Secret {
        let mut password = Secret::default();
        password.push_str("пароль \"1\"");
        password
    }

    const SECRET: &str = r#"{"type":"auth_message","auth_message_type":"secret","auth_message":"Password:"}"#;
    const SUCCESS: &str = r#"{"type":"success"}"#;

    #[test]
    fn the_right_password_starts_the_session() {
        let (path, thread) = greetd("right", vec![SECRET, SUCCESS, SUCCESS]);
        assert_eq!(login(&path, "me", &password(), &session()).unwrap(), Outcome::Passed);
        let asked = thread.join().unwrap();
        assert_eq!(asked[0], serde_json::json!({ "type": "create_session", "username": "me" }));
        assert_eq!(asked[1], serde_json::json!({ "type": "post_auth_message_response", "response": "пароль \"1\"" }));
        assert_eq!(asked[2]["cmd"], serde_json::json!(["systemd-cat --identifier=chili-session start-hyprland"]));
        assert_eq!(asked[2]["env"][1], "XDG_CURRENT_DESKTOP=Hyprland:wlroots");
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_wrong_password_is_told_and_the_session_is_dropped() {
        let info = r#"{"type":"auth_message","auth_message_type":"info","auth_message":"The account is locked"}"#;
        let error = r#"{"type":"error","error_type":"auth_error","description":"no"}"#;
        let (path, thread) = greetd("wrong", vec![SECRET, info, error, SUCCESS]);
        assert_eq!(login(&path, "me", &password(), &session()).unwrap(), Outcome::Failed("The account is locked".into()));
        let asked = thread.join().unwrap();
        assert_eq!(asked[2], serde_json::json!({ "type": "post_auth_message_response", "response": null }));
        assert_eq!(asked[3]["type"], "cancel_session");
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_second_question_does_not_get_the_password() {
        let (path, thread) = greetd("second", vec![SECRET, SECRET, SUCCESS]);
        assert!(matches!(login(&path, "me", &password(), &session()).unwrap(), Outcome::Broken(_)));
        assert_eq!(thread.join().unwrap()[2]["type"], "cancel_session");
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn people_are_told_from_services() {
        let passwd = "root:x:0:0::/root:/bin/bash\nme:x:1000:1000:A Name,,:/home/me:/bin/zsh\ngreeter:x:966:966::/:/bin/bash\nweb:x:1001:1001::/:/usr/bin/nologin\nnobody:x:65534:65534::/:/bin/sh\n";
        assert_eq!(users(passwd), ["me"]);
    }

    #[test]
    fn hidden_sessions_are_not_offered() {
        assert_eq!(Session::read("a", "[Desktop Entry]\nExec=a\nNoDisplay=true\n"), None);
        assert_eq!(Session::read("a", "[Desktop Entry]\nName=A\n"), None);
    }

    #[test]
    fn choices_go_around_and_the_last_ones_are_remembered() {
        let home = std::env::temp_dir().join(format!("chili-last-{}", std::process::id()));
        std::fs::create_dir_all(&home).unwrap();
        std::fs::write(home.join("last.json"), r#"{"user":"b","session":"gone"}"#).unwrap();
        let mut greeter = Greeter::with(vec!["a".into(), "b".into()], vec![session()], home.clone());
        assert_eq!((greeter.user(), greeter.session()), ("b", "Hyprland"));
        greeter.turn_user(false);
        assert_eq!(greeter.user(), "a");
        assert!(greeter.several_users() && greeter.sessions().len() == 1);
        let mut nobody = Greeter::with(Vec::new(), Vec::new(), home.clone());
        nobody.turn_user(false);
        nobody.turn_session(true);
        assert!(matches!(nobody.login()(password()), Outcome::Broken(_)));
        std::fs::remove_dir_all(home).unwrap();
    }
}
