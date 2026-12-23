//! The settings that live in the file of the config: read from what the services loaded, written
//! into the file with its comments and order kept. The services see the file change and load it.

use std::{
    collections::HashMap,
    path::PathBuf,
    time::{Duration, Instant, SystemTime},
};

use chili_services::config::Config;
use toml::Value;

/// Changes wait this long for others before they are written.
const GATHER: Duration = Duration::from_millis(180);
/// What was asked is shown until the services load the file again.
const SETTLE: Duration = Duration::from_millis(1500);

pub struct Prefs {
    path: PathBuf,
    /// Asked, but maybe not loaded yet.
    asked: HashMap<String, Value>,
    /// To be written; `None` takes the key out.
    waiting: Vec<(String, Option<Value>)>,
    save_at: Option<Instant>,
    settle_until: Option<Instant>,
    /// Keys that are in the file, unlike those that are as they come.
    written: Vec<String>,
    /// When the file was read for them.
    looked: Option<SystemTime>,
    pub trouble: String,
}

impl Prefs {
    pub fn new() -> Self {
        let path = chili_services::config::path().unwrap_or_else(|_| PathBuf::from("config.toml"));
        let mut prefs = Self {
            path,
            asked: HashMap::new(),
            waiting: Vec::new(),
            save_at: None,
            settle_until: None,
            written: Vec::new(),
            looked: None,
            trouble: String::new(),
        };
        prefs.look();
        prefs
    }

    /// The path with the home as `~`.
    pub fn short_path(&self) -> String {
        let path = self.path.display().to_string();
        match std::env::var("HOME") {
            Ok(home) if path.starts_with(&format!("{home}/")) => format!("~{}", &path[home.len()..]),
            _ => path,
        }
    }

    pub fn read(&self, config: &Config, key: &str) -> Value {
        if let Some(asked) = self.asked.get(key) {
            return asked.clone();
        }
        current(config, key).unwrap_or(Value::Boolean(false))
    }

    pub fn changed(&self, key: &str) -> bool {
        self.written.iter().any(|k| k == key)
    }

    pub fn write(&mut self, config: &Config, key: &str, next: Value) {
        if self.read(config, key) == next {
            return;
        }
        self.asked.insert(key.to_owned(), next.clone());
        self.plan(key, Some(next));
    }

    /// One setting from elsewhere, written at once.
    pub fn put(config: &Config, key: &str, next: Value) {
        let mut prefs = Self::new();
        prefs.write(config, key, next);
        prefs.save();
        if !prefs.trouble.is_empty() {
            log::warn!("{}", prefs.trouble);
        }
    }

    pub fn reset(&mut self, key: &str) {
        self.asked.remove(key);
        self.plan(key, None);
    }

    fn plan(&mut self, key: &str, next: Option<Value>) {
        self.trouble.clear();
        self.waiting.retain(|(k, _)| k != key);
        self.waiting.push((key.to_owned(), next));
        self.save_at.get_or_insert(Instant::now() + GATHER);
    }

    pub fn deadline(&self) -> Option<Instant> {
        [self.save_at, self.settle_until].into_iter().flatten().min()
    }

    /// Writes what waits, forgets what the services have loaded by now, and sees edits from
    /// elsewhere. Returns whether anything changed.
    pub fn tick(&mut self) -> bool {
        let now = Instant::now();
        let mut changed = false;
        if self.save_at.is_some_and(|at| at <= now) {
            self.save_at = None;
            self.save();
            self.settle_until = Some(now + SETTLE);
            changed = true;
        }
        if self.settle_until.is_some_and(|at| at <= now) && self.save_at.is_none() {
            self.settle_until = None;
            self.asked.clear();
            changed = true;
        }
        let modified = std::fs::metadata(&self.path).and_then(|m| m.modified()).ok();
        if modified != self.looked {
            self.look();
            changed = true;
        }
        changed
    }

