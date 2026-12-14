#[cfg(target_os = "macos")]
pub fn desktop_launch() -> bool {
    std::env::current_exe()
        .ok()
        .and_then(|exe| Some(exe.parent()?.ends_with("Contents/MacOS")))
        .unwrap_or(false)
}

#[cfg(target_os = "macos")]
pub fn run() -> anyhow::Result<()> {
    extern "C" {
        fn run_menu_bar(pick: extern "C" fn());
    }
    extern "C" fn pick() {
        use crate::{
            draw::Preview,
            format::Format,
            picker::{Picker, Selection},
        };
        let result =
            Preview::new(crate::DEFAULT_PREVIEW_SIZE, crate::DEFAULT_SCALE).and_then(|preview| {
                Picker::desktop().run(
                    preview,
                    &Format::LowercaseHex(crate::format::HexCompaction::Full),
                    Some(Selection::Clipboard),
                    true,
                    std::io::sink(),
                )
            });
        if let Err(err) = result {
            eprintln!("error: {:#}", err);
        }
    }
    unsafe { run_menu_bar(pick) };
    Ok(())
}

#[cfg(windows)]
#[path = "windows_tray.rs"]
mod windows;
#[cfg(windows)]
pub use self::windows::{desktop_launch, run};

#[cfg(all(unix, not(target_os = "macos")))]
#[path = "linux_tray.rs"]
mod linux;
#[cfg(all(unix, not(target_os = "macos")))]
pub use self::linux::run;

#[cfg(all(unix, not(target_os = "macos")))]
pub fn desktop_launch() -> bool {
    false
}

// Keep the picker event loop and X11 clipboard fork out of the tray process.
#[cfg(not(target_os = "macos"))]
fn start_pick() {
    use std::process::Command;
    use std::sync::atomic::{AtomicBool, Ordering};
    static BUSY: AtomicBool = AtomicBool::new(false);
    if BUSY.swap(true, Ordering::AcqRel) {
        return;
    }
    let worker = std::thread::Builder::new().spawn(|| {
        let result = std::env::current_exe().and_then(|exe| {
            let mut command = Command::new(exe);
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                command.creation_flags(0x08000000); // CREATE_NO_WINDOW
            }
            command
                .env_remove("XCOLOR_FOREGROUND")
                .arg("-clipboard")
                .status()
        });
        BUSY.store(false, Ordering::Release);
        if let Err(error) = result {
            eprintln!("Could not start UColor picker: {}", error);
        }
    });
    if let Err(error) = worker {
        BUSY.store(false, Ordering::Release);
        eprintln!("Could not start UColor picker: {}", error);
    }
}
