use catcursor::{
    Anchor, Engine, Settings, Theme, art,
    motion::{Action, Input, Pose, ResizeAxis, Tool},
};

#[test]
fn all_clips_render_inside_the_sprite_with_premultiplied_pixels() {
    let mut clipped = std::collections::BTreeSet::new();
    for theme in Theme::ALL {
        for action in Action::ALL {
            for dir in 0..8 {
                for tick in [0, 2, 4, 6, 8, 10, 12, 14] {
                    let p = Pose::new(action, dir, tick as f32 / 16.);
                    let side = 96;
                    let sprite = art::cursor(theme, p, side);
                    assert_eq!(sprite.pixels.len(), (4 * side * side) as usize);
                    assert!((0..side as i32).contains(&sprite.hot_x));
                    assert!((0..side as i32).contains(&sprite.hot_y));
                    let mut opaque = 0;
                    let n = side as usize;
                    for (i, &[r, g, b, a]) in sprite.pixels.as_chunks::<4>().0.iter().enumerate() {
                        assert!(r.max(g).max(b) <= a, "{theme:?} {p:?}");
                        if a > 180 {
                            opaque += 1;
                            if (i % n).min(n - 1 - i % n).min(i / n).min(n - 1 - i / n) == 0 {
                                clipped.insert((action.label(), dir));
                            }
                        }
                    }
                    assert!(opaque > 650, "{theme:?} {p:?}");
                }
            }
        }
    }
    assert!(clipped.is_empty(), "Canvas cuts into {clipped:?}");
}

#[test]
fn erbao_blaze_stays_to_viewer_left_when_the_cat_faces_forward() {
    // The two diagonal headings have opposite mirror transforms. The click
    // returns the head to a frontal pose with the same distinctive marking.
    for dir in [1, 3] {
        let img = art::preview(Theme::Erbao, Pose::new(Action::BothPaws, dir, 0.36), 200);
        let white = |x| img.get_pixel(x, 72).0[0] > 220;
        assert!(white(94) && !white(104));
    }
    let img = art::avatar(Theme::Erbao, 100);
    assert!(img.get_pixel(44, 45)[0] > 220 && img.get_pixel(54, 45)[0] < 150);
}

#[test]
fn both_profile_eyes_are_visible_and_the_far_one_is_smaller() {
    for theme in Theme::ALL {
        for dir in [0, 4] {
            let img = art::preview(theme, Pose::new(Action::Idle, dir, 0.25), 400);
            // In this standing pose the skull centre is 33 units from the
            // body. Count each dark eye's ink and pupil independently.
            let eye_area = |from: u32, to: u32| {
                let mut count = 0;
                for x in from..to {
                    let screen_x = if dir == 0 { 266 + x } else { 399 - 266 - x };
                    for y in 155..205 {
                        let [r, g, b, a] = img.get_pixel(screen_x, y).0;
                        if a > 230 && r < 43 && g < 38 && b < 49 {
                            count += 1;
                        }
                    }
                }
                count
            };
            let near = eye_area(0, 32);
            let far = eye_area(42, 74);
            assert!(
                near > 300 && far > 130 && far * 3 < near * 2,
                "{theme:?} {dir} {near}, {far}"
            );
        }
    }
}

#[test]
fn settings_show_the_click_marker_without_baking_it_into_other_frames() {
    let ink = [0x16, 0x14, 0x37, 255];
    for action in [Action::LeftPaw, Action::RightPaw, Action::BothPaws] {
        let pose = Pose::new(action, 3, 0.36);
        let sprite = art::cursor(Theme::Erbao, pose, 200);
        let (x, y) = (sprite.hot_x as u32, sprite.hot_y as u32);
        let preview = art::inspect(Theme::Erbao, pose, 200, false);
        let export = art::preview(Theme::Erbao, pose, 200);
        assert_eq!(preview.get_pixel(x, y).0, ink);
        assert_ne!(export.get_pixel(x, y).0, ink);
        let offset = ((y * sprite.width + x) * 4) as usize;
        assert_ne!(sprite.pixels[offset..offset + 4], ink);
    }
}

