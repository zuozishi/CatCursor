use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use gpui_kit::*;

use crate::{
    Theme, art,
    motion::{Action, Pose},
};

const SIDE: f32 = 300.;

fn fps(action: Action) -> f32 {
    if action == Action::Roll { 48. } else { 24. }
}

/// Both art helpers produce straight RGBA. GPUI expects straight BGRA.
pub(super) fn image_for_gpui(mut pixels: image::RgbaImage) -> Arc<RenderImage> {
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Arc::new(RenderImage::new([image::Frame::new(pixels)]))
}

pub(super) struct Preview {
    pub theme: Theme,
    pub pose: Pose,
    pub playing: bool,
    pub speed: f32,
    pub guides: bool,
    image: Option<Arc<RenderImage>>,
}

impl Preview {
    pub fn step(&mut self, direction: i32) {
        self.playing = false;
        let frames = (fps(self.pose.action) * self.pose.action.duration()).ceil() as i32;
        let current = (self.pose.phase * frames as f32).round() as i32;
        self.pose.phase = (current + direction).rem_euclid(frames) as f32 / frames as f32;
    }

    pub fn new(theme: Theme, window: &Window, cx: &mut Context<Self>) -> Self {
        // One job at a time. A slow frame cannot queue a stream of stale images.
        cx.spawn_in(window, async move |view, cx| {
            let mut last_tick = Instant::now();
            let mut displayed = None;
            loop {
                let elapsed = last_tick.elapsed().as_secs_f32().min(0.1);
                last_tick = Instant::now();
                let Ok(request) = view.update_in(cx, |this, window, _| {
                    if !window.is_visible() {
                        return None;
                    }
                    if this.playing {
                        let pose = &mut this.pose;
                        pose.phase =
                            (pose.phase + elapsed * this.speed / pose.action.duration()).fract();
                    }
                    let resolution = (SIDE * window.scale_factor()).clamp(SIDE, 480.) as u32;
                    Some((this.theme, this.pose, resolution, this.guides))
                }) else {
                    break;
                };

                let Some((theme, pose, resolution, guides)) = request else {
                    cx.background_executor()
                        .timer(Duration::from_millis(300))
                        .await;
                    continue;
                };
                if request != displayed {
                    let frame = cx
                        .background_executor()
                        .spawn(async move {
                            image_for_gpui(art::inspect(theme, pose, resolution, guides))
                        })
                        .await;
                    let result = view.update_in(cx, |this, window, cx| {
                        if this.theme == theme && this.pose == pose && this.guides == guides {
                            if let Some(old) = this.image.replace(frame) {
                                // Release the previous frame from GPUI's GPU sprite atlas too.
                                let _ = window.drop_image(old);
                            }
                            displayed = request;
                            cx.notify();
                        }
                    });
                    if result.is_err() {
                        break;
                    }
                }
                let delay = Duration::from_secs_f32(1. / fps(pose.action))
                    .saturating_sub(last_tick.elapsed());
                cx.background_executor().timer(delay).await;
            }
        })
        .detach();
        Self {
            theme,
            pose: Pose::new(Action::Walk, 3, 0.),
            playing: true,
            speed: 1.,
            guides: false,
            image: None,
        }
    }
}

impl Render for Preview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size(px(SIDE))
            .flex_shrink_0()
            .children(self.image.clone().map(|frame| img(frame).size_full()))
    }
}
