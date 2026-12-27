//! Export the same frames shown by GPUI, without a desktop recording.
//! Run from the project root with ffmpeg (libass and libx264) on PATH.
use catcursor::{
    Theme, art,
    motion::{
        Action::{self, *},
        Pose,
        ResizeAxis::*,
    },
};
use image::{Rgba, RgbaImage, imageops::overlay};
use std::{
    fmt::Write as _,
    fs,
    io::{self, Write},
    process::{Command, Stdio},
};

const SCENES: [[Action; Theme::ALL.len()]; 10] = [
    [Idle, Sit, Walk, Run],
    [Walk, Run, Drag, Walk],
    [LeftPaw, RightPaw, BothPaws, Drag],
    [Loading, Meow, Purr, Meow],
    [ZoomIn, ZoomOut, Brush, Loading],
    [
        Resize(Vertical),
        Resize(Horizontal),
        Resize(Vertical),
        Resize(Horizontal),
    ],
    [Resize(NwSe), Resize(NeSw), Resize(NwSe), Resize(NeSw)],
    [SideRoll, SpinFall, Roll, SideRoll],
    [Stretch, LieDown, Sleep, Sit],
    [Sleep, Wake, Stretch, Purr],
];
const FPS: usize = 30;
const FRAMES: usize = 75;

fn captions() -> String {
    let mut text = String::from(
        r#"[Script Info]
ScriptType: v4.00+
PlayResX: 1440
PlayResY: 504
[V4+ Styles]
Format: Name,Fontname,Fontsize,PrimaryColour,SecondaryColour,OutlineColour,BackColour,Bold,Italic,Underline,StrikeOut,ScaleX,ScaleY,Spacing,Angle,BorderStyle,Outline,Shadow,Alignment,MarginL,MarginR,MarginV,Encoding
Style: Name,Microsoft YaHei UI,37,&H00262C31,&H00000000,&H00000000,&H00000000,-1,0,0,0,100,100,0,0,1,0,0,5,0,0,0,1
Style: Action,Microsoft YaHei UI,29,&H00445D7C,&H00000000,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,0,0,5,0,0,0,1
[Events]
Format: Layer,Start,End,Style,Name,MarginL,MarginR,MarginV,Effect,Text
"#,
    );
    let time = |i: usize| {
        let cs = 100 * i * FRAMES / FPS;
        format!("0:00:{:02}.{:02}", cs / 100, cs % 100)
    };
    for (j, theme) in Theme::ALL.into_iter().enumerate() {
        let x = 180 + j * 360;
        writeln!(
            text,
            r"Dialogue: 0,{},{},Name,,0,0,0,,{{\pos({x},60)}}{}",
            time(0),
            time(SCENES.len()),
            theme.label()
        )
        .unwrap();
        for (i, row) in SCENES.iter().enumerate() {
            writeln!(
                text,
                r"Dialogue: 0,{},{},Action,,0,0,0,,{{\pos({x},440)\fad(90,100)}}{}",
                time(i),
                time(i + 1),
                row[j].label()
            )
            .unwrap();
        }
    }
    text
}

fn strip<const N: usize>(clips: [(Theme, Pose); N], cell: u32, size: u32) -> RgbaImage {
    let mut frame = RgbaImage::from_pixel(cell * N as u32, cell, Rgba([255, 246, 228, 255]));
    let offset = (i64::from(cell) - i64::from(size)) / 2;
    for (j, (theme, pose)) in clips.into_iter().enumerate() {
        overlay(
            &mut frame,
            &art::preview(theme, pose, size),
            i64::from(cell) * j as i64 + offset,
            offset,
        );
    }
    frame
}

fn gif(path: &str, count: usize, render: impl Fn(f32) -> RgbaImage) -> io::Result<()> {
    let first = render(0.);
    let dimensions = format!("{}x{}", first.width(), first.height());
    let mut proc = Command::new("ffmpeg")
        .args([
            "-v", "error", "-y", "-f", "rawvideo", "-s", &dimensions, "-pix_fmt", "rgba",
            "-r", &FPS.to_string(), "-i", "pipe:0",
            "-filter_complex", "split[a][b];[a]palettegen=reserve_transparent=0[p];[b][p]paletteuse=dither=bayer:bayer_scale=4",
            "-loop", "0", path,
        ])
        .stdin(Stdio::piped())
        .spawn()?;
    let mut out = proc.stdin.take().unwrap();
    out.write_all(&first)?;
    for i in 1..count {
        out.write_all(&render(i as f32 / count as f32))?;
    }
    drop(out);
    if !proc.wait()?.success() {
        return Err(io::Error::other("GIF export failed"));
    }
    Ok(())
}