#[test]
fn the_correct_paw_meets_the_target_even_after_turning() {
    for theme in Theme::ALL {
        for dir in 0..8 {
            for (action, side) in [
                (Action::LeftPaw, 1),
                (Action::RightPaw, -1),
                (Action::BothPaws, 0),
            ] {
                let frame = art::cursor(theme, Pose::new(action, dir, 0.36), 200);
                assert_eq!((frame.hot_x, frame.hot_y), (100 + 31 * side, 156));
                let mut anchor = Anchor::default();
                let other = art::cursor(theme, Pose::new(Action::Run, 6, 0.), 200);
                anchor.step(0., &other);
                assert_eq!(anchor.step(0.12, &frame), (frame.hot_x, frame.hot_y));
            }
        }
    }
}

#[test]
fn cache_reuses_only_matching_theme_size_and_pose() {
    let mut e = Engine::default();
    let mut settings = Settings::default();
    let mut input = Input::default();
    let id = e.tick(0., input, settings).id;
    assert_eq!(id, e.tick(0.002, input, settings).id);
    settings.theme = Theme::Taozi;
    assert_ne!(id, e.tick(0., input, settings).id);
    settings.theme = Theme::Erbao;
    assert_eq!(id, e.tick(0., input, settings).id);
    input.scale = 2.;
    assert!(e.tick(0., input, settings).width > 240);
    settings.size = 48;
    input.scale = 1.;
    assert!(e.tick(0., input, settings).width < 80);
}

#[test]
fn wheel_somersault_moves_the_face_down_the_center_then_shows_the_back() {
    for theme in Theme::ALL {
        let frame = |phase| art::preview(theme, Pose::new(Action::Roll, 2, phase), 200);
        // Track the pink nose near the midline, excluding pads and cheek blush.
        let nose = |phase| {
            let img = frame(phase);
            let mut samples = Vec::new();
            for y in 40..140 {
                for x in 94..106 {
                    let [r, g, b, a] = img.get_pixel(x, y).0;
                    if a > 230 && r > 195 && (112..165).contains(&g) && (115..164).contains(&b) {
                        samples.push(y);
                    }
                }
            }
            samples.sort_unstable();
            samples.get(samples.len() / 2).copied()
        };
        let start = nose(0.).expect("front of head");
        let toward = nose(0.10).expect("face pitching toward ground");
        let returning = nose(0.90).expect("face emerging from above");
        assert!(
            toward > start + 10 && returning + 10 < start,
            "{theme:?} {toward} {start} {returning}"
        );
        assert_eq!(nose(0.5), None);
        assert_eq!(frame(1.), frame(0.));
        for step in 0..32 {
            let phase = step as f32 / 32.;
            let mut p = Pose::new(Action::Roll, 2, phase);
            let out = art::cursor(theme, p, 200);
            assert_eq!((out.hot_x, out.hot_y), (100, 163));
            let last = out
                .pixels
                .as_chunks::<4>()
                .0
                .iter()
                .rposition(|c| c[3] > 190)
                .unwrap()
                / 200;
            assert!(
                (154..=162).contains(&last),
                "{theme:?} {phase} bottom {last}"
            );
            p.set_reverse(true);
            let back = art::cursor(theme, p, 200);
            assert!(
                out.pixels == back.pixels,
                "jump for {theme:?}, frame {step}"
            );
        }
    }
}

#[test]
fn changing_wheel_direction_reuses_the_current_frame() {
    let mut engine = Engine::default();
    let settings = Settings::default();
    let wheel = |wheel| Input {
        wheel,
        ..Input::default()
    };
    engine.tick(0., wheel(-120), settings);
    let front = engine.tick(0.18, wheel(0), settings).id;
    let flipped = engine.tick(0., wheel(120), settings);
    assert_eq!(flipped.action, Action::Roll);
    assert_eq!(front, flipped.id);
    assert_ne!(front, engine.tick(0.04, wheel(0), settings).id);
}

#[test]
fn lens_and_brush_pivots_stay_exact_even_during_cursor_changes() {
    for theme in Theme::ALL {
        for size in [48, 88, 144] {
            let mut anchor = Anchor::default();
            let mut engine = Engine::default();
            let prefs = Settings {
                theme,
                size,
                ..Default::default()
            };
            anchor.step(0., engine.tick(0., Input::default(), prefs));
            for (tool, action, x, y) in [
                (Tool::ZoomIn(9), Action::ZoomIn, 44., 68.),
                (Tool::ZoomOut(9), Action::ZoomOut, 44., 68.),
                (Tool::Text, Action::Brush, 39., 158.),
            ] {
                for i in 0..8 {
                    let input = Input {
                        tool: Some(tool),
                        x: 40 * i,
                        scale: 1.5,
                        ..Default::default()
                    };
                    let sprite = engine.tick(0.13, input, prefs);
                    assert_eq!(sprite.action, action);
                    let k = sprite.width as f32 / 200.;
                    assert_eq!(
                        anchor.step(0.001, sprite),
                        ((x * k).round() as i32, (y * k).round() as i32)
                    );
                }
            }
        }
    }
}

