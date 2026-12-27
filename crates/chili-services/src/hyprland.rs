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
#[derive(Debug, Clone, PartialEq)]
pub struct Shown {
    pub name: String,
    /// In its own pixels.
    pub size: [u32; 2],
    /// Where it lies among the others and how large it is there.
    pub place: [i32; 4],
}

/// The screen in focus.
pub fn focused() -> Result<Shown> {
    focused_but("")
}

/// The same, but never the one of this name.
pub fn focused_but(name: &str) -> Result<Shown> {
    seen(&request("j/monitors")?, name)
}

fn seen(monitors: &str, but: &str) -> Result<Shown> {
    let mut all: Vec<serde_json::Value> = serde_json::from_str(monitors)?;
    all.retain(|m| m["name"] != but);
    shown(all.iter().find(|m| m["focused"] == true).or(all.first()).context("no screens")?)
}

fn named(monitors: &str, name: &str) -> Result<Shown> {
    let all: Vec<serde_json::Value> = serde_json::from_str(monitors)?;
    shown(all.iter().find(|m| m["name"] == name).context("there is no such screen")?)
}

fn shown(monitor: &serde_json::Value) -> Result<Shown> {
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

fn lua() -> bool {
    let status: Option<Status> = request("j/status").ok().and_then(|reply| serde_json::from_str(&reply).ok());
    status.is_some_and(|s| s.config_provider == "lua")
}

/// How a screen has to be: its mode, its place, how large things are on it and how it is turned.
struct Rule {
    name: String,
    mode: String,
    place: [i64; 2],
    scale: f64,
    turn: i64,
}

impl Rule {
    fn words(&self, lua: bool, on: bool) -> String {
        let Self { name, mode, place: [x, y], scale, turn } = self;
        match (lua, on) {
            (true, true) => format!("hl.monitor({{ output = \"{name}\", mode = \"{mode}\", position = \"{x}x{y}\", scale = {scale}, transform = {turn}, disabled = false }})"),
            (true, false) => format!("hl.monitor({{ output = \"{name}\", disabled = true }})"),
            (false, true) => format!("keyword monitor {name},{mode},{x}x{y},{scale},transform,{turn}"),
            (false, false) => format!("keyword monitor {name},disable"),
        }
    }
}

fn rules(monitors: &str, but: &str) -> Result<(Vec<Rule>, i64)> {
    let all: Vec<serde_json::Value> = serde_json::from_str(monitors)?;
    let mut right = 0;
    let mut rules = Vec::new();
    for monitor in all.iter().filter(|m| m["name"] != but && m["disabled"] != true) {
        let number = |key: &str| monitor[key].as_i64().unwrap_or(0);
        // It is written into a command.
        let name: String = monitor["name"].as_str().unwrap_or_default().chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')).collect();
        let scale = monitor["scale"].as_f64().filter(|s| *s > 0.0).unwrap_or(1.0);
        let turn = number("transform");
        let wide = if turn % 2 == 1 { number("height") } else { number("width") };
        right = right.max(number("x") + (wide as f64 / scale).ceil() as i64);
        let mode = format!("{}x{}@{}", number("width"), number("height"), monitor["refreshRate"].as_f64().unwrap_or(60.0));
        rules.push(Rule { name, mode, place: [number("x"), number("y")], scale, turn });
    }
    Ok((rules, right))
}

/// The words for a shell that put everything back.
fn back(rules: &[Rule], name: &str, lua: bool) -> String {
    let ask = |words: String| format!("hyprctl {}; ", if lua { format!("eval '{words}'") } else { words });
    let on: String = rules.iter().map(|rule| ask(rule.words(lua, true))).collect();
    // The windows go back to their screens before this one is gone.
    format!("{on}sleep 0.7; hyprctl output remove {name}")
}

/// A screen that has no monitor, and what there was before.
pub struct Extra {
    rules: Vec<Rule>,
    lua: bool,
    /// For a shell: takes the screen away, and turns the others on.
    pub back: String,
}

/// What is needed to make one of this name. Nothing is changed yet.
pub fn extra(name: &str) -> Result<Extra> {
    let lua = lua();
    let (rules, _) = rules(&request("j/monitors")?, name)?;
    Ok(Extra { back: back(&rules, name, lua), rules, lua })
}

impl Extra {
    fn ask(&self, words: &str) -> Result<()> {
        let reply = request(&if self.lua { format!("eval {words}") } else { words.to_owned() })?;
        if reply.split_whitespace().any(|word| word != "ok") {
            bail!("Hyprland refused: {reply}");
        }
        Ok(())
    }

    /// Makes it, to the right of the others, and turns these off if it is to be the only one.
    pub fn make(&self, name: &str, [w, h]: [u32; 2], frames: u32, alone: bool) -> Result<Shown> {
        let (_, right) = rules(&request("j/monitors")?, name)?;
        if named(&request("j/monitors")?, name).is_err() {
            let reply = request(&format!("output create headless {name}"))?;
            if reply.trim() != "ok" {
                bail!("Hyprland makes no other screen: {reply}");
            }
        }
        let rule = Rule { name: name.into(), mode: format!("{w}x{h}@{frames}"), place: [right, 0], scale: 1.0, turn: 0 };
        self.ask(&rule.words(self.lua, true))?;
        let wait = |done: &dyn Fn(&str) -> bool| -> Result<()> {
            for _ in 0..100 {
                if done(&request("j/monitors")?) {
                    return Ok(());
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            bail!("the screen does not get ready")
        };
        wait(&|all| named(all, name).is_ok_and(|shown| shown.size == [w, h]))?;
        if alone {
            for other in &self.rules {
                self.ask(&other.words(self.lua, false))?;
            }
            wait(&|all| rules(all, name).is_ok_and(|(others, _)| others.is_empty()))?;
        }
        let shown = named(&request("j/monitors")?, name)?;
        let [x, y, w, h] = shown.place;
        let middle = [x + w / 2, y + h / 2];
        request(&if self.lua {
            format!("dispatch hl.dsp.cursor.move({{ x = {}, y = {} }})", middle[0], middle[1])
        } else {
            format!("dispatch movecursor {} {}", middle[0], middle[1])
        })?;
        Ok(shown)
    }
}

/// Where the pointer is among all the screens.
pub fn pointer() -> Result<[i32; 2]> {
    let reply = request("cursorpos")?;
    let (x, y) = reply.trim().split_once(',').context("no pointer")?;
    Ok([x.trim().parse()?, y.trim().parse()?])
}

/// The window of this program that is seen, by its screen and its place there.
pub fn window(class: &str) -> Result<Option<(String, [i32; 4])>> {
    Ok(lies(&request("j/clients")?, &request("j/monitors")?, class)?)
}

fn lies(clients: &str, monitors: &str, class: &str) -> serde_json::Result<Option<(String, [i32; 4])>> {
    let (clients, monitors): (Vec<serde_json::Value>, Vec<serde_json::Value>) = (serde_json::from_str(clients)?, serde_json::from_str(monitors)?);
    let seen = clients.iter().filter(|c| c["class"] == class && c["mapped"] != false).filter_map(|c| {
        let monitor = monitors.iter().find(|m| m["id"] == c["monitor"])?;
        let on = [&monitor["activeWorkspace"]["id"], &monitor["specialWorkspace"]["id"]].contains(&&c["workspace"]["id"]);
        let number = |v: &serde_json::Value| v.as_i64().and_then(|v| i32::try_from(v).ok());
        let recent = number(&c["focusHistoryID"]).unwrap_or(i32::MAX);
        // One that does not fill the screen may lie under another one.
        if !on || recent != 0 && c["fullscreen"].as_i64().unwrap_or(0) == 0 {
            return None;
        }
        let place = [number(&c["at"][0])? - number(&monitor["x"])?, number(&c["at"][1])? - number(&monitor["y"])?, number(&c["size"][0])?, number(&c["size"][1])?];
        Some((recent, monitor["name"].as_str()?.to_owned(), place))
    });
    Ok(seen.min_by_key(|s| s.0).map(|(_, name, place)| (name, place)))
}

/// Whether the card draws the pointer over the screen, or it is a part of what is recorded there.
pub fn pointer_apart() -> Result<i64> {
    let reply: serde_json::Value = serde_json::from_str(&request("j/getoption cursor:no_hardware_cursors")?)?;
    reply["int"].as_i64().context("no such option")
}

pub fn set_pointer_apart(how: i64) -> Result<()> {
    let reply = request(&if lua() {
        format!("eval hl.config({{ cursor = {{ no_hardware_cursors = {how} }} }})")
    } else {
        format!("keyword cursor:no_hardware_cursors {how}")
    })?;
    if reply.trim() != "ok" {
        bail!("Hyprland keeps the pointer: {reply}");
    }
    Ok(())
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
    fn the_screens_are_put_back_as_they_were() {
        let all = r#"[{"name":"A;x","width":2560,"height":1440,"refreshRate":119.998,"x":0,"y":0,"scale":1.0,"transform":0},
            {"name":"B","width":1920,"height":1080,"refreshRate":60.0,"x":2560,"y":10,"scale":1.5,"transform":1},{"name":"chili","width":100,"height":100,"x":9000,"y":0}]"#;
        let (rules, right) = rules(all, "chili").unwrap();
        assert_eq!(right, 2560 + 720);
        let words = back(&rules, "chili", false);
        assert_eq!(words, "hyprctl keyword monitor Ax,2560x1440@119.998,0x0,1,transform,0; hyprctl keyword monitor B,1920x1080@60,2560x10,1.5,transform,1; sleep 0.7; hyprctl output remove chili");
        assert!(back(&rules, "chili", true).contains("hyprctl eval 'hl.monitor({ output = \"B\", mode = \"1920x1080@60\", position = \"2560x10\", scale = 1.5, transform = 1, disabled = false })'"));
        assert_eq!(rules[1].words(true, false), "hl.monitor({ output = \"B\", disabled = true })");
    }

    #[test]
    fn only_a_window_that_is_seen_counts() {
        let screens = r#"[{"id":0,"name":"A","x":0,"y":0,"activeWorkspace":{"id":1},"specialWorkspace":{"id":0}},{"id":1,"name":"B","x":1000,"y":0,"activeWorkspace":{"id":2},"specialWorkspace":{"id":0}}]"#;
        let window = |space: i32, full: i32, recent: i32| format!(r#"[{{"class":"v","mapped":true,"monitor":1,"workspace":{{"id":{space}}},"at":[1010,20],"size":[300,200],"fullscreen":{full},"focusHistoryID":{recent}}}]"#);
        let place = Some(("B".to_owned(), [10, 20, 300, 200]));
        assert_eq!(lies(&window(2, 0, 0), screens, "v").unwrap(), place);
        assert_eq!(lies(&window(2, 2, 3), screens, "v").unwrap(), place);
        assert_eq!(lies(&window(2, 0, 3), screens, "v").unwrap(), None);
        assert_eq!(lies(&window(3, 2, 0), screens, "v").unwrap(), None);
        assert_eq!(lies(&window(2, 2, 0), screens, "w").unwrap(), None);
    }

    #[test]
    fn the_screen_in_focus_is_taken_as_it_stands() {
        let all = r#"[{"name":"A","width":10,"height":20,"focused":false},{"name":"B","width":1920,"height":1080,"transform":1,"scale":1.5,"x":10,"y":-5,"focused":true}]"#;
        assert_eq!(seen(all, "").unwrap(), Shown { name: "B".into(), size: [1080, 1920], place: [10, -5, 720, 1280] });
        assert_ne!(seen(all, "B").unwrap().name, "B");
        assert!(seen("[]", "").is_err());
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