    fn save(&mut self) {
        let changes = std::mem::take(&mut self.waiting);
        let before = std::fs::read_to_string(&self.path).unwrap_or_default();
        let mut document = match before.parse::<toml_edit::DocumentMut>() {
            Ok(document) => document,
            Err(error) => {
                self.asked.clear();
                self.trouble = format!("{} cannot be read: {}", self.short_path(), first_line(&error.to_string()));
                return;
            }
        };
        for (key, next) in changes {
            let Some((table, name)) = key.split_once('.') else { continue };
            match next {
                Some(next) => {
                    if !document.contains_table(table) {
                        document.insert(table, toml_edit::Item::Table(toml_edit::Table::new()));
                    }
                    if let Some(table) = document.get_mut(table).and_then(|t| t.as_table_like_mut()) {
                        let fresh = edit_value(&next);
                        // A key that is there keeps its comments and spaces.
                        match table.get_mut(name).and_then(|item| item.as_value_mut()) {
                            Some(old) => {
                                let decor = old.decor().clone();
                                *old = fresh;
                                *old.decor_mut() = decor;
                            }
                            None => {
                                table.insert(name, toml_edit::value(fresh));
                            }
                        }
                    }
                }
                None => {
                    let empty = document.get_mut(table).and_then(|t| t.as_table_like_mut()).is_some_and(|t| {
                        t.remove(name);
                        t.is_empty()
                    });
                    if empty {
                        document.remove(table);
                    }
                }
            }
        }
        let text = document.to_string();
        if text != before {
            if let Some(dir) = self.path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            if let Err(error) = std::fs::write(&self.path, &text) {
                self.asked.clear();
                self.trouble = format!("Cannot write {}: {error}", self.short_path());
                return;
            }
        }
        self.look();
    }

    /// Reads which keys the file has.
    fn look(&mut self) {
        self.looked = std::fs::metadata(&self.path).and_then(|m| m.modified()).ok();
        let text = std::fs::read_to_string(&self.path).unwrap_or_default();
        self.written = text.parse::<toml::Table>().map(|table| keys(&table)).unwrap_or_default();
    }
}

/// What the services have now under a key like `frame.thickness`.
pub fn current(config: &Config, key: &str) -> Option<Value> {
    let (table, name) = key.split_once('.')?;
    let all = Value::try_from(config).ok()?;
    all.get(table)?.get(name).cloned()
}

fn keys(table: &toml::Table) -> Vec<String> {
    let mut keys = Vec::new();
    for (name, inner) in table {
        if let Value::Table(inner) = inner {
            for key in inner.keys() {
                keys.push(format!("{name}.{key}"));
            }
        }
    }
    keys
}

fn first_line(text: &str) -> &str {
    text.lines().find(|l| !l.trim().is_empty()).unwrap_or(text)
}

fn edit_value(value: &Value) -> toml_edit::Value {
    match value {
        Value::String(s) => s.as_str().into(),
        Value::Integer(i) => (*i).into(),
        Value::Float(f) => (*f).into(),
        Value::Boolean(b) => (*b).into(),
        Value::Array(items) => {
            let mut array = toml_edit::Array::new();
            for item in items {
                array.push(edit_value(item));
            }
            toml_edit::Value::Array(array)
        }
        Value::Datetime(d) => d.to_string().into(),
        Value::Table(table) => {
            let mut inline = toml_edit::InlineTable::new();
            for (k, v) in table {
                inline.insert(k, edit_value(v));
            }
            toml_edit::Value::InlineTable(inline)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_and_keeps_comments() {
        let dir = std::env::temp_dir().join(format!("chili-prefs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "# mine\n[frame]\n# thin\nthickness = 4\n").unwrap();
        let mut prefs = Prefs {
            path: path.clone(),
            asked: HashMap::new(),
            waiting: Vec::new(),
            save_at: None,
            settle_until: None,
            written: Vec::new(),
            looked: None,
            trouble: String::new(),
        };
        let config = Config::default();
        prefs.write(&config, "frame.thickness", Value::Integer(9));
        prefs.write(&config, "bar.autohide", Value::Boolean(false));
        prefs.save();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("# mine") && text.contains("# thin"), "{text}");
        assert!(text.contains("thickness = 9"), "{text}");
        assert!(text.contains("[bar]") && text.contains("autohide = false"), "{text}");
        assert!(prefs.changed("bar.autohide"));
        prefs.reset("bar.autohide");
        prefs.save();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("[bar]"), "{text}");
        assert!(!prefs.changed("bar.autohide"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A row whose key is not in the config would write what nobody can read.
    #[test]
    fn every_setting_is_in_the_config() {
        let config = Config::default();
        for page in crate::settings::pages::pages() {
            for row in page.sections.iter().flat_map(|s| &s.rows).filter(|r| !r.key.is_empty()) {
                assert!(current(&config, row.key).is_some(), "{}", row.key);
            }
        }
    }

    #[test]
    fn reads_the_config() {
        let config = Config::default();
        assert_eq!(current(&config, "frame.thickness").and_then(|v| v.as_integer()).is_some(), true);
    }
}
