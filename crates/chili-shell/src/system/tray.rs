//! The tray: StatusNotifierItems and their dbusmenus. The shell is the watcher when nobody else
//! is, and a host of the watcher in any case.

use std::{
    collections::BTreeMap,
    hash::{DefaultHasher, Hash, Hasher},
    sync::{Arc, Mutex},
};

use futures_util::StreamExt;
use tokio::sync::mpsc;
use zbus::{
    Connection, MatchRule, MessageStream,
    fdo::RequestNameFlags,
    message::{Header, Type},
    object_server::SignalEmitter,
    OwnedObjectPath, OwnedVariant as OwnedValue, Variant as Value,
};

use super::{dbus, icons::Picture};

const WATCHER: &str = "org.kde.StatusNotifierWatcher";
const WATCHER_PATH: &str = "/StatusNotifierWatcher";
const ITEM: &str = "org.kde.StatusNotifierItem";
const MENU: &str = "com.canonical.dbusmenu";

#[allow(dead_code)] // kept for a part still to come
#[derive(Clone, Default)]
pub struct TrayItem {
    /// The service and the path, as the watcher names it.
    pub key: String,
    pub service: String,
    pub path: String,
    pub id: String,
    pub title: String,
    pub status: String,
    pub icon: String,
    pub theme_path: String,
    pub pixmap: Option<Arc<Picture>>,
    /// Tells one picture from another: a counter on it changes, and its size does not.
    pub print: u64,
    pub menu: Option<String>,
    pub only_menu: bool,
}

impl TrayItem {
    /// What to call it: not every program gives a title.
    pub fn name(&self) -> &str {
        if self.title.is_empty() { &self.id } else { &self.title }
    }
}

impl PartialEq for TrayItem {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
            && self.title == other.title
            && self.status == other.status
            && self.icon == other.icon
            && self.menu == other.menu
            && self.print == other.print
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Entry {
    pub id: i32,
    pub label: String,
    pub enabled: bool,
    pub separator: bool,
    /// "checkmark" or "radio", and whether it is on.
    pub toggle: Option<(String, bool)>,
    pub icon: String,
    pub children: Vec<Entry>,
}

#[derive(Debug, Clone)]
pub enum Ask {
    Activate(String, i32, i32),
    Secondary(String, i32, i32),
    /// The menu of an item is wanted.
    Menu(String),
    Click(String, i32),
}

pub enum Told {
    Items(Vec<TrayItem>),
    Menu(String, Vec<Entry>),
}

fn split(key: &str) -> (String, String) {
    match key.find('/') {
        Some(at) => (key[..at].to_owned(), key[at..].to_owned()),
        None => (key.to_owned(), "/StatusNotifierItem".to_owned()),
    }
}

/// The watcher, when this shell is it.
struct Watcher {
    items: Arc<Mutex<Vec<String>>>,
    changed: mpsc::UnboundedSender<()>,
}

#[zbus::interface(name = "org.kde.StatusNotifierWatcher")]
impl Watcher {
    async fn register_status_notifier_item(
        &self,
        service: String,
        #[zbus(header)] header: Header<'_>,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) {
        let sender = header.sender().map(|s| s.to_string()).unwrap_or_default();
        let key = if service.starts_with('/') {
            format!("{sender}{service}")
        } else if service.contains('/') {
            service
        } else {
            format!("{service}/StatusNotifierItem")
        };
        let added = {
            let mut items = self.items.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            let new = !items.contains(&key);
            if new {
                items.push(key.clone());
            }
            new
        };
        if added {
            let _ = Self::status_notifier_item_registered(&emitter, &key).await;
            let _ = self.changed.send(());
        }
    }

    async fn register_status_notifier_host(&self, _service: String, #[zbus(signal_emitter)] emitter: SignalEmitter<'_>) {
        let _ = Self::status_notifier_host_registered(&emitter).await;
    }

    #[zbus(property)]
    fn registered_status_notifier_items(&self) -> Vec<String> {
        self.items.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
    }

