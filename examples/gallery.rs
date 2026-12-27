//! Render the actual vector clips for visual regression checks.
use catcursor::{
    Theme, art,
    motion::{Action, Pose, ResizeAxis},
};
use image::{Rgba, RgbaImage, imageops::overlay};

fn canvas(cols: u32, rows: u32, side: u32) -> RgbaImage {
    RgbaImage::from_pixel(side * cols, side * rows, Rgba([235, 233, 228, 255]))
}

fn main() {
    let dir = std::path::Path::new("target/review");
    std::fs::create_dir_all(dir).unwrap();
    let mut gallery = canvas(7, 4, 210);
    let mut resize = canvas(4, Theme::ALL.len() as u32, 214);
    let mut handles = canvas(8, 4, 116);
    for (col, axis) in ResizeAxis::ALL.into_iter().enumerate() {
        let pose = Pose::new(Action::Resize(axis), 4, 0.42);
        for (row, theme) in Theme::ALL.into_iter().enumerate() {
            overlay(
                &mut resize,
                &art::preview(theme, pose, 214),
                col as i64 * 214,
                row as i64 * 214,
            );
        }
        for (row, direction) in [4, 0, 5, 7].into_iter().enumerate() {
            for (j, phase) in [0., 0.5].into_iter().enumerate() {
                let p = Pose {
                    direction,
                    phase,
                    ..pose
                };
                overlay(
                    &mut handles,
                    &art::preview(Theme::Erbao, p, 94),
                    (col * 2 + j) as i64 * 116 + 11,
                    row as i64 * 116 + 11,
                );
            }
        }
    }
    resize.save(dir.join("resize.png")).unwrap();
    handles.save(dir.join("handles.png")).unwrap();
    let mut tools = RgbaImage::from_pixel(
        300 * Theme::ALL.len() as u32,
        810,
        Rgba([255, 246, 228, 255]),
    );
    let mut edges = RgbaImage::from_pixel(880, 440, Rgba([255, 246, 228, 255]));
    for (i, direction) in [4, 0, 5, 7].into_iter().enumerate() {
        for (j, action) in [Action::Brush, Action::ZoomIn].into_iter().enumerate() {
            let pose = Pose::new(action, direction, 0.1);
            overlay(
                &mut edges,
                &art::preview(Theme::Erbao, pose, 220),
                i as i64 * 220,
                j as i64 * 220,
            );
        }
    }
    edges.save(dir.join("tool-edges.png")).unwrap();
    let mut portraits = RgbaImage::from_pixel(
        240 * Theme::ALL.len() as u32,
        242,
        Rgba([255, 246, 228, 255]),
    );
    let mut profiles = RgbaImage::from_pixel(
        300 * Theme::ALL.len() as u32,
        520,
        Rgba([255, 246, 228, 255]),
    );
    let mut rolling = RgbaImage::from_pixel(
        1440,
        180 * Theme::ALL.len() as u32,
        Rgba([255, 246, 228, 255]),
    );
    for (i, theme) in Theme::ALL.into_iter().enumerate() {
        for j in 0..8 {
            let pose = Pose::new(Action::Roll, 2, j as f32 / 8.);
            overlay(
                &mut rolling,
                &art::preview(theme, pose, 216),
                j * 180 - 18,
                i as i64 * 180 - 18,
            );
        }
        for (j, direction) in [0, 4].into_iter().enumerate() {
            let pose = Pose::new(Action::Idle, direction, 0.25);
            overlay(
                &mut profiles,
                &art::preview(theme, pose, 300),
                i as i64 * 300,
                j as i64 * 260 - 20,
            );
        }
        overlay(
            &mut portraits,
            &art::avatar(theme, 200),
            20 + i as i64 * 240,
            21,
        );
        for (j, action) in [Action::ZoomIn, Action::ZoomOut, Action::Brush]
            .into_iter()
            .enumerate()
        {
            let pose = Pose::new(action, 4, 0.14);
            overlay(
                &mut tools,
                &art::preview(theme, pose, 300),
                i as i64 * 300,
                j as i64 * 270 - 8,
            );
        }
        let mut sheet = canvas(8, Action::ALL.len() as u32, 150);
        let mut headings = canvas(8, 4, 158);
        for (row, action) in Action::ALL.into_iter().enumerate() {
            let pose = Pose::new(action, 3, 0.36);
            if i == row % 3 {
                overlay(
                    &mut gallery,
                    &art::preview(theme, pose, 210),
                    row as i64 % 7 * 210,
                    row as i64 / 7 * 210,
                );
            }
            for j in 0..8 {
                let pose = Pose {
                    phase: (j as f32 + 0.12) / 8.,
                    ..pose
                };
                overlay(
                    &mut sheet,
                    &art::preview(theme, pose, 150),
                    j * 150,
                    row as i64 * 150,
                );
                if row < 4 {
                    let hd = Pose {
                        direction: j as u8,
                        ..pose
                    };
                    overlay(
                        &mut headings,
                        &art::preview(theme, hd, 158),
                        j * 158,
                        row as i64 * 158,
                    );
                }
            }
        }
        sheet.save(dir.join(format!("actions{i}.png"))).unwrap();
        headings.save(dir.join(format!("headings{i}.png"))).unwrap();
        art::avatar(theme, 220)
            .save(dir.join(format!("avatar{i}.png")))
            .unwrap();
    }
    gallery.save(dir.join("gallery.png")).unwrap();
    portraits.save(dir.join("themes.png")).unwrap();
    profiles.save(dir.join("profiles.png")).unwrap();
    rolling.save(dir.join("rolling.png")).unwrap();
    tools.save(dir.join("tools.png")).unwrap();
}
