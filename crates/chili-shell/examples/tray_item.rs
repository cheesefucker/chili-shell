//! A tray item with a small menu, to try the tray of the shell: `tray_item SECONDS`.

use std::{collections::HashMap, time::Duration};

use zbus::{
    Connection,
    zvariant::{OwnedValue, Value},
};

struct Item;

#[zbus::interface(name = "org.kde.StatusNotifierItem")]
impl Item {
    #[zbus(property)]
    fn id(&self) -> &str {
        "chili-test"
    }
    #[zbus(property)]
    fn title(&self) -> &str {
        "Chili test"
    }
    #[zbus(property)]
    fn category(&self) -> &str {
        "ApplicationStatus"
    }
    #[zbus(property)]
    fn status(&self) -> &str {
        "Active"
    }
    #[zbus(property)]
    fn icon_name(&self) -> &str {
        "firefox"
    }
    #[zbus(property)]
    fn item_is_menu(&self) -> bool {
        false
    }
    #[zbus(property)]
    fn menu(&self) -> zbus::zvariant::OwnedObjectPath {
        zbus::zvariant::OwnedObjectPath::try_from("/Menu").unwrap()
    }
    fn activate(&self, x: i32, y: i32) {
        println!("activate {x} {y}");
    }
    fn secondary_activate(&self, x: i32, y: i32) {
        println!("secondary {x} {y}");
    }
}

struct Menu;

type Node = (i32, HashMap<String, OwnedValue>, Vec<OwnedValue>);

fn node(id: i32, props: &[(&str, Value<'_>)], children: Vec<OwnedValue>) -> Node {
    (
        id,
        props.iter().map(|(k, v)| (k.to_string(), v.try_to_owned().unwrap())).collect(),
        children,
    )
}

fn boxed(n: Node) -> OwnedValue {
    Value::from(zbus::zvariant::StructureBuilder::new().add_field(n.0).add_field(n.1).add_field(n.2).build().unwrap())
        .try_to_owned()
        .unwrap()
}

#[zbus::interface(name = "com.canonical.dbusmenu")]
impl Menu {
    fn get_layout(&self, _parent: i32, _depth: i32, _props: Vec<String>) -> (u32, Node) {
        let open = node(1, &[("label", Value::from("_Open window"))], vec![]);
        let check = node(2, &[("label", Value::from("Notify")), ("toggle-type", Value::from("checkmark")), ("toggle-state", Value::from(1i32))], vec![]);
        let line = node(3, &[("type", Value::from("separator"))], vec![]);
        let inner = node(5, &[("label", Value::from("Deeper"))], vec![]);
        let more = node(4, &[("label", Value::from("More")), ("children-display", Value::from("submenu"))], vec![boxed(inner)]);
        let quit = node(6, &[("label", Value::from("Quit")), ("enabled", Value::from(false))], vec![]);
        let root = node(0, &[("children-display", Value::from("submenu"))], vec![boxed(open), boxed(check), boxed(line), boxed(more), boxed(quit)]);
        (1, root)
    }
    fn event(&self, id: i32, kind: String, _data: OwnedValue, _time: u32) {
        println!("event {id} {kind}");
    }
    fn about_to_show(&self, _id: i32) -> bool {
        false
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> zbus::Result<()> {
    let seconds: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(10);
    let conn = Connection::session().await?;
    conn.object_server().at("/StatusNotifierItem", Item).await?;
    conn.object_server().at("/Menu", Menu).await?;
    let name = format!("org.kde.StatusNotifierItem-{}-1", std::process::id());
    conn.request_name(name.as_str()).await?;
    conn.call_method(
        Some("org.kde.StatusNotifierWatcher"),
        "/StatusNotifierWatcher",
        Some("org.kde.StatusNotifierWatcher"),
        "RegisterStatusNotifierItem",
        &(name.as_str(),),
    )
    .await?;
    println!("registered {name}");
    tokio::time::sleep(Duration::from_secs(seconds)).await;
    Ok(())
}
