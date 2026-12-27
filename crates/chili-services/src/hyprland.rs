use std::{
    env,
    io::{BufRead, BufReader, Read, Write},
    os::unix::net::UnixStream,
    path::PathBuf,
};

use anyhow::{Context, Result, bail};
use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Monitor {
    name: String,
    width: u32,
    height: u32,
    refresh_rate: f64,
    x: i32,
    y: i32,
    scale: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Status {
    #[serde(default)]
    config_provider: String,
}

/// Rotates an output together with the touchscreen and the pen on it.
/// An empty name stands for the built-in display, or the first one where there is none.
pub fn rotate(output: &str, transform: u8) -> Result<()> {
    let monitors: Vec<Monitor> = serde_json::from_str(&request("j/monitors")?)?;
    let monitor = monitors
        .iter()
        .find(|monitor| {
            if output.is_empty() {
                is_built_in(&monitor.name)
            } else {
                monitor.name == output
            }
        })
        .or(monitors.first().filter(|_| output.is_empty()))
        .context("no display to rotate")?;

    // Hyprland before 0.55 has neither this request nor Lua configs.
    let lua = request("j/status")
        .ok()
        .and_then(|reply| serde_json::from_str::<Status>(&reply).ok())
        .is_some_and(|status| status.config_provider == "lua");
    let reply = request(&rotation_request(monitor, transform, lua))?;
    if reply.split_whitespace().any(|word| word != "ok") {
        bail!("Hyprland refused to rotate {}: {reply}", monitor.name);
    }
    Ok(())
}

/// Calls back whenever the user's config replaces the rotation.
pub fn on_config_reload(mut callback: impl FnMut()) -> Result<()> {
    let events = BufReader::new(UnixStream::connect(socket(".socket2.sock")?)?);
    for line in events.lines() {
        if line?.starts_with("configreloaded>>") {
            callback();
        }
    }
    Ok(())
}

fn is_built_in(name: &str) -> bool {
    ["eDP", "LVDS", "DSI"]
        .iter()
        .any(|prefix| name.starts_with(prefix))
}

fn rotation_request(monitor: &Monitor, transform: u8, lua: bool) -> String {
    let Monitor {
        name,
        width,
        height,
        refresh_rate,
        x,
        y,
        scale,
    } = monitor;
    if lua {
        format!(
            "eval hl.monitor({{ output = \"{name}\", mode = \"{width}x{height}@{refresh_rate}\", \
             position = \"{x}x{y}\", scale = {scale}, transform = {transform} }}) \
             hl.config({{ input = {{ touchdevice = {{ transform = {transform} }}, \
             tablet = {{ transform = {transform} }} }} }})"
        )
    } else {
        format!(
            "[[BATCH]]keyword monitor {name},{width}x{height}@{refresh_rate},{x}x{y},{scale},\
             transform,{transform};keyword input:touchdevice:transform {transform};\
             keyword input:tablet:transform {transform}"
        )
    }
}

fn request(request: &str) -> Result<String> {
    let mut stream = UnixStream::connect(socket(".socket.sock")?)?;
    stream.write_all(request.as_bytes())?;
    let mut reply = String::new();
    stream.read_to_string(&mut reply)?;
    Ok(reply)
}

/// The screens as lines for the login screen: the name, the mode, the place and the scale.
pub fn screens() -> Result<Vec<String>> {
    let monitors: Vec<Monitor> = serde_json::from_str(&request("j/monitors")?)?;
    Ok(monitors
        .iter()
        .map(|m| format!("{} {}x{}@{} {}x{} {}", m.name, m.width, m.height, m.refresh_rate, m.x, m.y, m.scale))
        .collect())
}

/// How much wider than tall the screen in focus is, its name, and these pens and
/// touchscreens work on it alone.
pub fn draw_on_focused(pens: &[String]) -> Result<(f32, String)> {
    let monitors: serde_json::Value = serde_json::from_str(&request("j/monitors")?)?;
    let all = monitors.as_array().context("no screens")?;
    let monitor = all.iter().find(|m| m["focused"] == true).or(all.first()).context("no screens")?;
    let name: String = monitor["name"].as_str().unwrap_or_default().chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
    let size = |key: &str| monitor[key].as_f64().filter(|v| *v > 0.0).context("a screen without a size");
    let (width, height) = (size("width")?, size("height")?);
    let turned = monitor["transform"].as_i64().unwrap_or(0) % 2 == 1;
    let status: Option<Status> = request("j/status").ok().and_then(|reply| serde_json::from_str(&reply).ok());
    let lua = status.is_some_and(|s| s.config_provider == "lua");
    for pen in pens {
        let reply = request(&if lua {
            format!("eval hl.device({{ name = \"{pen}\", output = \"{name}\", transform = 0 }})")
        } else {
            format!("[[BATCH]]keyword device[{pen}]:output {name};keyword device[{pen}]:transform 0")
        })?;
        if reply.split_whitespace().any(|word| word != "ok") {
            log::warn!("Hyprland did not give {name} to {pen}: {}", reply.trim());
        }
    }
    let aspect = if turned { height / width } else { width / height };
    Ok((aspect as f32, name))
}

/// A screen as it is seen.
#[derive(Debug, PartialEq)]
pub struct Shown {
    pub name: String,
    /// In its own pixels.
    pub size: [u32; 2],
    /// Where it lies among the others and how large it is there.
    pub place: [i32; 4],
}

/// The screen in focus.
pub fn focused() -> Result<Shown> {
    seen(&request("j/monitors")?)
}

fn seen(monitors: &str) -> Result<Shown> {
    let monitors: serde_json::Value = serde_json::from_str(monitors)?;
    let all = monitors.as_array().context("no screens")?;
    let monitor = all.iter().find(|m| m["focused"] == true).or(all.first()).context("no screens")?;
    let name = monitor["name"].as_str().context("a screen without a name")?.to_owned();
    let side = |key: &str| monitor[key].as_u64().and_then(|v| u32::try_from(v).ok()).filter(|v| *v > 0).context("a screen without a size");
    let (width, height) = (side("width")?, side("height")?);
    let turned = monitor["transform"].as_i64().unwrap_or(0) % 2 == 1;
    let size = if turned { [height, width] } else { [width, height] };
    let scale = monitor["scale"].as_f64().filter(|s| *s > 0.0).unwrap_or(1.0);
    let [x, y] = ["x", "y"].map(|key| monitor[key].as_i64().and_then(|v| i32::try_from(v).ok()).unwrap_or(0));
    let [w, h] = size.map(|v| (f64::from(v) / scale).round() as i32);
    Ok(Shown { name, size, place: [x, y, w, h] })
}

/// The words of an option, as `input:kb_layout`.
pub fn option(name: &str) -> Result<String> {
    let reply: serde_json::Value = serde_json::from_str(&request(&format!("j/getoption {name}"))?)?;
    let words = reply["str"].as_str().unwrap_or_default().lines().next().unwrap_or_default();
    // That is how it writes nothing.
    Ok(if words == "[[EMPTY]]" { String::new() } else { words.to_owned() })
}

fn socket(name: &str) -> Result<PathBuf> {
    let runtime = env::var_os("XDG_RUNTIME_DIR").context("XDG_RUNTIME_DIR is not set")?;
    let instance = env::var_os("HYPRLAND_INSTANCE_SIGNATURE").context("Hyprland is not running")?;
    Ok(PathBuf::from(runtime)
        .join("hypr")
        .join(instance)
        .join(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_screen_in_focus_is_taken_as_it_stands() {
        let all = r#"[{"name":"A","width":10,"height":20,"focused":false},{"name":"B","width":1920,"height":1080,"transform":1,"scale":1.5,"x":10,"y":-5,"focused":true}]"#;
        assert_eq!(seen(all).unwrap(), Shown { name: "B".into(), size: [1080, 1920], place: [10, -5, 720, 1280] });
        assert!(seen("[]").is_err());
    }

    #[test]
    fn rotation_keeps_the_mode_and_scale() {
        let monitor = Monitor {
            name: "eDP-1".into(),
            width: 1920,
            height: 1080,
            refresh_rate: 60.0,
            x: 0,
            y: 0,
            scale: 1.25,
        };
        let lua = rotation_request(&monitor, 3, true);
        assert!(lua.contains(r#"mode = "1920x1080@60""#) && lua.contains("scale = 1.25"));
        let legacy = rotation_request(&monitor, 3, false);
        assert!(legacy.contains("monitor eDP-1,1920x1080@60,0x0,1.25,transform,3;"));
    }
}
