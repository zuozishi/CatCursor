//! The action catalogue and pose shared by the pointer, preview and exports.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ResizeAxis {
    Vertical,
    Horizontal,
    NwSe,
    NeSw,
}

impl ResizeAxis {
    pub const ALL: [Self; 4] = [Self::Vertical, Self::Horizontal, Self::NwSe, Self::NeSw];

    /// Screen coordinates, with positive y pointing down.
    pub const fn vector(self) -> (f32, f32) {
        use std::f32::consts::FRAC_1_SQRT_2 as D;
        match self {
            Self::Vertical => (0., 1.),
            Self::Horizontal => (1., 0.),
            Self::NwSe => (D, D),
            Self::NeSw => (D, -D),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Action {
    Idle,
    Walk,
    Run,
    Sit,
    Loading,
    LieDown,
    Sleep,
    Wake,
    LeftPaw,
    RightPaw,
    BothPaws,
    Drag,
    SpinFall,
    Purr,
    Stretch,
    Meow,
    Roll,
    SideRoll,
    ZoomIn,
    ZoomOut,
    Brush,
    Resize(ResizeAxis),
}

impl Action {
    pub const ALL: [Action; 25] = [
        Self::Idle,
        Self::Walk,
        Self::Run,
        Self::Sit,
        Self::Loading,
        Self::LieDown,
        Self::Sleep,
        Self::Wake,
        Self::LeftPaw,
        Self::RightPaw,
        Self::BothPaws,
        Self::Drag,
        Self::SpinFall,
        Self::Purr,
        Self::Stretch,
        Self::Meow,
        Self::Roll,
        Self::SideRoll,
        Self::ZoomIn,
        Self::ZoomOut,
        Self::Brush,
        Self::Resize(ResizeAxis::Vertical),
        Self::Resize(ResizeAxis::Horizontal),
        Self::Resize(ResizeAxis::NwSe),
        Self::Resize(ResizeAxis::NeSw),
    ];

    pub const fn duration(self) -> f32 {
        match self {
            Self::Idle => 3.2,
            Self::Walk => 0.72,
            Self::Run => 0.42,
            Self::Sit => 2.6,
            Self::Loading => 0.95,
            Self::LieDown => 0.90,
            Self::Sleep => 2.8,
            Self::Wake => 1.0,
            Self::LeftPaw | Self::RightPaw | Self::BothPaws => 0.36,
            Self::Drag => 0.56,
            Self::SpinFall => 1.44,
            Self::Purr => 1.50,
            Self::Stretch => 1.60,
            Self::Meow => 1.05,
            Self::Roll => 0.70,
            Self::SideRoll => 1.36,
            Self::ZoomIn | Self::ZoomOut => 2.4,
            Self::Brush => 2.0,
            Self::Resize(_) => 1.8,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Idle => "站立",
            Self::Walk => "走路",
            Self::Run => "奔跑",
            Self::Sit => "坐下",
            Self::Loading => "加载",
            Self::LieDown => "趴下",
            Self::Sleep => "睡觉",
            Self::Wake => "醒来",
            Self::LeftPaw => "左爪",
            Self::RightPaw => "右爪",
            Self::BothPaws => "双爪",
            Self::Drag => "拖拽",
            Self::SpinFall => "转晕摔倒",
            Self::Purr => "开心呼噜",
            Self::Stretch => "伸懒腰",
            Self::Meow => "喵呜",
            Self::Roll => "团身滚动",
            Self::SideRoll => "横向打滚",
            Self::ZoomIn => "放大",
            Self::ZoomOut => "缩小",
            Self::Brush => "毛笔",
            Self::Resize(ResizeAxis::Vertical) => "垂直调整",
            Self::Resize(ResizeAxis::Horizontal) => "水平调整",
            Self::Resize(ResizeAxis::NwSe) => "左上至右下",
            Self::Resize(ResizeAxis::NeSw) => "右上至左下",
        }
    }

    pub const fn is_tool(self) -> bool {
        matches!(
            self,
            Self::ZoomIn | Self::ZoomOut | Self::Brush | Self::Resize(_)
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub action: Action,
    pub phase: f32,
    /// Clockwise in screen coordinates. 0 = right, 2 = facing us, 6 = away.
    pub direction: u8,
    pub reverse: bool,
    /// Normalized tension on the measuring tape, independent of breathing.
    pub pull: f32,
}

impl Pose {
    /// A forward-playing pose with no tension on the measuring tape.
    /// One complete animation cycle spans phase 0.0 to 1.0.
    pub const fn new(action: Action, direction: u8, phase: f32) -> Self {
        Self {
            action,
            direction,
            phase,
            reverse: false,
            pull: 0.,
        }
    }

    /// Keep the current frame when the wheel or its preview changes direction.
    pub fn set_reverse(&mut self, reverse: bool) {
        if self.reverse != reverse {
            self.phase = (1. - self.phase).fract();
            self.reverse = reverse;
        }
    }

    pub fn forward_phase(self) -> f32 {
        if self.reverse {
            1. - self.phase
        } else {
            self.phase
        }
        .rem_euclid(1.)
    }
}
