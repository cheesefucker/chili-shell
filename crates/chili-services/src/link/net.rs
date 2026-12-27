//! The computers of the network. Tailscale tells who they are, hides what they say, and lets only
//! those of the same account in.

use std::{collections::BTreeMap, net::IpAddr, process::Stdio, time::Duration};

use anyhow::{Context, Result, bail};
use serde::Deserialize;
use tokio::{process::Command, time::timeout};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    /// It stays when the name changes.
    pub id: String,
    pub name: String,
    pub address: IpAddr,
    pub near: bool,
    pub phone: bool,
}

/// This computer, and the others that belong to the same person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Survey {
    pub me: Node,
    pub others: Vec<Node>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Status {
    backend_state: String,
    #[serde(rename = "Self")]
    me: Option<Peer>,
    #[serde(default)]
    peer: Option<BTreeMap<String, Peer>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Peer {
    #[serde(rename = "ID")]
    id: String,
    host_name: String,
    #[serde(rename = "DNSName", default)]
    dns_name: String,
    #[serde(rename = "OS", default)]
    os: String,
    #[serde(rename = "UserID")]
    user: u64,
    #[serde(rename = "TailscaleIPs", default)]
    addresses: Option<Vec<IpAddr>>,
    #[serde(default)]
    tags: Option<Vec<String>>,
    #[serde(default)]
    online: bool,
}

impl Peer {
    fn node(self) -> Option<Node> {
        let addresses = self.addresses.unwrap_or_default();
        let address = addresses.iter().find(|a| a.is_ipv4()).or(addresses.first()).copied()?;
        let short = self.dns_name.split('.').next().unwrap_or_default();
        let name = if short.is_empty() { self.host_name } else { short.to_owned() };
        Some(Node { id: self.id, name, address, near: self.online, phone: self.os == "android" })
    }
}

fn read(status: &str) -> Result<Survey> {
    let status: Status = serde_json::from_str(status).context("tailscale tells something else")?;
    if status.backend_state != "Running" {
        bail!("Tailscale is not connected");
    }
    let me = status.me.context("Tailscale is not connected")?;
    let user = me.user;
    let others = status
        .peer
        .unwrap_or_default()
        .into_values()
        // A tagged computer belongs to nobody, and those of other people may be shared here.
        .filter(|p| p.user == user && matches!(p.os.as_str(), "linux" | "android") && p.tags.as_ref().is_none_or(Vec::is_empty))
        .filter_map(Peer::node)
        .collect();
    Ok(Survey { me: me.node().context("this computer has no address in Tailscale")?, others })
}

/// Two copies on one computer, to try them without a network: `CHILI_LINK_TEST=a=127.0.0.2,b=127.0.0.3`,
/// and the first one is this.
#[cfg(debug_assertions)]
fn pretended() -> Option<Survey> {
    let all = std::env::var("CHILI_LINK_TEST").ok()?;
    let mut nodes = all.split(',').filter_map(|one| {
        let (name, address) = one.split_once('=')?;
        Some(Node { id: format!("test-{name}"), name: name.into(), address: address.parse().ok()?, near: true, phone: name.starts_with("phone") })
    });
    Some(Survey { me: nodes.next()?, others: nodes.collect() })
}

pub async fn survey() -> Result<Survey> {
    #[cfg(debug_assertions)]
    if let Some(survey) = pretended() {
        return Ok(survey);
    }
    let asked = Command::new("tailscale").args(["status", "--json"]).stdin(Stdio::null()).kill_on_drop(true).output();
    let output = match timeout(Duration::from_secs(8), asked).await.context("Tailscale does not answer")? {
        Ok(output) => output,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => bail!("Tailscale is not installed"),
        Err(error) => return Err(error).context("tailscale"),
    };
    if !output.status.success() {
        bail!("Tailscale is not running");
    }
    read(&String::from_utf8_lossy(&output.stdout))
}

#[cfg(test)]
mod tests {
    use super::*;

    const STATUS: &str = r#"{"BackendState":"Running",
        "Self":{"ID":"a","HostName":"x","DNSName":"laptop.some.ts.net.","OS":"linux","UserID":1,"TailscaleIPs":["100.64.0.1","fd7a::1"],"Online":true},
        "Peer":{
            "k1":{"ID":"b","HostName":"pc","DNSName":"pc.some.ts.net.","OS":"linux","UserID":1,"TailscaleIPs":["fd7a::2","100.64.0.2"],"Online":true},
            "k2":{"ID":"c","HostName":"phone","DNSName":"","OS":"android","UserID":1,"TailscaleIPs":["100.64.0.3"],"Online":true},
            "k6":{"ID":"g","HostName":"tv","DNSName":"","OS":"tvOS","UserID":1,"TailscaleIPs":["100.64.0.6"],"Online":true},
            "k3":{"ID":"d","HostName":"guest","DNSName":"","OS":"linux","UserID":2,"TailscaleIPs":["100.64.0.4"],"Online":true},
            "k4":{"ID":"e","HostName":"server","DNSName":"","OS":"linux","UserID":1,"Tags":["tag:ci"],"TailscaleIPs":["100.64.0.5"],"Online":true},
            "k5":{"ID":"f","HostName":"new","DNSName":"","OS":"linux","UserID":1,"TailscaleIPs":null,"Online":false}}}"#;

    #[test]
    fn only_own_devices_are_seen() {
        let survey = read(STATUS).unwrap();
        assert_eq!((survey.me.id.as_str(), survey.me.name.as_str()), ("a", "laptop"));
        let names: Vec<_> = survey.others.iter().map(|n| (n.name.as_str(), n.address.to_string(), n.phone)).collect();
        assert_eq!(names, [("pc", "100.64.0.2".to_owned(), false), ("phone", "100.64.0.3".to_owned(), true)]);
        assert!(read(&STATUS.replace("Running", "Stopped")).is_err());
    }
}