    #[zbus(property)]
    fn is_status_notifier_host_registered(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn protocol_version(&self) -> i32 {
        0
    }

    #[zbus(signal)]
    async fn status_notifier_item_registered(emitter: &SignalEmitter<'_>, service: &str) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn status_notifier_item_unregistered(emitter: &SignalEmitter<'_>, service: &str) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn status_notifier_host_registered(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;
}

fn pixmap(value: &OwnedValue) -> Option<Picture> {
    let list: Vec<(i32, i32, Vec<u8>)> = value.try_clone().ok()?.try_into().ok()?;
    // The largest up to 64 pixels, or the smallest.
    let best = list
        .iter()
        .filter(|(w, h, d)| *w > 0 && *h > 0 && d.len() >= (*w * *h * 4) as usize)
        .max_by_key(|(w, _, _)| if *w <= 64 { *w } else { -*w })?;
    let (w, h, data) = best;
    let mut pixels = Vec::with_capacity(data.len());
    // ARGB in network order to premultiplied BGRA.
    for px in data.chunks_exact(4).take((*w * *h) as usize) {
        let a = px[0] as u32;
        let premul = |c: u8| ((c as u32 * a + 127) / 255) as u8;
        pixels.extend_from_slice(&[premul(px[3]), premul(px[2]), premul(px[1]), a as u8]);
    }
    Some(Picture {
        width: *w as u32,
        height: *h as u32,
        pixels,
    })
}

async fn read_item(conn: &Connection, key: &str) -> Option<TrayItem> {
    let (service, path) = split(key);
    let props = dbus::all(conn, &service, &path, ITEM).await.ok()?;
    let menu = dbus::get::<OwnedObjectPath>(&props, "Menu")
        .map(|p| p.to_string())
        .filter(|p| p != "/");
    let picture = props.get("IconPixmap").and_then(pixmap);
    let print = picture.as_ref().map_or(0, |p| {
        let mut hasher = DefaultHasher::new();
        (p.width, &p.pixels).hash(&mut hasher);
        hasher.finish()
    });
    Some(TrayItem {
        key: key.to_owned(),
        id: dbus::text(&props, "Id"),
        title: dbus::text(&props, "Title"),
        status: dbus::text(&props, "Status"),
        icon: if dbus::text(&props, "Status") == "NeedsAttention" && !dbus::text(&props, "AttentionIconName").is_empty() {
            dbus::text(&props, "AttentionIconName")
        } else {
            dbus::text(&props, "IconName")
        },
        theme_path: dbus::text(&props, "IconThemePath"),
        pixmap: picture.map(Arc::new),
        print,
        menu,
        only_menu: dbus::get::<bool>(&props, "ItemIsMenu").unwrap_or(false),
        service,
        path,
    })
}

type Node = (i32, std::collections::HashMap<String, OwnedValue>, Vec<OwnedValue>);

fn entry(node: Node) -> Option<Entry> {
    let (id, props, children) = node;
    if !dbus::get::<bool>(&props, "visible").unwrap_or(true) {
        return None;
    }
    let children: Vec<Entry> = children
        .into_iter()
        .filter_map(|child| Node::try_from(child).ok())
        .filter_map(entry)
        .collect();
    let kind = dbus::text(&props, "toggle-type");
    Some(Entry {
        id,
        label: dbus::text(&props, "label").replace('_', ""),
        enabled: dbus::get::<bool>(&props, "enabled").unwrap_or(true),
        separator: dbus::text(&props, "type") == "separator",
        toggle: (!kind.is_empty()).then(|| (kind, dbus::get::<i32>(&props, "toggle-state").unwrap_or(0) == 1)),
        icon: dbus::text(&props, "icon-name"),
        children,
    })
}

async fn read_menu(conn: &Connection, service: &str, path: &str) -> Option<Vec<Entry>> {
    let _ = conn.call_method(Some(service), path, Some(MENU), "AboutToShow", &(0i32,)).await;
    let reply = conn
        .call_method(Some(service), path, Some(MENU), "GetLayout", &(0i32, -1i32, Vec::<String>::new()))
        .await
        .inspect_err(|error| log::warn!("no menu of {service}: {error}"))
        .ok()?;
    let (_revision, layout): (u32, Node) = reply
        .body()
        .deserialize()
        .inspect_err(|error| log::warn!("a strange menu of {service}: {error}"))
        .ok()?;
    Some(entry(layout)?.children)
}

async fn publish(
    conn: &Connection,
    tell: &(impl Fn(Told) + Send + Sync),
    items: &mut BTreeMap<String, TrayItem>,
    keys: &Arc<Mutex<Vec<String>>>,
) {
    let wanted: Vec<String> = keys.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
    items.retain(|k, _| wanted.contains(k));
    for key in wanted {
        if let Some(item) = read_item(conn, &key).await {
            items.insert(key, item);
        } else {
            items.remove(&key);
        }
    }
    tell(Told::Items(items.values().cloned().collect()));
}

/// Follows the tray; the sender takes the clicks.
pub fn spawn(runtime: &tokio::runtime::Handle, tell: impl Fn(Told) + Send + Sync + 'static) -> mpsc::UnboundedSender<Ask> {
    let (send, asks) = mpsc::unbounded_channel::<Ask>();
    let asks = Arc::new(tokio::sync::Mutex::new(asks));
    let tell = Arc::new(tell);
    chili_services::keep::task(runtime, "tray", move || {
        let (tell, asks) = (tell.clone(), asks.clone());
        async move {
            let mut asks = asks.lock_owned().await;
            if let Err(error) = run(&*tell, &mut asks).await {
                log::warn!("no tray: {error}");
            }
        }
    });
    send
}

async fn run(tell: &(impl Fn(Told) + Send + Sync), asks: &mut mpsc::UnboundedReceiver<Ask>) -> zbus::Result<()> {
    let conn = Connection::session().await?;
    let keys = Arc::new(Mutex::new(Vec::<String>::new()));
    let (changed, mut changes) = mpsc::unbounded_channel::<()>();
    conn.object_server()
        .at(WATCHER_PATH, Watcher { items: keys.clone(), changed: changed.clone() })
        .await?;
    let own = conn.request_name_with_flags(WATCHER, RequestNameFlags::DO_NOT_QUEUE).await;
    let own = matches!(own, Ok(zbus::fdo::RequestNameReply::PrimaryOwner));
    let host = format!("org.kde.StatusNotifierHost-{}-chili", std::process::id());
    let _ = conn.request_name(host.as_str()).await;
    log::info!("tray: {}", if own { "the watcher is here" } else { "a host of another watcher" });
    if !own {
        let _ = conn
            .call_method(Some(WATCHER), WATCHER_PATH, Some(WATCHER), "RegisterStatusNotifierHost", &(host.as_str(),))
            .await;
        if let Ok(reply) = conn
            .call_method(Some(WATCHER), WATCHER_PATH, Some("org.freedesktop.DBus.Properties"), "Get", &(WATCHER, "RegisteredStatusNotifierItems"))
            .await
            && let Ok(value) = reply.body().deserialize::<OwnedValue>()
            && let Ok(list) = Vec::<String>::try_from(value)
        {
            *keys.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = list;
        }
    }
    let mut signals = MessageStream::for_match_rule(
        MatchRule::builder().msg_type(Type::Signal).build()?,
        &conn,
        None,
    )
    .await?;
    let mut items: BTreeMap<String, TrayItem> = BTreeMap::new();
    publish(&conn, tell, &mut items, &keys).await;
    loop {
        tokio::select! {
            Some(()) = changes.recv() => publish(&conn, tell, &mut items, &keys).await,
            Some(Ok(message)) = signals.next() => {
                let header = message.header();
                let iface = header.interface().map(|i| i.to_string()).unwrap_or_default();
                let member = header.member().map(|m| m.to_string()).unwrap_or_default();
                let sender = header.sender().map(|s| s.to_string()).unwrap_or_default();
                if iface == WATCHER && !own {
                    if let Ok(key) = message.body().deserialize::<String>() {
                        let mut list = keys.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                        if member == "StatusNotifierItemRegistered" && !list.contains(&key) {
                            list.push(key);
                        } else if member == "StatusNotifierItemUnregistered" {
                            list.retain(|k| *k != key);
                        }
                    }
                    publish(&conn, tell, &mut items, &keys).await;
                } else if iface == ITEM {
                    // A new icon, title or state: the few items are read again.
                    let _ = &sender;
                    publish(&conn, tell, &mut items, &keys).await;
                } else if iface == "org.freedesktop.DBus" && member == "NameOwnerChanged"
                    && let Ok((name, _old, new)) = message.body().deserialize::<(String, String, String)>()
                    && new.is_empty()
                {
                    let removed: Vec<String> = {
                        let mut list = keys.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                        let gone: Vec<String> = list.iter().filter(|k| split(k).0 == name).cloned().collect();
                        list.retain(|k| split(k).0 != name);
                        gone
                    };
                    if !removed.is_empty() {
                        if own {
                            for key in &removed {
                                let _ = conn.emit_signal(None::<&str>, WATCHER_PATH, WATCHER, "StatusNotifierItemUnregistered", &(key.as_str(),)).await;
                            }
                        }
                        publish(&conn, tell, &mut items, &keys).await;
                    }
                }
            }
            Some(ask) = asks.recv() => {
                let item = |key: &str| items.get(key).cloned();
                let primary = matches!(ask, Ask::Activate(..));
                match ask {
                    Ask::Activate(key, x, y) | Ask::Secondary(key, x, y) if item(&key).is_some() => {
                        let it = item(&key).expect("checked");
                        let method = if primary { "Activate" } else { "SecondaryActivate" };
                        let _ = conn.call_method(Some(it.service.as_str()), it.path.as_str(), Some(ITEM), method, &(x, y)).await;
                    }
                    Ask::Menu(key) => {
                        if let Some(it) = item(&key) && let Some(menu) = &it.menu
                            && let Some(entries) = read_menu(&conn, &it.service, menu).await
                        {
                            tell(Told::Menu(key, entries));
                        }
                    }
                    Ask::Click(key, id) => {
                        if let Some(it) = item(&key) && let Some(menu) = &it.menu {
                            let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as u32).unwrap_or(0);
                            let _ = conn
                                .call_method(Some(it.service.as_str()), menu.as_str(), Some(MENU), "Event", &(id, "clicked", Value::from(0i32), stamp))
                                .await;
                        }
                    }
                    _ => {}
                }
            }
            else => break,
        }
    }
    Ok(())
}
