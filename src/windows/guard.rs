//! The cursor scheme is session-wide. Arm a second process before modifying
//! anything, so a crash (including process::exit) cannot skip the cleanup.
use std::{
    io,
    os::windows::{
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
        process::CommandExt,
    },
    process::{self, Child, Command},
    ptr::{null, null_mut},
    time::Duration,
};

use windows_sys::{
    Win32::{Foundation::*, System::Threading::*, UI::WindowsAndMessaging::*},
    core::w,
};

const INSTANCE: *const u16 = w!("Local\\CatCursor.SystemPointer.1");
const WATCH: &str = "--watch-cursors";

pub fn supervise_args(startup: bool) -> bool {
    let mut args = std::env::args_os().skip(1);
    let command = args.next();
    if command.as_deref() == Some(WATCH.as_ref()) {
        if let Some(pid) = args.next().and_then(|s| s.to_str()?.parse().ok()) {
            let _ = watch(pid);
        }
        return true;
    }
    let restarting = command.as_deref() == Some("--after-update".as_ref());
    if restarting && let Some(pid) = args.next().and_then(|s| s.to_str()?.parse().ok()) {
        // Let the old instance flush settings, restore pointers and disarm
        // its watchdog before the new process tries to own the session.
        unsafe {
            if let Ok(parent) = owned(OpenProcess(PROCESS_SYNCHRONIZE, 0, pid)) {
                WaitForSingleObject(parent.as_raw_handle(), 15000);
            }
        }
    }

    // Intentionally keep this handle until process exit. The watchdog also
    // holds it until any emergency restoration has finished.
    unsafe {
        let mut attempts = if restarting { 80 } else { 0 };
        loop {
            let mutex = CreateMutexW(null(), 0, INSTANCE);
            if !mutex.is_null() && GetLastError() != ERROR_ALREADY_EXISTS {
                break;
            }
            if !mutex.is_null() {
                CloseHandle(mutex);
            }
            if attempts > 0 {
                attempts -= 1;
                std::thread::sleep(Duration::from_millis(50));
                continue;
            }
            if !startup {
                super::tray::show_existing();
            }
            return true;
        }
    }
    if command.as_deref() == Some("--restore-cursors".as_ref()) {
        if restore().is_err() {
            process::exit(1);
        }
        return true;
    }
    false
}

fn restore() -> io::Result<()> {
    // Reload the user's scheme from Windows, without changing their profile.
    if unsafe { SystemParametersInfoW(SPI_SETCURSORS, 0, null_mut(), 0) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

fn event_name(pid: u32, purpose: &str) -> Vec<u16> {
    format!("Local\\CatCursor.{pid}.{purpose}\0")
        .encode_utf16()
        .collect()
}

fn owned(handle: HANDLE) -> io::Result<OwnedHandle> {
    if handle.is_null() {
        Err(io::Error::last_os_error())
    } else {
        // All callers pass newly created handles owned by this process.
        Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
    }
}

fn watch(pid: u32) -> io::Result<()> {
    unsafe {
        let parent = owned(OpenProcess(PROCESS_SYNCHRONIZE, 0, pid))?;
        let _lock = owned(OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, INSTANCE))?;
        let armed = owned(OpenEventW(
            SYNCHRONIZATION_SYNCHRONIZE,
            0,
            event_name(pid, "armed").as_ptr(),
        ))?;
        let ready = owned(OpenEventW(
            EVENT_MODIFY_STATE,
            0,
            event_name(pid, "ready").as_ptr(),
        ))?;
        if SetEvent(ready.as_raw_handle()) == 0 {
            return Err(io::Error::last_os_error());
        }
        if WaitForSingleObject(parent.as_raw_handle(), INFINITE) == WAIT_OBJECT_0
            && WaitForSingleObject(armed.as_raw_handle(), 0) == WAIT_OBJECT_0
        {
            // A secure desktop transition can briefly prevent an update.
            for _ in 0..10 {
                if restore().is_ok() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(200));
            }
        }
    }
    Ok(())
}

pub(super) struct Guard {
    child: Child,
    armed: OwnedHandle,
    changed: bool,
}

impl Guard {
    pub fn start() -> io::Result<Self> {
        let pid = process::id();
        let create = |purpose| unsafe {
            owned(CreateEventW(
                null(),
                1,
                0,
                event_name(pid, purpose).as_ptr(),
            ))
        };
        let ready = create("ready")?;
        let armed = create("armed")?;
        let child = Command::new(std::env::current_exe()?)
            .arg(WATCH)
            .arg(pid.to_string())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()?;
        let handles = [ready.as_raw_handle(), child.as_raw_handle()];
        if unsafe { WaitForMultipleObjects(2, handles.as_ptr(), 0, 5000) } != WAIT_OBJECT_0 {
            return Err(io::Error::other("光标保护进程未就绪"));
        }
        Ok(Self {
            child,
            armed,
            changed: false,
        })
    }

    pub fn check(&mut self) -> io::Result<()> {
        if self.child.try_wait()?.is_some() {
            return Err(io::Error::other("光标保护进程已退出"));
        }
        Ok(())
    }

    pub fn arm(&mut self) -> io::Result<()> {
        self.check()?;
        if unsafe { SetEvent(self.armed.as_raw_handle()) } == 0 {
            return Err(io::Error::last_os_error());
        }
        self.changed = true;
        Ok(())
    }

    pub fn restore(&mut self) -> io::Result<()> {
        if self.changed {
            restore()?;
            if unsafe { ResetEvent(self.armed.as_raw_handle()) } == 0 {
                return Err(io::Error::last_os_error());
            }
            self.changed = false;
        }
        Ok(())
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        let _ = self.restore();
    }
}
