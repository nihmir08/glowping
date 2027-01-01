//! The settings of the desktop, which every desktop offers in the same way through its portal.

use zbus::{
    blocking::{Connection, Proxy},
    zvariant::{OwnedValue, Value},
};

const SPACE: &str = "org.freedesktop.appearance";

pub struct Settings(Proxy<'static>);

impl Settings {
    /// Blocks until the portal has been started, which can take a while right after signing in.
    pub fn open() -> zbus::Result<Self> {
        let connection = Connection::session()?;
        Proxy::new(
            &connection,
            "org.freedesktop.portal.Desktop",
            "/org/freedesktop/portal/desktop",
            "org.freedesktop.portal.Settings",
        )
        .map(Self)
    }

    pub fn read(&self, key: &str) -> Option<OwnedValue> {
        // `Read` wraps the value once more than necessary, but old portals know nothing else.
        let value: OwnedValue = self.0.call("Read", &(SPACE, key)).ok()?;
        match &*value {
            Value::Value(inner) => inner.try_to_owned().ok(),
            _ => Some(value),
        }
    }

    /// Calls `changed` with the new value whenever this setting changes. Does not return as long as the portal lives.
    pub fn watch(&self, key: &str, mut changed: impl FnMut(OwnedValue)) -> zbus::Result<()> {
        for signal in self.0.receive_signal_with_args("SettingChanged", &[(0, SPACE), (1, key)])? {
            if let Ok((_, _, value)) = signal.body().deserialize::<(String, String, OwnedValue)>() {
                changed(value);
            }
        }
        Ok(())
    }
}
