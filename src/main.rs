#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ui;
mod update;
mod windows;

use catcursor::*;
use std::{thread, time::Duration};

fn main() {
    let startup = std::env::args_os().any(|s| s == "--startup");
    if windows::supervise_args(startup) {
        return;
    }
    // Start paused with temporary preferences for a self-contained preview.
    let shared = Shared::new(std::env::args_os().any(|s| s == "--preview"));
    let desktop = shared.clone();
    let worker = thread::spawn(move || {
        let state = desktop.clone();
        if std::panic::catch_unwind(move || windows::run(state)).is_err() {
            if desktop.settings().enabled {
                desktop.toggle();
            }
            desktop.report(false, Some("光标服务已停止，请重新启动".into()));
        }
    });
    let prefs = shared.clone();
    let writer = thread::spawn(move || {
        while !prefs.should_quit() {
            prefs.flush(false);
            thread::sleep(Duration::from_millis(160));
        }
        prefs.flush(true);
    });
    ui::run(shared.clone(), startup);
    shared.quit();
    let _ = worker.join();
    let _ = writer.join();
}
