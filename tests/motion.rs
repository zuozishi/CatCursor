use catcursor::motion::{Action::*, Input, Motion, Pose, ResizeAxis, Tool};

const TICK: f32 = 1.0 / 60.0;

fn frame(motion: &mut Motion, input: Input) -> Pose {
    motion.step(TICK, input, true)
}

#[test]
fn motion_has_eight_screen_directions_and_handles_monitor_boundaries() {
    let mut m = Motion::default();
    let mut i = Input {
        x: -1920,
        y: -480,
        ..Input::default()
    };
    assert_eq!(frame(&mut m, i).action, Idle);
    let delta = [
        (1, 0),
        (1, 1),
        (0, 1),
        (-1, 1),
        (-1, 0),
        (-1, -1),
        (0, -1),
        (1, -1),
    ];
    for (expected, (x, y)) in delta.into_iter().enumerate() {
        i.x += x * 8;
        i.y += y * 8;
        assert_eq!(frame(&mut m, i).direction, expected as u8);
    }
    i.scale = 2.0;
    assert_eq!(m.step(0.3, i, true).action, Idle);
    for offset in [1, -1, 0, 1, 0] {
        assert_eq!(
            frame(
                &mut m,
                Input {
                    x: i.x + offset,
                    ..i
                }
            )
            .action,
            Idle
        );
    }
}

#[test]
fn gait_uses_logical_pixels_and_hysteresis() {
    for scale in [1, 2, 3] {
        let mut m = Motion::default();
        let mut i = Input {
            scale: scale as f32,
            ..Input::default()
        };
        frame(&mut m, i);
        for (distance, gait) in [(4, Walk), (10, Walk), (20, Run), (10, Run), (4, Walk)] {
            for _ in 0..20 {
                i.x += distance * scale;
                frame(&mut m, i);
            }
            i.x += distance * scale;
            assert_eq!(frame(&mut m, i).action, gait);
        }
        assert_eq!(m.step(0.2, i, true).action, Idle);
    }
}

#[test]
fn taps_are_visible_even_when_released_between_samples() {
    let mut m = Motion::default();
    for (pressed, expected) in [(1, LeftPaw), (2, RightPaw), (4, BothPaws), (3, BothPaws)] {
        let edge = Input {
            pressed,
            ..Input::default()
        };
        assert_eq!(frame(&mut m, edge).action, expected);
        let p = m.step(0.15, Input::default(), true);
        assert_eq!(p.action, expected);
        assert!(p.phase > 0.36);
        assert_eq!(frame(&mut m, edge).phase, 0.0);
        assert_eq!(m.step(0.5, Input::default(), true).action, Idle);
    }
}

#[test]
fn held_paw_picks_up_at_four_pixels_and_drag_stays_latched() {
    for (down, paw) in [(1, LeftPaw), (2, RightPaw), (4, BothPaws)] {
        let mut m = Motion::default();
        let i = Input {
            down,
            scale: 2.0,
            ..Input::default()
        };
        assert_eq!(frame(&mut m, i).action, paw);
        let held = m.step(5.0, Input { x: 7, ..i }, true);
        assert_eq!(held.action, paw);
        assert_eq!(held.phase, 0.36);
        assert_eq!(frame(&mut m, Input { x: 8, ..i }).action, Drag);
        assert_eq!(frame(&mut m, i).action, Drag);
        assert_eq!(frame(&mut m, Input { pressed: down, ..i }).action, paw);
        assert_eq!(frame(&mut m, Input { x: 12, ..i }).action, Drag);
        assert_ne!(frame(&mut m, Input::default()).action, Drag);
    }
}

#[test]
fn resize_preserves_the_axis_until_release_and_tracks_projected_motion() {
    for axis in ResizeAxis::ALL {
        let mut m = Motion::default();
        let mut i = Input {
            tool: Some(Tool::Resize(axis)),
            ..Input::default()
        };
        let hover = frame(&mut m, i);
        assert_eq!(hover.action, Resize(axis));
        assert_eq!(hover.pull, 0.);
        i.down = 1;
        let grip = m.step(0.20, i, true);
        assert!(grip.pull > 0.5 && grip.pull < 0.6);
        let (dx, dy) = axis.vector();
        i.tool = None;
        i.x = (dy * 60.) as i32;
        i.y = (-dx * 60.) as i32;
        let across = m.step(0.1, i, true);
        assert!(across.pull < 0.6 && across.action == Resize(axis));
        i.tool = Some(Tool::Resize(ResizeAxis::Horizontal));
        i.x += (dx * 60.) as i32;
        i.y += (dy * 60.) as i32;
        let stretched = m.step(0.1, i, true);
        assert!(stretched.pull > 0.9 && stretched.action == Resize(axis));
        i.tool = Some(Tool::Resize(axis));
        i.down = 0;
        let released = m.step(0.4, i, true);
        assert!(released.pull < 0.05 && released.action == Resize(axis));
        i.tool = None;
        assert_eq!(frame(&mut m, i).action, Idle);
    }
}

