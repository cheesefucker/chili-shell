use std::{collections::HashMap, time::Duration};

use anyhow::Result;
use futures_util::StreamExt;
use zbus::{
    Connection, MatchRule, MessageStream,
    message::Type,
    OwnedObjectPath, OwnedVariant as OwnedValue,
};

pub type Properties = HashMap<String, OwnedValue>;

/// All properties of an interface of an object.
pub async fn all(conn: &Connection, dest: &str, path: &str, iface: &str) -> Result<Properties> {
    let reply = conn
        .call_method(
            Some(dest),
            path,
            Some("org.freedesktop.DBus.Properties"),
            "GetAll",
            &(iface,),
        )
        .await?;
    Ok(reply.body().deserialize()?)
}

pub async fn set(
    conn: &Connection,
    dest: &str,
    path: &str,
    iface: &str,
    name: &str,
    value: zbus::Variant<'_>,
) -> Result<()> {
    conn.call_method(
        Some(dest),
        path,
        Some("org.freedesktop.DBus.Properties"),
        "Set",
        &(iface, name, value),
    )
    .await?;
    Ok(())
}

pub fn get<T: TryFrom<OwnedValue>>(props: &Properties, key: &str) -> Option<T> {
    props.get(key).and_then(|v| v.try_clone().ok()).and_then(|v| T::try_from(v).ok())
}

pub fn text(props: &Properties, key: &str) -> String {
    get::<String>(props, key).unwrap_or_default()
}

pub fn path(props: &Properties, key: &str) -> Option<String> {
    get::<OwnedObjectPath>(props, key)
        .map(|p| p.to_string())
        .filter(|p| p != "/")
}

/// Waits for any signal of a service, then for the quiet after it; returns false when the
/// bus is gone. A minute without signals counts as one, to catch what was missed.
pub struct Changes {
    stream: MessageStream,
}

impl Changes {
    /// With a connection of its own: signals that nobody takes yet fill the queue, and then the
    /// answers on the same connection do not come either.
    pub async fn of(sender: &str) -> Result<Self> {
        let conn = Connection::system().await?;
        let rule = MatchRule::builder()
            .msg_type(Type::Signal)
            .sender(sender.to_owned())
            .build()?;
        Ok(Self {
            stream: MessageStream::for_match_rule(rule, &conn, None).await?,
        })
    }

    pub async fn next(&mut self) -> bool {
        match tokio::time::timeout(Duration::from_secs(60), self.stream.next()).await {
            Ok(None) => return false,
            Ok(Some(_)) | Err(_) => {}
        }
        // Many signals come at once: they are read as one change, but not forever.
        let _ = tokio::time::timeout(Duration::from_millis(400), async {
            while let Ok(Some(_)) =
                tokio::time::timeout(Duration::from_millis(80), self.stream.next()).await
            {}
        })
        .await;
        true
    }
}
