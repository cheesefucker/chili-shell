//! Wire format: one JSON object per line over a unix socket.

use std::{env, path::PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Laptop,
    Tablet,
}

/// What the user asked for, as opposed to the [`Mode`] that is in effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModeRequest {
    /// Follow the tablet switch of the device.
    Auto,
    Laptop,
    Tablet,
    Toggle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BarRequest {
    Show,
    Hide,
    Toggle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "lowercase")]
pub enum Request {
    Status,
    /// Keep the connection open and receive the state and config on every change.
    Subscribe,
    Mode {
        mode: ModeRequest,
    },
    Bar {
        bar: BarRequest,
    },
    /// Read the config file again.
    Reload,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    pub mode: Mode,
    /// The mode forced by the user; `None` follows the switch.
    pub forced: Option<Mode>,
    /// Position of the tablet switch; `None` if the device has no switch.
    pub switch: Option<Mode>,
    pub bar_visible: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Event<C> {
    State(State),
    Config { config: C },
    Error { message: String },
}

/// `$CHILI_SOCKET`, or `chili.sock` in the runtime directory.
pub fn socket_path() -> Option<PathBuf> {
    if let Some(path) = env::var_os("CHILI_SOCKET") {
        return Some(path.into());
    }
    env::var_os("XDG_RUNTIME_DIR").map(|dir| PathBuf::from(dir).join("chili.sock"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_keep_their_wire_format() {
        let cases = [
            (Request::Subscribe, r#"{"cmd":"subscribe"}"#),
            (
                Request::Mode {
                    mode: ModeRequest::Auto,
                },
                r#"{"cmd":"mode","mode":"auto"}"#,
            ),
        ];
        for (request, json) in cases {
            assert_eq!(serde_json::to_string(&request).unwrap(), json);
            assert_eq!(serde_json::from_str::<Request>(json).unwrap(), request);
        }
    }

    #[test]
    fn state_is_flat() {
        let event: Event<()> = Event::State(State {
            mode: Mode::Laptop,
            forced: None,
            switch: Some(Mode::Laptop),
            bar_visible: true,
        });
        assert_eq!(
            serde_json::to_string(&event).unwrap(),
            r#"{"type":"state","mode":"laptop","forced":null,"switch":"laptop","bar_visible":true}"#
        );
    }
}