#[test]
fn passing_a_resize_border_does_not_steal_a_drag_or_selection() {
    for (tool, expected) in [(None, Drag), (Some(Tool::Text), Brush)] {
        let mut m = Motion::default();
        let mut i = Input {
            down: 1,
            tool,
            ..Input::default()
        };
        frame(&mut m, i);
        i.x = 10;
        i.tool = Some(Tool::Resize(ResizeAxis::Vertical));
        assert_eq!(frame(&mut m, i).action, expected);
        i.down = 0;
        assert_eq!(frame(&mut m, i).action, Resize(ResizeAxis::Vertical));
    }
}

#[test]
fn busy_loops_and_allows_immediate_mouse_input() {
    let mut m = Motion::default();
    let busy = Input {
        busy: true,
        ..Input::default()
    };
    assert_eq!(frame(&mut m, busy).action, Loading);
    let p = m.step(30.0, busy, true);
    assert_eq!(p.action, Loading);
    assert!((0.0..1.0).contains(&p.phase));
    assert_eq!(frame(&mut m, Input { pressed: 2, ..busy }).action, RightPaw);
    assert_eq!(frame(&mut m, busy).action, Loading);
    assert_eq!(frame(&mut m, Input::default()).action, Idle);
}

#[test]
fn wheel_reverses_smoothly_and_has_bounded_backlog() {
    let mut m = Motion::default();
    let i = Input {
        wheel: -120,
        ..Input::default()
    };
    frame(&mut m, i);
    let p = m.step(0.15, i, true);
    assert!(!p.reverse);
    assert_eq!(p.direction, 2);
    let flipped = m.step(0.0, Input { wheel: 120, ..i }, true);
    assert!(flipped.reverse);
    assert_eq!(flipped.phase, 1.0 - p.phase);
    for _ in 0..500 {
        assert_eq!(frame(&mut m, i).action, Roll);
    }
    assert_eq!(
        m.step(2.1 * Roll.duration(), Input::default(), true).action,
        Idle
    );
    let key = Input {
        volume: true,
        ..Input::default()
    };
    assert_eq!(frame(&mut m, key).action, Meow);
    assert!(frame(&mut m, key).phase > 0.0);
    assert_eq!(m.step(1.2, Input::default(), true).action, Idle);
}

#[test]
fn shakes_require_real_reversals_and_can_be_disabled() {
    for (distance, gesture) in [(24, Purr), (100, SpinFall)] {
        let mut m = Motion::default();
        for playful in [false, true] {
            m.step(0.3, Input::default(), playful);
            for y in [distance, 0, distance] {
                let p = m.step(
                    0.08,
                    Input {
                        y,
                        ..Input::default()
                    },
                    playful,
                );
                assert!(matches!(p.action, Walk | Run));
            }
            let p = m.step(0.08, Input::default(), playful);
            if playful {
                assert_eq!(p.action, gesture);
            } else {
                assert!(matches!(p.action, Walk | Run));
            }
        }
        assert_eq!(m.step(2.0, Input::default(), true).action, Idle);
    }
}

#[test]
fn rest_activities_sleep_and_wake_are_interruptible() {
    let mut m = Motion::default();
    let i = Input::default();
    let mut previous = 0.0;
    for (seconds, action) in [
        (0.0, Idle),
        (3.2, Sit),
        (6.5, Meow),
        (10.5, SideRoll),
        (14.5, Stretch),
        (18.2, LieDown),
        (22.0, Sleep),
    ] {
        assert_eq!(m.step(seconds - previous, i, true).action, action);
        previous = seconds;
    }
    assert_eq!(frame(&mut m, Input { x: 5, ..i }).action, Wake);
    assert_eq!(frame(&mut m, Input { pressed: 1, ..i }).action, LeftPaw);
    let mut quiet = Motion::default();
    assert_eq!(quiet.step(10.5, i, false).action, Sit);
    assert_eq!(quiet.step(10.5, i, false).action, Sleep);
}
