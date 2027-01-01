use std::{collections::HashMap, future::Future, sync::Arc};

use anyhow::Result;
use futures_util::future::join_all;
use zbus::{Connection, OwnedVariant as OwnedValue};

use super::dbus::{Changes, Properties, all, get, path, text};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Battery {
    pub percent: u32,
    pub charging: bool,
    /// Seconds, 0 if not known.
    pub to_empty: i64,
    pub to_full: i64,
    /// Watts going in or out.
    pub rate: f64,
    /// Watt hours now and when full.
    pub energy: f64,
    pub capacity: f64,
}

/// What a network wants from those who join.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Guard {
    #[default]
    Open,
    Psk,
    /// Only WPA3.
    Sae,
    /// A name and a certificate, or something as old as WEP: there is no form for it here.
    Foreign,
}

impl Guard {
    fn of(flags: u32, wpa: u32, rsn: u32) -> Self {
        let keys = wpa | rsn;
        if keys & 0x100 != 0 {
            Self::Psk
        } else if keys & 0x400 != 0 {
            Self::Sae
        } else if keys & 0x200 != 0 || (keys == 0 && flags & 1 != 0) {
            Self::Foreign
        } else {
            Self::Open
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Wifi {
    pub ssid: String,
    /// Percent.
    pub strength: u8,
    pub guard: Guard,
    pub path: String,
    pub active: bool,
    /// A connection for it is saved.
    pub known: bool,
    /// The device is on its way to it.
    pub connecting: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Network {
    pub wired: bool,
    pub wifi_enabled: bool,
    pub wifi: Option<Wifi>,
    /// What the wireless card sees.
    pub around: Vec<Wifi>,
    pub has_wifi: bool,
    /// The wireless device.
    pub device: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Device {
    pub path: String,
    pub name: String,
    pub icon: String,
    pub connected: bool,
    pub paired: bool,
    pub battery: Option<u8>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Bluetooth {
    pub adapter: String,
    pub enabled: bool,
    pub discovering: bool,
    pub devices: Vec<Device>,
}

/// The state of the machine that the bar, the status line and the panels show.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct System {
    pub battery: Option<Battery>,
    pub on_battery: bool,
    pub profile: String,
    pub profiles: Vec<String>,
    pub network: Network,
    pub bluetooth: Option<Bluetooth>,
}

impl System {
    pub fn charging(&self) -> bool {
        self.battery.is_some() && !self.on_battery
    }

    pub fn battery_low(&self) -> bool {
        self.battery
            .as_ref()
            .is_some_and(|b| !self.charging() && b.percent <= 15)
    }

    /// So little is left that it has to be told all the time.
    pub fn battery_empty(&self) -> bool {
        self.battery
            .as_ref()
            .is_some_and(|b| !self.charging() && b.percent < 5)
    }

    pub fn battery_icon(&self) -> String {
        let percent = self.battery.as_ref().map_or(0, |b| b.percent);
        if self.charging() {
            return "battery_charging_full".into();
        }
        let level = (percent as f32 / 100.0 * 7.99).floor() as u32;
        if level >= 7 {
            "battery_full".into()
        } else {
            format!("battery_{level}_bar")
        }
    }

    pub fn network_icon(&self) -> &'static str {
        let n = &self.network;
        if n.wired {
            return "lan";
        }
        match &n.wifi {
            None if n.wifi_enabled => "signal_wifi_off",
            None => "wifi_off",
            Some(w) if w.strength > 66 => "wifi",
            Some(w) if w.strength > 33 => "wifi_2_bar",
            Some(_) => "wifi_1_bar",
        }
    }

    pub fn network_name(&self) -> String {
        if self.network.wired {
            return "Wired".into();
        }
        self.network
            .wifi
            .as_ref()
            .map(|w| w.ssid.clone())
            .unwrap_or_default()
    }

    pub fn bluetooth_icon(&self) -> &'static str {
        match &self.bluetooth {
            Some(b) if !b.enabled => "bluetooth_disabled",
            Some(b) if b.devices.iter().any(|d| d.connected) => "bluetooth_connected",
            Some(_) => "bluetooth",
            None => "bluetooth_disabled",
        }
    }
}

const UPOWER: &str = "org.freedesktop.UPower";
const PROFILES: &str = "net.hadess.PowerProfiles";
pub const NM: &str = "org.freedesktop.NetworkManager";
pub const NM_ROOT: &str = "/org/freedesktop/NetworkManager";
const BLUEZ: &str = "org.bluez";

async fn battery(conn: &Connection) -> (Option<Battery>, bool) {
    let on_battery = all(conn, UPOWER, "/org/freedesktop/UPower", UPOWER)
        .await
        .ok()
        .and_then(|p| get::<bool>(&p, "OnBattery"))
        .unwrap_or(false);
    let Ok(p) = all(
        conn,
        UPOWER,
        "/org/freedesktop/UPower/devices/DisplayDevice",
        "org.freedesktop.UPower.Device",
    )
    .await
    else {
        return (None, false);
    };
    // Type 2 is a battery of the laptop.
    let laptop = get::<u32>(&p, "Type") == Some(2) && get::<bool>(&p, "IsPresent").unwrap_or(false);
    if !laptop {
        return (None, false);
    }
    let state = get::<u32>(&p, "State").unwrap_or(0);
    (
        Some(Battery {
            percent: get::<f64>(&p, "Percentage").unwrap_or(0.0).round() as u32,
            charging: matches!(state, 1 | 4),
            to_empty: get::<i64>(&p, "TimeToEmpty").unwrap_or(0),
            to_full: get::<i64>(&p, "TimeToFull").unwrap_or(0),
            rate: get::<f64>(&p, "EnergyRate").unwrap_or(0.0),
            energy: get::<f64>(&p, "Energy").unwrap_or(0.0),
            capacity: get::<f64>(&p, "EnergyFull").unwrap_or(0.0),
        }),
        on_battery,
    )
}

async fn profiles(conn: &Connection) -> (String, Vec<String>) {
    let Ok(p) = all(conn, PROFILES, "/net/hadess/PowerProfiles", PROFILES).await else {
        return (String::new(), Vec::new());
    };
    let names = p
        .get("Profiles")
        .and_then(|v| v.try_clone().ok())
        .and_then(|v| Vec::<HashMap<String, OwnedValue>>::try_from(v).ok())
        .unwrap_or_default()
        .iter()
        .filter_map(|m| get::<String>(m, "Profile"))
        .collect();
    (text(&p, "ActiveProfile"), names)
}

async fn access_point(conn: &Connection, path: &str, active: Option<&str>) -> Option<Wifi> {
    let p = all(conn, NM, path, "org.freedesktop.NetworkManager.AccessPoint")
        .await
        .ok()?;
    let ssid = get::<Vec<u8>>(&p, "Ssid").unwrap_or_default();
    Some(Wifi {
        ssid: String::from_utf8_lossy(&ssid).into_owned(),
        strength: get::<u8>(&p, "Strength").unwrap_or(0),
        guard: Guard::of(
            get::<u32>(&p, "Flags").unwrap_or(0),
            get::<u32>(&p, "WpaFlags").unwrap_or(0),
            get::<u32>(&p, "RsnFlags").unwrap_or(0),
        ),
        path: path.to_owned(),
        active: active == Some(path),
        known: false,
        connecting: false,
    })
}

async fn network(conn: &Connection) -> Network {
    let mut network = Network::default();
    let Ok(root) = all(conn, NM, "/org/freedesktop/NetworkManager", NM).await else {
        return network;
    };
    network.wifi_enabled = get::<bool>(&root, "WirelessEnabled").unwrap_or(false);
    let devices: Vec<zbus::OwnedObjectPath> = conn
        .call_method(
            Some(NM),
            "/org/freedesktop/NetworkManager",
            Some(NM),
            "GetDevices",
            &(),
        )
        .await
        .ok()
        .and_then(|r| r.body().deserialize().ok())
        .unwrap_or_default();
    for device in devices {
        let Ok(d) = all(conn, NM, device.as_str(), "org.freedesktop.NetworkManager.Device").await
        else {
            continue;
        };
        // 100 is activated.
        let up = get::<u32>(&d, "State") == Some(100);
        match get::<u32>(&d, "DeviceType") {
            Some(1) if up => network.wired = true,
            Some(2) => {
                network.has_wifi = true;
                let Ok(w) = all(
                    conn,
                    NM,
                    device.as_str(),
                    "org.freedesktop.NetworkManager.Device.Wireless",
                )
                .await
                else {
                    continue;
                };
                network.device = device.to_string();
                let state = get::<u32>(&d, "State").unwrap_or(0);
                let connecting = (40..100).contains(&state);
                let known = saved_of(conn, &d).await;
                let active = path(&w, "ActiveAccessPoint");
                let points: Vec<zbus::OwnedObjectPath> =
                    get(&w, "AccessPoints").unwrap_or_default();
                // All at once: in a town there are dozens.
                let found = join_all(points.iter().map(|p| access_point(conn, p.as_str(), active.as_deref()))).await;
                let found = found.into_iter().flatten().map(|mut wifi| {
                    wifi.known = known.iter().any(|(_, ssid)| *ssid == wifi.ssid);
                    wifi.connecting = wifi.active && connecting;
                    wifi.active &= up;
                    wifi
                });
                network.around = gather(found);
                network.wifi = network.around.iter().find(|w| w.active).cloned();
            }
            _ => {}
        }
    }
    network
}

/// One row for every name: the one in use, or else the strongest. The order only follows the
/// bars, so that the rows do not jump under the hand with every scan.
fn gather(points: impl Iterator<Item = Wifi>) -> Vec<Wifi> {
    let mut around: Vec<Wifi> = Vec::new();
    let rank = |w: &Wifi| (w.active, w.connecting, w.strength);
    for wifi in points.filter(|w| !w.ssid.is_empty()) {
        match around.iter_mut().find(|w| w.ssid == wifi.ssid) {
            Some(other) if rank(&wifi) > rank(other) => *other = wifi,
            Some(_) => {}
            None => around.push(wifi),
        }
    }
    let bars = |w: &Wifi| match w.strength {
        67.. => 2,
        34.. => 1,
        _ => 0,
    };
    around.sort_by(|a, b| {
        (b.active, b.known, bars(b))
            .cmp(&(a.active, a.known, bars(a)))
            .then_with(|| a.ssid.cmp(&b.ssid))
    });
    around
}

/// The wireless device and what it sees now.
pub async fn access_points(conn: &Connection) -> Result<Option<(String, Vec<Wifi>)>> {
    let Some(device) = super::wifi::device(conn).await? else {
        return Ok(None);
    };
    let w = all(conn, NM, &device, "org.freedesktop.NetworkManager.Device.Wireless").await?;
    let points: Vec<zbus::OwnedObjectPath> = get(&w, "AccessPoints").unwrap_or_default();
    let found = join_all(points.iter().map(|p| access_point(conn, p.as_str(), None))).await;
    Ok(Some((device, found.into_iter().flatten().collect())))
}

/// The saved connections the device could use now, with the names of their networks.
pub async fn saved(conn: &Connection, device: &str) -> Vec<(String, String)> {
    match all(conn, NM, device, "org.freedesktop.NetworkManager.Device").await {
        Ok(d) => saved_of(conn, &d).await,
        Err(_) => Vec::new(),
    }
}

async fn saved_of(conn: &Connection, device: &Properties) -> Vec<(String, String)> {
    let available: Vec<zbus::OwnedObjectPath> =
        get(device, "AvailableConnections").unwrap_or_default();
    let mut names = Vec::new();
    for connection in available {
        let settings: Option<HashMap<String, HashMap<String, OwnedValue>>> = conn
            .call_method(
                Some(NM),
                connection.as_str(),
                Some("org.freedesktop.NetworkManager.Settings.Connection"),
                "GetSettings",
                &(),
            )
            .await
            .ok()
            .and_then(|r| r.body().deserialize().ok());
        if let Some(ssid) = settings
            .as_ref()
            .and_then(|s| s.get("802-11-wireless"))
            .and_then(|w| get::<Vec<u8>>(w, "ssid"))
        {
            names.push((connection.to_string(), String::from_utf8_lossy(&ssid).into_owned()));
        }
    }
    names
}

/// Something the user asked of the network or of bluetooth.
#[derive(Clone)]
pub enum Action {
    WifiEnabled(bool),
    Disconnect(String),
    Scan(String),
    Powered(String, bool),
    Discover(String, bool),
    Device(String, bool),
}

impl std::fmt::Debug for Action {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Action::WifiEnabled(on) => write!(f, "WifiEnabled({on})"),
            Action::Disconnect(d) => write!(f, "Disconnect({d})"),
            Action::Scan(d) => write!(f, "Scan({d})"),
            Action::Powered(a, on) => write!(f, "Powered({a}, {on})"),
            Action::Discover(a, on) => write!(f, "Discover({a}, {on})"),
            Action::Device(d, on) => write!(f, "Device({d}, {on})"),
        }
    }
}

pub fn act(runtime: &tokio::runtime::Handle, action: Action) {
    use zbus::Variant as Value;
    log::debug!("{action:?}");
    runtime.spawn(async move {
        let result: Result<()> = async {
            // One connection for all of them: a search of bluetooth lasts while it lives.
            static BUS: tokio::sync::OnceCell<Connection> = tokio::sync::OnceCell::const_new();
            let conn = BUS.get_or_try_init(Connection::system).await?;
            let root = "/org/freedesktop/NetworkManager";
            match &action {
                Action::WifiEnabled(on) => {
                    super::dbus::set(conn, NM, root, NM, "WirelessEnabled", Value::from(*on))
                        .await?;
                }
                Action::Disconnect(device) => {
                    conn.call_method(
                        Some(NM),
                        device.as_str(),
                        Some("org.freedesktop.NetworkManager.Device"),
                        "Disconnect",
                        &(),
                    )
                    .await?;
                }
                Action::Scan(device) => {
                    let options: HashMap<&str, Value> = HashMap::new();
                    conn.call_method(
                        Some(NM),
                        device.as_str(),
                        Some("org.freedesktop.NetworkManager.Device.Wireless"),
                        "RequestScan",
                        &(options,),
                    )
                    .await?;
                }
                Action::Powered(adapter, on) => {
                    super::dbus::set(
                        conn,
                        BLUEZ,
                        adapter,
                        "org.bluez.Adapter1",
                        "Powered",
                        Value::from(*on),
                    )
                    .await?;
                }
                Action::Discover(adapter, on) => {
                    conn.call_method(
                        Some(BLUEZ),
                        adapter.as_str(),
                        Some("org.bluez.Adapter1"),
                        if *on { "StartDiscovery" } else { "StopDiscovery" },
                        &(),
                    )
                    .await?;
                }
                Action::Device(device, on) => {
                    conn.call_method(
                        Some(BLUEZ),
                        device.as_str(),
                        Some("org.bluez.Device1"),
                        if *on { "Connect" } else { "Disconnect" },
                        &(),
                    )
                    .await?;
                }
            }
            Ok(())
        }
        .await;
        if let Err(error) = result {
            log::warn!("{action:?} failed: {error:#}");
        }
    });
}

async fn bluetooth(conn: &Connection) -> Option<Bluetooth> {
    let reply = conn
        .call_method(
            Some(BLUEZ),
            "/",
            Some("org.freedesktop.DBus.ObjectManager"),
            "GetManagedObjects",
            &(),
        )
        .await
        .ok()?;
    let objects: HashMap<zbus::OwnedObjectPath, HashMap<String, Properties>> =
        reply.body().deserialize().ok()?;
    let mut paths: Vec<_> = objects.keys().cloned().collect();
    paths.sort_by(|a, b| a.as_str().cmp(b.as_str()));
    let mut result: Option<Bluetooth> = None;
    for path in &paths {
        let interfaces = &objects[path];
        if let Some(a) = interfaces.get("org.bluez.Adapter1")
            && result.is_none()
        {
            result = Some(Bluetooth {
                adapter: path.to_string(),
                enabled: get::<bool>(a, "Powered").unwrap_or(false),
                discovering: get::<bool>(a, "Discovering").unwrap_or(false),
                devices: Vec::new(),
            });
        }
    }
    let bluetooth = result.as_mut()?;
    for path in &paths {
        let interfaces = &objects[path];
        let Some(d) = interfaces.get("org.bluez.Device1") else {
            continue;
        };
        let name = get::<String>(d, "Alias")
            .or_else(|| get::<String>(d, "Name"))
            .unwrap_or_default();
        let paired = get::<bool>(d, "Paired").unwrap_or(false);
        let connected = get::<bool>(d, "Connected").unwrap_or(false);
        // Nameless strangers are not worth a row.
        if name.is_empty() || (!paired && !connected && get::<i16>(d, "RSSI").is_none()) {
            continue;
        }
        bluetooth.devices.push(Device {
            path: path.to_string(),
            name,
            icon: text(d, "Icon"),
            connected,
            paired,
            battery: interfaces
                .get("org.bluez.Battery1")
                .and_then(|b| get::<u8>(b, "Percentage")),
        });
    }
    bluetooth
        .devices
        .sort_by(|a, b| b.connected.cmp(&a.connected).then(b.paired.cmp(&a.paired)));
    result
}

/// Refreshes one part whenever its service says something; `merge` puts it into the whole.
async fn follow<T, F, Fut>(
    sender: &str,
    read: F,
    merge: impl Fn(T) + Send,
) where
    F: Fn() -> Fut,
    Fut: Future<Output = T>,
{
    // It listens before it reads, so nothing falls in between.
    let Ok(mut changes) = Changes::of(sender).await else {
        merge(read().await);
        return;
    };
    merge(read().await);
    while changes.next().await {
        merge(read().await);
    }
}

/// Watches the system bus and sends the whole state after every change.
pub fn spawn(runtime: &tokio::runtime::Handle, send: impl Fn(System) + Send + Sync + 'static) {
    let send = Arc::new(send);
    chili_services::keep::task(runtime, "system", move || {
        let send = send.clone();
        async move {
            let conn = match Connection::system().await {
                Ok(conn) => conn,
                Err(error) => {
                    log::warn!("no system bus: {error:#}");
                    return;
                }
            };
            let state = Arc::new(std::sync::Mutex::new(System::default()));
            let publish = {
                let state = state.clone();
                let send = send.clone();
                move |change: &dyn Fn(&mut System)| {
                    let snapshot = {
                        let mut s = state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                        let before = s.clone();
                        change(&mut s);
                        (*s != before).then(|| s.clone())
                    };
                    if let Some(snapshot) = snapshot {
                        send(snapshot);
                    }
                }
            };
            let p1 = publish.clone();
            let p2 = publish.clone();
            let p3 = publish.clone();
            let p4 = publish;
            tokio::join!(
                follow(UPOWER, || battery(&conn), move |(b, on)| p1(&|s| {
                    s.battery = b.clone();
                    s.on_battery = on;
                })),
                follow(PROFILES, || profiles(&conn), move |(p, all)| p2(&|s| {
                    s.profile = p.clone();
                    s.profiles = all.clone();
                })),
                follow(NM, || network(&conn), move |n| p3(&|s| s.network = n.clone())),
                follow(BLUEZ, || bluetooth(&conn), move |b| p4(&|s| s.bluetooth = b.clone())),
            );
        }
    });
}

/// Asks the power daemon for another profile.
pub fn set_profile(runtime: &tokio::runtime::Handle, profile: String) {
    runtime.spawn(async move {
        let result: Result<()> = async {
            let conn = Connection::system().await?;
            super::dbus::set(
                &conn,
                PROFILES,
                "/net/hadess/PowerProfiles",
                PROFILES,
                "ActiveProfile",
                zbus::Variant::from(profile.as_str()),
            )
            .await
        }
        .await;
        if let Err(error) = result {
            log::warn!("power profile: {error:#}");
        }
    });
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_network_with_many_points_is_one_row_with_the_best_of_them() {
        let point = |ssid: &str, strength, active| Wifi { ssid: ssid.into(), strength, active, ..Wifi::default() };
        let around = gather([point("b", 40, false), point("a", 20, false), point("b", 30, true), point("a", 90, false), point("", 99, false)].into_iter());
        let seen: Vec<_> = around.iter().map(|w| (w.ssid.as_str(), w.strength, w.active)).collect();
        assert_eq!(seen, [("b", 30, true), ("a", 90, false)]);
    }

    #[test]
    fn the_guard_of_a_network_is_read_from_its_flags() {
        assert_eq!(Guard::of(0, 0, 0), Guard::Open);
        assert_eq!(Guard::of(1, 0, 392), Guard::Psk);
        assert_eq!(Guard::of(1, 0, 1416), Guard::Psk);
        assert_eq!(Guard::of(1, 0, 1160), Guard::Sae);
        assert_eq!(Guard::of(1, 0, 0x288), Guard::Foreign);
        assert_eq!(Guard::of(1, 0, 0), Guard::Foreign);
    }

    #[test]
    fn the_alarm_is_only_for_an_empty_battery_without_the_charger() {
        let system = |percent, on_battery| System { battery: Some(Battery { percent, ..Battery::default() }), on_battery, ..System::default() };
        assert!(system(4, true).battery_empty());
        assert!(!system(5, true).battery_empty());
        assert!(!system(4, false).battery_empty());
        assert!(!System::default().battery_empty());
    }
}