#[test]
fn both_arrowheads_extend_on_the_native_axis_without_moving_the_hotspot() {
    for theme in Theme::ALL {
        for (axis, (dx, dy)) in [
            (ResizeAxis::Vertical, (0., 1.)),
            (ResizeAxis::Horizontal, (1., 0.)),
            (ResizeAxis::NwSe, (0.707_106_77, 0.707_106_77)),
            (ResizeAxis::NeSw, (0.707_106_77, -0.707_106_77)),
        ] {
            for direction in [4, 0, 5, 7] {
                let mut hotspot = None;
                for (phase, pull, radius) in [(0., 0., 45.), (0.5, 1., 60.)] {
                    let p = Pose {
                        pull,
                        ..Pose::new(Action::Resize(axis), direction, phase)
                    };
                    let frame = art::cursor(theme, p, 200);
                    let hot = (frame.hot_x, frame.hot_y);
                    assert_eq!(*hotspot.get_or_insert(hot), hot);
                    for side in [-1., 1.] {
                        let x = (hot.0 as f32 + dx * side * radius).floor() as usize;
                        let y = (hot.1 as f32 + dy * side * radius).floor() as usize;
                        let index = (y * 200 + x) * 4;
                        let rgba = &frame.pixels[index..index + 4];
                        assert!(
                            rgba[0] > 230 && rgba[1] > 100 && rgba[2] < 180 && rgba[3] == 255,
                            "{theme:?} {p:?} {side} at ({x},{y}): {rgba:?}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn switching_resize_tools_snaps_to_the_eyelet_at_65px_and_different_dpis() {
    let settings = Settings {
        size: 65,
        ..Default::default()
    };
    let mut engine = Engine::default();
    let mut anchor = Anchor::default();
    anchor.step(0., engine.tick(0., Input::default(), settings));
    for scale in [1., 1.5, 2.] {
        for axis in ResizeAxis::ALL {
            let mut hot = None;
            for (i, down) in [0, 1, 1, 1, 0].into_iter().enumerate() {
                let input = Input {
                    x: (i as i32) * 38,
                    y: (i as i32) * 20,
                    scale,
                    down,
                    tool: Some(Tool::Resize(axis)),
                    ..Input::default()
                };
                let sprite = engine.tick(0.06, input, settings);
                let center = (sprite.hot_x, sprite.hot_y);
                assert_eq!(sprite.action, Action::Resize(axis));
                assert_eq!(*hot.get_or_insert(center), center);
                assert_eq!(anchor.step(0., sprite), center);
            }
        }
    }
}

#[test]
fn text_selection_keeps_the_brush_until_release_and_restores_normal_clicks() {
    use catcursor::motion::Motion;
    let mut motion = Motion::default();
    let text = Input {
        tool: Some(Tool::Text),
        down: 1,
        ..Input::default()
    };
    assert_eq!(motion.step(0., text, true).action, Action::Brush);
    assert_eq!(
        motion.step(0.2, Input { x: 60, ..text }, true).action,
        Action::Brush
    );
    let outside = Input {
        tool: None,
        x: 100,
        ..text
    };
    assert_eq!(motion.step(0.4, outside, true).action, Action::Brush);
    assert_eq!(
        motion.step(0.5, Input { down: 0, ..outside }, true).action,
        Action::Idle
    );
    assert_eq!(motion.step(0.1, outside, true).action, Action::LeftPaw);
}

#[test]
fn raised_and_mirrored_brush_tips_track_the_hotspot() {
    for (direction, tip) in [
        (4, (39, 158)),
        (0, (161, 158)),
        (5, (36, 25)),
        (7, (164, 25)),
    ] {
        for tick in 0..12 {
            let frame = art::cursor(
                Theme::Erbao,
                Pose::new(Action::Brush, direction, tick as f32 / 12.),
                200,
            );
            assert_eq!((frame.hot_x, frame.hot_y), tip);
            let offset = (tip.1 * 200 + tip.0) as usize * 4;
            assert!(frame.pixels[offset + 3] > 140);
        }
    }
}
