use crate::picker::Selection;
use anyhow::{anyhow, Context, Result};
use nix::unistd::{self, fork, ForkResult};
use std::fs;
use std::io;
use std::os::unix::io::AsRawFd;
use xcb::base as xbase;
use xcb::base::Connection;
use xcb::xproto;

use crate::atoms;

fn into_daemon() -> Result<ForkResult> {
    match unsafe { fork() }? {
        parent @ ForkResult::Parent { .. } => Ok(parent),
        child @ ForkResult::Child => {
            unistd::setsid()?;
            std::env::set_current_dir("/")?;
            let dev_null = fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open("/dev/null")?;
            for fd in &[
                io::stdin().as_raw_fd(),
                io::stdout().as_raw_fd(),
                io::stderr().as_raw_fd(),
            ] {
                unistd::dup2(dev_null.as_raw_fd(), *fd)?;
            }
            Ok(child)
        }
    }
}

impl Selection {
    fn to_atom(&self, conn: &Connection) -> Result<xproto::Atom> {
        Ok(match *self {
            Selection::Primary => atoms::get(conn, "PRIMARY")?,
            Selection::Secondary => atoms::get(conn, "SECONDARY")?,
            Selection::Clipboard => atoms::get(conn, "CLIPBOARD")?,
        })
    }
}

// The selection daemon presented here is not a perfect implementation of the
// ICCCM recommendation. Currently, it does not support large transfers and does
// not verify that the requestor has received the data by monitoring for atom
// deletion. Additionally, we do not support MULTIPLE and TIMESTAMP targets even
// though those are required by the spec. However, this implements just enough
// of the spec to work well enough in practice as color codes do not tend to be
// that large. However, this assumption could of course fail with custom
// templates.

pub fn copy(selection: Selection, string: &str) -> Result<()> {
    let (connection, index) =
        Connection::connect(None).context("Cannot connect to the X11 clipboard")?;
    let conn = &connection;
    let root = conn
        .get_setup()
        .roots()
        .nth(index as usize)
        .ok_or_else(|| anyhow!("Could not find X11 screen"))?
        .root();
    let selection = selection.to_atom(conn)?;
    let utf8_string = atoms::get(conn, "UTF8_STRING")?;
    let targets = atoms::get(conn, "TARGETS")?;

    let window = conn.generate_id();

    xproto::create_window_checked(
        conn,
        0,      // Depth
        window, // Window
        root,   // Parent
        0,
        0,
        1,
        1,                                      // Size
        0,                                      // Border
        xproto::WINDOW_CLASS_INPUT_ONLY as u16, // Class
        xbase::COPY_FROM_PARENT,                // Visual
        &[],
    )
    .request_check()?;

    // It would be better to use a real timestamp
    xproto::set_selection_owner_checked(conn, window, selection, xbase::CURRENT_TIME)
        .request_check()?;

    if xproto::get_selection_owner(conn, selection)
        .get_reply()?
        .owner()
        != window
    {
        return Err(anyhow!("Could not take selection ownership"));
    }

    // Report ownership failures to the caller before detaching the selection owner.
    if std::env::var_os("XCOLOR_FOREGROUND").is_none()
        && matches!(into_daemon()?, ForkResult::Parent { .. })
    {
        // The daemon now owns the socket. Do not disconnect it from the parent.
        std::mem::forget(connection);
        return Ok(());
    }

    loop {
        let event = conn.wait_for_event();
        if let Some(event) = event {
            match event.response_type() {
                xproto::SELECTION_REQUEST => {
                    let event: &xproto::SelectionRequestEvent =
                        unsafe { xbase::cast_event(&event) };

                    // We should check the event timestamp

                    let target = event.target();
                    let property = if target == utf8_string {
                        xproto::change_property(
                            conn,
                            xproto::PROP_MODE_REPLACE as u8,
                            event.requestor(),
                            event.property(),
                            target,
                            8,
                            string.as_bytes(),
                        )
                        .request_check()?;
                        event.property()
                    } else if target == targets {
                        xproto::change_property(
                            conn,
                            xproto::PROP_MODE_REPLACE as u8,
                            event.requestor(),
                            event.property(),
                            xproto::ATOM_ATOM,
                            32,
                            &[targets, utf8_string],
                        )
                        .request_check()?;
                        event.property()
                    } else {
                        0
                    };

                    let response = xproto::SelectionNotifyEvent::new(
                        event.time(),
                        event.requestor(),
                        event.selection(),
                        target,
                        property,
                    );
                    xproto::send_event(conn, false, event.requestor(), 0, &response)
                        .request_check()?;
                }
                xproto::SELECTION_CLEAR => {
                    break;
                }
                _ => {}
            }
        } else {
            break;
        }
    }
    Ok(())
}
