//! D-Bus, where the desktop and other programs can be asked for things.

use std::sync::mpsc::channel;
use std::sync::OnceLock;
use std::time::Duration;
use zbus::blocking::connection::Builder;
use zbus::blocking::Connection;
use zbus::export::serde::de::DeserializeOwned;
use zbus::export::serde::Serialize;
use zbus::zvariant::{DynamicType, Type};

/// What is asked without the user takes no longer than this, or something is wrong.
const PATIENCE: Duration = Duration::from_secs(3);

/// None when there is no bus. Then there also are no portals.
pub fn session() -> Option<&'static Connection> {
    static SESSION: OnceLock<Option<Connection>> = OnceLock::new();
    let open = || {
        let bus = Builder::session().and_then(|builder| builder.method_timeout(PATIENCE).build()).inspect_err(|error| super::log("bus", error)).ok()?;
        // Otherwise the portal has to guess which program is asking. Older portals do not have it.
        let about = std::collections::HashMap::<&str, zbus::zvariant::Value>::new();
        let _ = bus.call_method(Some(super::portal::SERVICE), super::portal::ROOT, Some("org.freedesktop.host.portal.Registry"), "Register", &(crate::plain::entries::ID, about));
        Some(bus)
    };
    SESSION.get_or_init(open).as_ref()
}

/// Where one kind of question goes.
#[derive(Clone, Copy)]
pub struct Place<'a> {
    pub service: &'a str,
    pub path: &'a str,
    pub interface: &'a str,
}

/// Asks and takes the answer apart.
pub fn ask<R: DeserializeOwned + Type>(bus: &Connection, place: Place, method: &str, what: &(impl Serialize + DynamicType)) -> zbus::Result<R> {
    let reply = bus.call_method(Some(place.service), place.path, Some(place.interface), method, what)?;
    let body = reply.body();
    body.deserialize()
}

/// Does something that waits for the user on another thread. On the main one everything else goes on until then.
pub fn wait_for_user<T: Send + 'static>(most: Duration, work: impl FnOnce() -> Option<T> + Send + 'static) -> Option<T> {
    let (tell, answer) = channel();
    std::thread::spawn(move || {
        let _ = tell.send(work());
    });
    if super::x::main().is_none() {
        return answer.recv_timeout(most).ok()?;
    }
    // Most of the time it needs no answer and is quick.
    if let Ok(done) = answer.recv_timeout(Duration::from_millis(300)) {
        return done;
    }
    let found = std::cell::RefCell::new(None);
    super::events::wait_for(most, &|| {
        match answer.try_recv() {
            Ok(done) => found.replace(Some(done)),
            Err(std::sync::mpsc::TryRecvError::Disconnected) => found.replace(Some(None)),
            Err(std::sync::mpsc::TryRecvError::Empty) => None,
        };
        found.borrow().is_some()
    });
    found.into_inner()?
}
