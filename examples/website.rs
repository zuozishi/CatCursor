//! Export the website's WebP sprite sheets from the desktop renderer.
//! Run from the project root with ffmpeg (libwebp) on PATH.
use catcursor::{
    Theme, art,
    motion::{Action, Action::*, Pose},
};
use image::{RgbaImage, imageops::replace};
use std::{
    fs, io,
    io::Write,
    process::{Command, Stdio},
};

// Each row is one loop. Keep the row order in sync with website/motion.js.
const ACTIONS: [Action; 14] = [
    Idle, Walk, Run, LeftPaw, RightPaw, Drag, Roll, Sit, Meow, Purr, Stretch, Sleep, Brush, ZoomIn,
];

fn encode(name: &str, sheet: RgbaImage) -> io::Result<()> {
    let mut ffmpeg = Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-y",
            "-f",
            "rawvideo",
            "-s",
            &format!("{}x{}", sheet.width(), sheet.height()),
            "-pix_fmt",
            "rgba",
            "-i",
            "pipe:0",
            "-frames:v",
            "1",
            "-c:v",
            "libwebp",
            "-quality",
            "90",
            "-compression_level",
            "5",
            &format!("website/art/{name}.webp"),
        ])
        .stdin(Stdio::piped())
        .spawn()?;
    ffmpeg.stdin.take().unwrap().write_all(sheet.as_raw())?;
    if !ffmpeg.wait()?.success() {
        return Err(io::Error::other("WebP encoding failed"));
    }
    Ok(())
}

// Use a fresh preview library so validation never touches the user's pets.
#[test]
#[ignore = "set CATCURSOR_TEST_PACK to a .catpet file downloaded by the browser"]
fn import_website_pack() {
    use catcursor::Shared;
    let path = std::env::var_os("CATCURSOR_TEST_PACK").expect("set CATCURSOR_TEST_PACK");
    let app = Shared::new(true);
    let file = std::path::Path::new(&path);
    app.import_pack(file).unwrap();
    let pet = app.snapshot().1;
    assert!(!pet.is_preset());
    for action in Action::ALL {
        for frame in 0..32 {
            let pose = Pose::new(action, frame % 8, f32::from(frame) / 32.);
            let pixels = pet.inspect(pose, 144, false);
            assert!(pixels.pixels().any(|p| p.0[3] > 0));
        }
    }
    assert!(app.import_pack(file).is_err());
    println!("{} · {} · 25 种动作渲染通过", file.display(), pet.name);
}

fn main() -> io::Result<()> {
    fs::create_dir_all("website/art")?;
    for pet in Theme::ALL {
        let key = format!("{pet:?}").to_lowercase();
        encode(&format!("{key}-face"), art::avatar(pet, 168))?;
        let mut hero = RgbaImage::new(4 * 576, 4 * 576);
        for i in 0..16 {
            let pose = Pose::new(Run, 1, i as f32 / 16.);
            replace(
                &mut hero,
                &art::preview(pet, pose, 576),
                i % 4 * 576,
                i / 4 * 576,
            );
        }
        encode(&key, hero)?;
        let mut actions = RgbaImage::new(16 * 192, ACTIONS.len() as u32 * 192);
        for (row, action) in ACTIONS.into_iter().enumerate() {
            let direction = match action {
                Walk | Run | Drag | Sleep | Stretch => 1,
                Brush => 0,
                ZoomIn => 4,
                _ => 2,
            };
            for i in 0..16 {
                let pose = Pose::new(action, direction, i as f32 / 16.);
                replace(
                    &mut actions,
                    &art::preview(pet, pose, 192),
                    i * 192,
                    row as i64 * 192,
                );
            }
        }
        encode(&format!("{key}-moves"), actions)?;
    }
    Ok(())
}