fn roll_preview() -> io::Result<()> {
    gif("dist/迎面翻滚.gif", 42, |phase| {
        strip(
            Theme::ALL.map(|cat| (cat, Pose::new(Roll, 2, phase))),
            240,
            294,
        )
    })
}

fn resize_preview() -> io::Result<()> {
    use Theme::*;
    let clips = [
        (Erbao, Resize(Vertical)),
        (Sanbao, Resize(Horizontal)),
        (Taozi, Resize(NwSe)),
        (Erbao, Resize(NeSw)),
    ];
    let frames = (Resize(Vertical).duration() * FPS as f32).round() as usize;
    gif("dist/调整大小.gif", frames, |phase| {
        strip(
            clips.map(|(cat, action)| (cat, Pose::new(action, 4, phase))),
            216,
            216,
        )
    })
}

fn readme_preview() -> io::Result<()> {
    use Theme::*;
    fs::create_dir_all("docs/images")?;
    let render = |t: f32| {
        let cats = [
            (Erbao, Pose::new(Walk, 1, (3. * t).fract())),
            (Sanbao, Pose::new(Meow, 2, t)),
            (Taozi, Pose::new(Drag, 3, (4. * t).fract())),
            (Dahuang, Pose::new(Run, 1, (4. * t).fract())),
        ];
        strip(cats, 240, 236)
    };
    // The static cover is also used when the reader prefers reduced motion.
    render(0.4)
        .save("docs/images/cats.png")
        .map_err(io::Error::other)?;
    let tools = [
        (Erbao, Pose::new(Brush, 0, 0.14)),
        (Sanbao, Pose::new(ZoomIn, 4, 0.14)),
        (Taozi, Pose::new(Resize(NeSw), 4, 0.48)),
    ];
    strip(tools, 240, 236)
        .save("docs/images/tools.png")
        .map_err(io::Error::other)?;
    gif("docs/images/cats.gif", 2 * FPS, render)
}

fn main() -> io::Result<()> {
    let mode = std::env::args().nth(1);
    if mode.as_deref() == Some("--readme") {
        return readme_preview();
    }
    fs::create_dir_all("dist")?;
    match mode.as_deref() {
        Some("--roll") => roll_preview(),
        Some("--resize") => resize_preview(),
        None => {
            video()?;
            roll_preview()?;
            resize_preview()
        }
        Some(_) => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Expected --readme, --roll or --resize",
        )),
    }
}

fn video() -> io::Result<()> {
    fs::create_dir_all("target/review")?;
    fs::write("target/review/labels.ass", captions())?;
    let mut proc = Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-y",
            "-f",
            "rawvideo",
            "-s",
            "1440x504",
            "-pix_fmt",
            "rgba",
            "-r",
            &FPS.to_string(),
            "-i",
            "pipe:0",
            "-i",
            "assets/meow.wav",
            "-af",
            "adelay=7890:all=1,apad",
            "-shortest",
            "-vf",
            "ass=target/review/labels.ass",
            "-pix_fmt",
            "yuv420p",
            "-c:v",
            "libx264",
            "-crf",
            "16",
            "-movflags",
            "+faststart",
            "-c:a",
            "aac",
            "dist/CatCursor.mp4",
        ])
        .stdin(Stdio::piped())
        .spawn()?;
    let mut out = proc.stdin.take().unwrap();
    let mut frame = RgbaImage::from_pixel(1440, 504, Rgba([255, 246, 228, 255]));
    for row in SCENES {
        for i in 0..FRAMES {
            for pixel in frame.pixels_mut() {
                *pixel = Rgba([255, 246, 228, 255]);
            }
            for (j, theme) in Theme::ALL.into_iter().enumerate() {
                let action = row[j];
                let cycles = match action {
                    Walk => 3.,
                    Run => 5.,
                    LeftPaw | RightPaw | BothPaws | Loading | Drag => 3.,
                    Roll => 2.,
                    _ => 1.,
                };
                let phase = (i as f32 * cycles / FRAMES as f32).fract();
                let direction = match action {
                    Idle | Loading | Meow | Roll => 2,
                    Run => 4,
                    _ => [1, 3, 3, 1][j],
                };
                let p = Pose::new(action, direction, phase);
                overlay(
                    &mut frame,
                    &art::preview(theme, p, 330),
                    15 + j as i64 * 360,
                    85,
                );
            }
            out.write_all(&frame)?;
        }
    }
    drop(out);
    if !proc.wait()?.success() {
        return Err(io::Error::other("ffmpeg failed"));
    }
    Ok(())
}
