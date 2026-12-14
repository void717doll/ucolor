use anyhow::{anyhow, Result};
use lazy_static::*;
use std::collections::hash_map::Entry;
use std::collections::HashMap;
use std::sync::Mutex;
use xcb::xproto;
use xcb::Connection;

lazy_static! {
    static ref ATOM_CACHE: Mutex<HashMap<&'static str, xproto::Atom>> = Mutex::new(HashMap::new());
}

pub fn get(conn: &Connection, name: &'static str) -> Result<xproto::Atom> {
    let mut map = ATOM_CACHE
        .lock()
        .map_err(|_| anyhow!("Failed to access atom cache"))?;
    match map.entry(name) {
        Entry::Occupied(entry) => Ok(*entry.get()),
        Entry::Vacant(entry) => {
            // A fresh X session may have no clipboard atoms yet.
            let interned = xproto::intern_atom(conn, false, name).get_reply()?.atom();
            Ok(*entry.insert(interned))
        }
    }
}
