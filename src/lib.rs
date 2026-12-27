//! CatCursor shares the same vector renderer between the settings window and
//! the small, click-through Windows overlay.
pub mod art;
pub mod motion;
mod pets;
mod settings;

pub use pets::Pet;
pub use settings::{Settings, Shared, Theme};

use motion::{Action, Input, Motion, Pose};
use std::time::{Duration, Instant};
use std::{collections::VecDeque, sync::Arc};

/// Windows consumes these pixels as premultiplied colour. The overlay performs
/// the channel swap once, when the frame changes.
pub struct Sprite {
    pub action: Action,
    pub width: u32,
    pub height: u32,
    pub hot_x: i32,
    pub hot_y: i32,
    pub pixels: Vec<u8>,
    pub id: u64,
}

/// Blend changes in the *cat's* offset when it turns. Mouse coordinates and
/// the hardware marker never pass through this interpolation.
#[derive(Default)]
pub struct Anchor {
    from: (f32, f32),
    to: Option<(i32, i32)>,
    elapsed: f32,
    duration: f32,
}

impl Anchor {
    fn current(&self) -> (f32, f32) {
        let Some((x, y)) = self.to else {
            return self.from;
        };
        let t = (self.elapsed / self.duration).clamp(0., 1.);
        let w = t * t * (3. - 2. * t);
        (
            self.from.0 + (x as f32 - self.from.0) * w,
            self.from.1 + (y as f32 - self.from.1) * w,
        )
    }

    pub fn step(&mut self, dt: f32, frame: &Sprite) -> (i32, i32) {
        let target = (frame.hot_x, frame.hot_y);
        if self.to != Some(target) {
            self.from = self.current();
            self.duration = match frame.action {
                Action::LeftPaw | Action::RightPaw | Action::BothPaws => 0.095,
                Action::Drag => 0.045,
                _ => 0.12,
            };
            self.elapsed = if self.to.is_none() || frame.action.is_tool() {
                self.duration
            } else {
                0.
            };
            self.to = Some(target);
        }
        self.elapsed += dt;
        let (x, y) = self.current();
        (x.round() as i32, y.round() as i32)
    }
}

fn play_sound(theme: Option<Theme>) {
    use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
    // SND_ASYNC borrows the buffer. Keep it alive for the process lifetime.
    let wav: &'static [u8] = match theme {
        Some(Theme::Dahuang) => include_bytes!("../assets/bark.wav"),
        Some(_) => include_bytes!("../assets/meow.wav"),
        None => include_bytes!("../assets/pop.wav"),
    };
    unsafe {
        PlaySoundW(
            wav.as_ptr().cast(),
            std::ptr::null_mut(),
            SND_MEMORY | SND_ASYNC | SND_NODEFAULT,
        );
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Key {
    theme: Theme,
    side: u32,
    action: Action,
    direction: u8,
    lens: u16,
    pull: u8,
    frame: u16,
}

#[derive(Default)]
pub struct Engine {
    motion: Motion,
    last_sound: Option<Instant>,
    serial: u64,
    cache: VecDeque<(Key, Sprite)>,
    photo: Option<Arc<Pet>>,
}

impl Engine {
    const MAX_FRAMES: usize = 144;
    const MAX_CACHE_BYTES: usize = 20 * 1024 * 1024;

    pub fn tick(&mut self, dt: f32, input: Input, settings: Settings) -> &Sprite {
        if self.photo.take().is_some() {
            self.cache.clear();
        }
        self.render(dt, input, settings)
    }

    pub fn tick_pet(
        &mut self,
        dt: f32,
        input: Input,
        mut settings: Settings,
        pet: Arc<Pet>,
    ) -> &Sprite {
        if let Some(theme) = pet.preset {
            settings.theme = theme;
            return self.tick(dt, input, settings);
        }
        // The same ID can be reimported with different pictures.
        if self
            .photo
            .as_ref()
            .is_none_or(|old| !Arc::ptr_eq(old, &pet))
        {
            self.cache.clear();
            self.photo = Some(pet);
        }
        self.render(dt, input, settings)
    }

    fn render(&mut self, dt: f32, input: Input, settings: Settings) -> &Sprite {
        let pose = self.motion.step(dt, input, settings.playful);
        let action = pose.action;
        if action == Action::Meow
            && settings.sound
            && self
                .cache
                .front()
                .is_none_or(|(key, _)| key.action != action)
            && self
                .last_sound
                .is_none_or(|t| t.elapsed() > Duration::from_secs(1))
        {
            play_sound(self.photo.is_none().then_some(settings.theme));
            self.last_sound = Some(Instant::now());
        }

        // Cache frequently used poses. Drawing can run at a different
        // frequency from the faster native pointer sampling.
        let fps = match action {
            Action::Idle | Action::Sleep | Action::Sit => 12.,
            Action::ZoomIn | Action::ZoomOut | Action::Brush => 20.,
            Action::LeftPaw | Action::RightPaw | Action::BothPaws | Action::Roll => 48.,
            _ => 30.,
        };
        let frames = (action.duration() * fps).ceil();
        // Use the same projected frame for both wheel directions. Reversing
        // mid-roll should neither jump to an adjacent frame nor duplicate it.
        let pose = if action == Action::Roll {
            Pose {
                phase: pose.forward_phase(),
                reverse: false,
                ..pose
            }
        } else {
            pose
        };
        let frame = if action == Action::Roll {
            (pose.phase * frames).round() as u16 % frames as u16
        } else {
            (pose.phase * frames).floor().clamp(0., frames - 1.) as u16
        };
        let side = (settings.size as f32 * input.scale * 1.44)
            .round()
            .clamp(64., 640.) as u32;
        let key = Key {
            theme: settings.theme,
            side,
            action,
            direction: pose.direction,
            lens: input.tool.map_or(0, motion::Tool::radius),
            pull: (pose.pull * 16.).round() as u8,
            frame,
        };
        if let Some(index) = self.cache.iter().position(|(k, _)| *k == key) {
            if index != 0 {
                let hit = self.cache.remove(index).unwrap();
                self.cache.push_front(hit);
            }
        } else {
            self.serial += 1;
            let sample = Pose {
                phase: frame as f32 / frames,
                pull: key.pull as f32 / 16.,
                ..pose
            };
            let mut sprite = match &self.photo {
                Some(pet) => art::photo_cursor(pet.frames_for(sample.action), sample, side),
                None => art::cursor_with_lens(settings.theme, sample, side, key.lens),
            };
            sprite.id = self.serial;
            // Bound memory by bytes as well as item count on high DPI displays.
            let mut bytes = sprite.pixels.len();
            let count = self
                .cache
                .iter()
                .take_while(|(_, s)| {
                    bytes += s.pixels.len();
                    bytes <= Self::MAX_CACHE_BYTES
                })
                .count();
            self.cache.truncate(count.min(Self::MAX_FRAMES - 1));
            self.cache.push_front((key, sprite));
        }
        &self.cache[0].1
    }
}
