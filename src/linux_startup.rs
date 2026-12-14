use anyhow::{ensure, Context, Result};
use std::{env, fs, io::Write, path::PathBuf};

fn path() -> Result<PathBuf> {
    let config = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .context("Could not find the user configuration directory")?;
    Ok(config.join("autostart/com.github.void717doll.ucolor.desktop"))
}

pub fn enabled() -> bool {
    path().map_or(false, |file| file.is_file())
}

fn entry(exe: &str) -> Result<String> {
    ensure!(
        !exe.contains(&['\r', '\n'][..]),
        "Invalid path for a desktop entry"
    );
    let mut quoted = String::new();
    for c in exe.chars() {
        match c {
            '%' => quoted.push('%'),
            '\\' | '"' | '$' | '`' => quoted.push('\\'),
            _ => {}
        }
        quoted.push(c);
    }
    let path = quoted.replace('\\', "\\\\");
    Ok(format!("[Desktop Entry]\nType=Application\nName=UColor\nIcon=ucolor\nExec=env UCOLOR_LOGIN=1 \"{}\" --tray\nTerminal=false\n", path))
}

pub fn toggle() -> Result<()> {
    let file = path()?;
    if file.is_file() {
        fs::remove_file(file)?;
    } else {
        let exe = env::current_exe()?;
        let content = entry(exe.to_str().context("UColor path must be UTF-8")?)?;
        fs::create_dir_all(file.parent().unwrap())?;
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(file)?
            .write_all(content.as_bytes())?;
    }
    Ok(())
}

#[test]
fn startup_only_launches_the_tray() {
    let file = entry("/home/user/My Apps/100%/ucolor").unwrap();
    assert!(file.contains("Exec=env UCOLOR_LOGIN=1 \"/home/user/My Apps/100%%/ucolor\" --tray\n"));
    assert!(entry("/bad\npath").is_err());
}
