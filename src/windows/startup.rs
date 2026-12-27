//! Optional current-user login launch. Read the actual entry when opening
//! settings. An ordinary launch never creates or repairs a registration.
use std::{
    ffi::{OsStr, OsString},
    io,
};
use winreg::{
    HKCU, RegKey,
    enums::{KEY_QUERY_VALUE, KEY_SET_VALUE},
};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const NAME: &str = "CatCursor";

fn command(exe: &OsStr) -> OsString {
    let mut cmd = OsString::from("\"");
    cmd.push(exe);
    cmd.push("\" --startup");
    cmd
}

fn read(key: &RegKey) -> io::Result<Option<OsString>> {
    match key.get_value(NAME) {
        Ok(value) => Ok(Some(value)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

fn update(key: &RegKey, cmd: &OsString, enabled: bool) -> io::Result<()> {
    let old = read(key)?;
    if old.as_ref().is_some_and(|v| v != cmd) {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "同名启动项指向其他程序",
        ));
    }
    if enabled {
        key.set_value(NAME, cmd)?;
    } else if old.is_some() {
        key.delete_value(NAME)?;
    }
    Ok(())
}

pub fn enabled() -> io::Result<bool> {
    let key = match HKCU.open_subkey_with_flags(RUN, KEY_QUERY_VALUE) {
        Ok(key) => key,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e),
    };
    let expected = command(std::env::current_exe()?.as_os_str());
    Ok(read(&key)?.as_ref() == Some(&expected))
}

pub fn set_enabled(on: bool) -> io::Result<()> {
    let rights = KEY_QUERY_VALUE | KEY_SET_VALUE;
    let key = if on {
        HKCU.create_subkey_with_flags(RUN, rights)?.0
    } else {
        match HKCU.open_subkey_with_flags(RUN, rights) {
            Ok(key) => key,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(e),
        }
    };
    update(&key, &command(std::env::current_exe()?.as_os_str()), on)
}

#[cfg(test)]
mod tests {
    use super::*;
    use winreg::transaction::Transaction;

    #[test]
    fn startup_is_quoted_and_opt_in_and_never_overwrites_other_commands() -> io::Result<()> {
        // Exercise Win32 in a separate, uncommitted registry transaction.
        // This test never opens the real Windows Run key.
        let test = Transaction::new()?;
        let (key, _) = HKCU.create_subkey_transacted(
            format!(r"Software\CatCursor-Test-{}", std::process::id()),
            &test,
        )?;
        let cmd = command(OsStr::new(r"G:\我的猫 CatCursor\CatCursor.exe"));
        assert_eq!(
            cmd,
            OsStr::new(r#""G:\我的猫 CatCursor\CatCursor.exe" --startup"#)
        );
        assert!(read(&key)?.is_none());
        update(&key, &cmd, true)?;
        assert_eq!(read(&key)?.as_ref(), Some(&cmd));
        update(&key, &cmd, false)?;
        assert!(read(&key)?.is_none());
        key.set_value(NAME, &"other")?;
        assert!(update(&key, &cmd, false).is_err());
        assert!(update(&key, &cmd, true).is_err());
        assert_eq!(read(&key)?.unwrap(), "other");
        drop(key);
        test.rollback()
    }
}
