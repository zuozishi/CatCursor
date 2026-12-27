//! Deterministic pointer gestures. All distances below are in logical pixels,
//! and times are in seconds. The renderer and the preview share the same clips.

mod pose;

pub use pose::{Action, Pose, ResizeAxis};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Text,
    /// Radius of the native lens in physical pixels.
    ZoomIn(u16),
    ZoomOut(u16),
    Resize(ResizeAxis),
}

impl Tool {
    pub fn radius(self) -> u16 {
        match self {
            Self::Text | Self::Resize(_) => 0,
            Self::ZoomIn(r) | Self::ZoomOut(r) => r,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Input {
    pub x: i32,
    pub y: i32,
    pub scale: f32,
    /// Bit 0 is left, bit 1 right, bit 2 middle.
    pub down: u8,
    /// Down edges since the last step, including clicks already released.
    pub pressed: u8,
    pub wheel: i32,
    pub volume: bool,
    pub busy: bool,
    pub tool: Option<Tool>,
    /// Facing for the tool pose, chosen against the current monitor edges.
    pub tool_direction: u8,
}

impl Default for Input {
    fn default() -> Self {
        Self {
            x: 0,
            y: 0,
            scale: 1.0,
            down: 0,
            pressed: 0,
            wheel: 0,
            volume: false,
            busy: false,
            tool: None,
            tool_direction: 4,
        }
    }
}

type Point = (i32, i32);

#[derive(Default, Clone, Copy)]
struct Delta(f32, f32);

impl Delta {
    fn since(input: Input, origin: Point) -> Self {
        // Subtract desktop coordinates before scaling so crossing a DPI
        // boundary never turns the absolute position into a large movement.
        let scale = input.scale.max(1.0);
        Self(
            (i64::from(input.x) - i64::from(origin.0)) as f32 / scale,
            (i64::from(input.y) - i64::from(origin.1)) as f32 / scale,
        )
    }

    fn add(&mut self, other: Self) {
        self.0 += other.0;
        self.1 += other.1;
    }

    fn length(self) -> f32 {
        self.0.hypot(self.1)
    }
}

#[derive(Default)]
struct Travel {
    last: Option<Point>,
    accumulated: Delta,
    speed: f32,
    running: bool,
    moving_for: f32,
    phase: f32,
    direction: u8,
}

impl Travel {
    fn sample(&mut self, input: Input, dt: f32) -> Delta {
        let Some(last) = self.last.replace((input.x, input.y)) else {
            self.direction = 3;
            return Delta::default();
        };
        let d = Delta::since(input, last);
        let t = dt.max(0.001);
        let speed = (d.length() / t).min(5000.0);
        self.speed += (speed - self.speed) * (1.0 - (-t / 0.046).exp());
        self.accumulated.add(d);
        // Integrate slow subpixel travel, reject jitter, and keep stepping
        // briefly between sparsely spaced mouse reports.
        if self.accumulated.length() >= 2.0 {
            let Delta(x, y) = std::mem::take(&mut self.accumulated);
            let sector = y.atan2(x) / std::f32::consts::FRAC_PI_4;
            let turn = (sector - self.direction as f32 + 4.0).rem_euclid(8.0) - 4.0;
            if turn.abs() > 0.60 {
                self.direction = (sector.round() as i8).rem_euclid(8) as u8;
            }
            self.moving_for = 0.11;
            self.running = self.speed > if self.running { 450.0 } else { 720.0 };
        } else {
            self.moving_for = (self.moving_for - dt).max(0.0);
        }
        if self.moving_for > 0.0 {
            let (gait, target) = if self.running {
                (Action::Run, 1050.0)
            } else {
                (Action::Walk, 350.0)
            };
            let rate = (self.speed / target).clamp(0.55, 1.6);
            self.phase = (self.phase + dt * rate / gait.duration()).fract();
        } else {
            self.phase = 0.0;
            self.running = false;
        }
        d
    }
}

/// Count full reversals, not mouse packets. A leg has to travel far enough
/// *back along the previous path* to count, on any monitor and any axis.
#[derive(Default)]
struct Shake {
    leg: Delta,
    returning: Delta,
    seconds: f32,
    turns: u8,
    hard_turns: u8,
}

impl Shake {
    fn sample(&mut self, d: Delta, dt: f32) -> Option<Action> {
        self.seconds += dt;
        if d.length() > 400.0 {
            *self = Self::default();
            return None;
        }
        if self.seconds > 0.24 {
            *self = Self::default();
        }
        self.returning.add(d);
        let dot = self.leg.0 * self.returning.0 + self.leg.1 * self.returning.1;
        let length = self.leg.length();
        if dot >= 0.0 || length < 12.0 {
            self.leg.add(std::mem::take(&mut self.returning));
            return None;
        }
        let back = self.returning.length();
        if back < 10.0 {
            return None;
        }
        if dot < -0.76 * length * back {
            self.turns = self.turns.saturating_add(1);
            self.hard_turns = if length >= 52.0 && self.seconds <= 0.17 {
                self.hard_turns.saturating_add(1)
            } else {
                0
            };
        } else {
            self.turns = 0;
            self.hard_turns = 0;
        }
        self.leg = std::mem::take(&mut self.returning);
        self.seconds = 0.0;
        if self.hard_turns == 3 {
            Some(Action::SpinFall)
        } else if self.turns == 3 {
            Some(Action::Purr)
        } else {
            None
        }
    }
}

const LIE_AT: f32 = 18.0;
const SLEEP_AT: f32 = LIE_AT + Action::LieDown.duration();

fn resting(seconds: f32, direction: u8, playful: bool) -> Pose {
    use Action::*;
    let at = |action: Action, start: f32| {
        let phase = ((seconds - start) / action.duration()).fract();
        Pose::new(action, direction, phase)
    };
    if seconds >= SLEEP_AT {
        return at(Sleep, SLEEP_AT);
    }
    if seconds >= LIE_AT {
        return at(LieDown, LIE_AT);
    }
    if playful {
        for (start, clip) in [(6.0, Meow), (10.0, SideRoll), (14.0, Stretch)] {
            if seconds >= start && seconds < start + clip.duration() {
                return at(clip, start);
            }
        }
    }
    if seconds < 3.0 {
        at(Idle, 0.0)
    } else if playful && seconds >= 14.0 + Stretch.duration() {
        at(Idle, 14.0 + Stretch.duration())
    } else {
        at(Sit, 3.0)
    }
}

#[derive(Default)]
pub struct Motion {
    travel: Travel,
    shake: Shake,
    buttons: u8,
    press_at: Point,
    /// Explicit effects can play to completion over a moving cursor.
    /// Resting clips are sampled separately so any movement interrupts them.
    effect: Option<Pose>,
    extra_roll: bool,
    still: f32,
}

impl Motion {
    pub fn step(&mut self, dt: f32, input: Input, playful: bool) -> Pose {
        let dt = if dt.is_finite() {
            dt.clamp(0.0, 120.0)
        } else {
            0.0
        };
        let delta = self.travel.sample(input, dt);
        let moving = self.travel.moving_for > 0.0;
        let direction = self.travel.direction;
        let previous = self.buttons;
        self.buttons = input.down & 7;
        let presses = (input.pressed | (self.buttons & !previous)) & 7;
        if self.buttons != 0 && (previous & self.buttons == 0 || presses == self.buttons) {
            self.press_at = (input.x, input.y);
            // A release and a fresh press may share one input sample.
            // Keep the cat's breathing phase on pickup.
            self.effect = self.effect.filter(|p| {
                matches!(input.tool, Some(Tool::Resize(axis)) if p.action == Action::Resize(axis))
            });
        }
        let shake = if playful
            && (self.buttons | presses) == 0
            && !input.busy
            && input.tool.is_none()
            && input.wheel == 0
            && !input.volume
        {
            self.shake.sample(delta, dt)
        } else {
            self.shake = Shake::default();
            None
        };

        if let Some(effect) = &mut self.effect {
            let rate = if moving && effect.action == Action::Wake {
                3.2
            } else if effect.action == Action::Brush && (moving || self.buttons != 0) {
                1.8
            } else {
                1.0
            };
            effect.phase += dt * rate / effect.action.duration();
        }
        self.effect = self.interaction(input, presses, shake, playful);
        if let Some(pose) = &mut self.effect
            && let Action::Resize(axis) = pose.action
        {
            let (x, y) = axis.vector();
            let speed = (delta.0 * x + delta.1 * y).abs() / dt.max(0.001);
            let target = if self.buttons != 0 {
                0.58 + 0.42 * (speed / 430.).min(1.)
            } else {
                0.
            };
            let response = if target > pose.pull { 0.052 } else { 0.12 };
            pose.pull += (target - pose.pull) * (1. - (-dt / response).exp());
        }
        if self.effect.is_none() && moving && self.still >= LIE_AT {
            self.effect = Some(Pose::new(Action::Wake, direction, 0.));
        }
        if !matches!(self.effect, Some(p) if p.action == Action::Roll) {
            self.extra_roll = false;
        }
        if let Some(pose) = self.effect {
            self.still = 0.0;
            return pose;
        }
        if moving {
            self.still = 0.0;
            let gait = if self.travel.running {
                Action::Run
            } else {
                Action::Walk
            };
            return Pose::new(gait, direction, self.travel.phase);
        }
        self.still += dt;
        // Preserve sub-frame resolution even when the pointer is left alone
        // for days. Once asleep only the breathing cycle needs a clock.
        if self.still >= SLEEP_AT + Action::Sleep.duration() {
            self.still = SLEEP_AT + (self.still - SLEEP_AT) % Action::Sleep.duration();
        }
        resting(self.still, direction, playful)
    }

    fn interaction(
        &mut self,
        input: Input,
        presses: u8,
        shake: Option<Action>,
        playful: bool,
    ) -> Option<Pose> {
        use Action::*;
        let direction = self.travel.direction;
        let start = |action| Pose::new(action, direction, 0.);
        let looping = |action| {
            let mut p = start(action);
            if let Some(old) = self.effect.filter(|p| p.action == action) {
                p.phase = old.phase.fract();
            }
            p
        };

        // Window capture can transiently expose a different cursor. Only a
        // press on a resize handle can latch its axis. A file drag or text
        // selection passing over that handle keeps its own interaction.
        if let Some(mut pose) = self.effect
            && let Resize(axis) = pose.action
            && (self.buttons != 0 || input.tool == Some(Tool::Resize(axis)))
        {
            pose.phase = pose.phase.fract();
            if input.tool == Some(Tool::Resize(axis)) {
                pose.direction = input.tool_direction;
            }
            return Some(pose);
        }
        if let Some(Tool::Resize(axis)) = input.tool
            && (self.buttons == 0 || self.effect.is_none())
        {
            return Some(Pose::new(Resize(axis), input.tool_direction, 0.));
        }
        // A selection can cross the edge of an input field. Keep its nib
        // on the endpoint until release and never turn it into a file drag.
        if !input.busy {
            let selecting = self.buttons != 0 && self.effect.is_some_and(|p| p.action == Brush);
            let tool = match input.tool {
                Some(Tool::Text) => Some(Brush),
                Some(Tool::ZoomIn(_)) => Some(ZoomIn),
                Some(Tool::ZoomOut(_)) => Some(ZoomOut),
                _ => None,
            };
            if let Some(action) = tool.or(selecting.then_some(Brush)) {
                let mut pose = looping(action);
                pose.direction = if tool.is_some() {
                    input.tool_direction
                } else {
                    self.effect.map_or(4, |previous| previous.direction)
                };
                if presses != 0 {
                    pose.phase = 0.;
                }
                return Some(pose);
            }
        }
        // Once picked up, keep carrying even when crossing the press point.
        if self.buttons != 0
            && (self.effect.is_some_and(|p| p.action == Drag)
                || Delta::since(input, self.press_at).length() >= 4.0)
        {
            return Some(looping(Drag));
        }
        if presses != 0 {
            return Some(start(match presses | self.buttons {
                1 => LeftPaw,
                2 => RightPaw,
                _ => BothPaws,
            }));
        }
        if self.buttons != 0 {
            let mut paw = self.effect?;
            paw.phase = paw.phase.min(0.36);
            return Some(paw);
        }
        if input.busy {
            return Some(looping(Loading));
        }
        if input.wheel != 0 {
            // A negative Win32 wheel delta pulls the top of the wheel
            // towards the user. Keep the same head-on view in both cases.
            let reverse = input.wheel > 0;
            let mut roll = Pose::new(Roll, 2, 0.);
            if let Some(old) = self.effect.filter(|p| p.action == Roll && p.phase < 1.0) {
                roll = old;
                // Bound the queue so a touchpad fling cannot keep the cat
                // rolling for minutes after scrolling has stopped.
                self.extra_roll = true;
            } else {
                self.extra_roll = false;
            }
            roll.set_reverse(reverse);
            return Some(roll);
        }
        if input.volume {
            return Some(looping(Meow));
        }
        if let Some(action) = shake
            && !self
                .effect
                .is_some_and(|p| p.action == SpinFall || p.action == action)
        {
            return Some(start(action));
        }

        let mut p = self.effect?;
        match p.action {
            Drag | Loading | Brush | ZoomIn | ZoomOut | Resize(_) => None,
            SpinFall | Purr if !playful => None,
            Roll if p.phase >= 1.0 && self.extra_roll => {
                self.extra_roll = false;
                p.phase -= 1.0;
                (p.phase < 1.0).then_some(p)
            }
            _ => (p.phase < 1.0).then_some(p),
        }
    }
}
