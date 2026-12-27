//! Playback controls and action picker for the settings preview.
use super::{AMBER, HONEY, INK, MUTED, Panel, STAGE, button, column, icon, row};
use crate::motion::{Action, Pose, ResizeAxis};
use gpui_kit::{assets::IconName, prelude::FluentBuilder as _, *};

impl Panel {
    fn playback(&self, cx: &Context<Self>) -> Div {
        let preview = self.preview.read(cx);
        let (play, label) = if preview.playing {
            (IconName::Pause, "暂停预览")
        } else {
            (IconName::Play, "播放预览")
        };
        let controls = [
            (-1, IconName::StepBack, "上一帧"),
            (0, play, label),
            (1, IconName::StepForward, "下一帧"),
        ];
        row()
            .gap(px(4.))
            .children(controls.map(|(step, glyph, label)| {
                button(("playback", (step + 1) as usize), label)
                    .size(px(32.))
                    .rounded_full()
                    .when(step == 0, |b| {
                        b.bg(rgb(INK))
                            .text_color(rgb(0xffffff))
                            .hover(|s| s.bg(rgb(0x564939)))
                            .active(|s| s.bg(rgb(0x766551)))
                            .focus_visible(|s| s.border_color(rgb(AMBER)))
                    })
                    .child(icon(glyph, 16.))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.preview.update(cx, |preview, _| {
                            if step == 0 {
                                preview.playing = !preview.playing;
                            } else {
                                preview.step(step);
                            }
                        });
                        cx.notify();
                    }))
            }))
            .child(
                button("speed", "切换预览速度")
                    .h(px(30.))
                    .w(px(54.))
                    .rounded_full()
                    .text_size(px(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .aria_value(format!("{} 倍速", preview.speed))
                    .child(format!("{}×", preview.speed))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.preview.update(cx, |preview, _| {
                            preview.speed = if preview.speed <= 0.25 {
                                1.
                            } else {
                                preview.speed * 0.5
                            };
                        });
                        cx.notify();
                    })),
            )
            .child(
                button("show-bones", "显示或隐藏动作骨架")
                    .size(px(32.))
                    .rounded_full()
                    .aria_selected(preview.guides)
                    .when(preview.guides, |b| b.bg(rgb(HONEY)))
                    .child(icon(IconName::Bone, 17.))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.preview
                            .update(cx, |preview, _| preview.guides = !preview.guides);
                        cx.notify();
                    })),
            )
    }

    fn directions(&self, cx: &Context<Self>) -> Div {
        use IconName::*;
        let preview = self.preview.read(cx);
        if preview.pose.action.is_tool() {
            return div();
        }
        if preview.pose.action == Action::Roll {
            let wheel = [
                (true, ArrowUp, "滚轮向上，向屏幕内翻滚"),
                (false, ArrowDown, "滚轮向下，向屏幕外翻滚"),
            ];
            return column()
                .gap(px(4.))
                .children(wheel.map(|(reverse, glyph, label)| {
                    let selected = preview.pose.reverse == reverse;
                    button(("wheel", reverse as usize), label)
                        .size(px(30.))
                        .rounded_full()
                        .aria_selected(selected)
                        .text_color(rgb(MUTED))
                        .when(selected, |b| b.bg(rgb(HONEY)).text_color(rgb(INK)))
                        .child(icon(glyph, 16.))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.preview.update(cx, |preview, _| {
                                preview.pose.set_reverse(reverse);
                            });
                            cx.notify();
                        }))
                }));
        }
        let arrows = [
            Some((5, ArrowUpLeft, "朝左上")),
            Some((6, ArrowUp, "朝上")),
            Some((7, ArrowUpRight, "朝右上")),
            Some((4, ArrowLeft, "朝左")),
            None,
            Some((0, ArrowRight, "朝右")),
            Some((3, ArrowDownLeft, "朝左下")),
            Some((2, ArrowDown, "朝下")),
            Some((1, ArrowDownRight, "朝右下")),
        ];
        column().gap(px(2.)).children(arrows.chunks(3).map(|line| {
            row().gap(px(2.)).children(line.iter().map(|arrow| {
                let Some((dir, glyph, label)) = *arrow else {
                    return div()
                        .size(px(28.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(div().size(px(5.)).rounded_full().bg(rgb(MUTED)))
                        .into_any_element();
                };
                let selected = dir == preview.pose.direction;
                button(("direction", dir as usize), label)
                    .size(px(28.))
                    .rounded_full()
                    .text_color(rgb(MUTED))
                    .aria_selected(selected)
                    .when(selected, |b| b.bg(rgb(HONEY)).text_color(rgb(INK)))
                    .child(icon(glyph, 16.))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.preview.update(cx, |preview, _| {
                            preview.pose.direction = dir;
                        });
                        cx.notify();
                    }))
                    .into_any_element()
            }))
        }))
    }

    fn actions(&self, cx: &Context<Self>) -> Div {
        use Action::*;
        let actions: [&[Action]; 4] = [
            &[Idle, Walk, Run, Sit, LieDown, Sleep, Wake],
            &[LeftPaw, RightPaw, BothPaws, Drag, Brush, ZoomIn, ZoomOut],
            &[Loading, Meow, Stretch, Purr, SpinFall, Roll, SideRoll],
            &ResizeAxis::ALL.map(Resize),
        ];
        let current = self.preview.read(cx).pose.action;
        column().gap(px(4.)).children(actions.map(|line| {
            row()
                .gap(px(3.))
                .children(line.iter().copied().map(|action| {
                    let selected = action == current;
                    button(action.label(), action.label())
                        .flex_1()
                        .h(px(32.))
                        .rounded_full()
                        .text_size(px(13.))
                        .aria_selected(selected)
                        .when(selected, |b| {
                            b.bg(rgb(HONEY))
                                .font_weight(FontWeight::BOLD)
                                .hover(|s| s.bg(rgb(HONEY)))
                        })
                        .map(|b| match action {
                            Resize(axis) => b.child(icon(
                                match axis {
                                    ResizeAxis::Vertical => IconName::MoveVertical,
                                    ResizeAxis::Horizontal => IconName::MoveHorizontal,
                                    ResizeAxis::NwSe => IconName::MoveDiagonal2,
                                    ResizeAxis::NeSw => IconName::MoveDiagonal,
                                },
                                19.,
                            )),
                            _ => b.child(action.label()),
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.preview.update(cx, |preview, _| {
                                preview.pose = Pose::new(action, preview.pose.direction, 0.);
                                preview.playing = true;
                            });
                            if action == Action::Meow && this.settings.sound {
                                this.active_pet.play_sound();
                            }
                            cx.notify();
                        }))
                }))
        }))
    }

    pub(super) fn stage(&self, cx: &Context<Self>) -> Div {
        let pose = self.preview.read(cx).pose;
        let action = pose.action;
        let trigger = match action {
            Action::Idle => "停止移动",
            Action::Walk => "慢速移动",
            Action::Run => "快速移动",
            Action::Sit | Action::LieDown | Action::Sleep => "静置鼠标",
            Action::Loading => "系统忙碌",
            Action::Wake => "睡眠时移动",
            Action::LeftPaw => "鼠标左键",
            Action::RightPaw => "鼠标右键",
            Action::BothPaws => "鼠标中键",
            Action::Drag => "按住并移动",
            Action::SpinFall => "用力摇晃",
            Action::Purr => "轻轻摇晃",
            Action::Stretch | Action::SideRoll => "闲置互动",
            Action::Meow => "音量键",
            Action::Roll if pose.reverse => "滚轮向上",
            Action::Roll => "滚轮向下",
            Action::Brush => "文本选择指针",
            Action::ZoomIn => "放大指针",
            Action::ZoomOut => "缩小指针",
            Action::Resize(ResizeAxis::Horizontal) => "调整宽度",
            Action::Resize(ResizeAxis::Vertical) => "调整高度",
            Action::Resize(ResizeAxis::NwSe) => "调整左上角或右下角",
            Action::Resize(ResizeAxis::NeSw) => "调整右上角或左下角",
        };
        column()
            .flex_1()
            .h_full()
            .bg(rgb(STAGE))
            .px(px(23.))
            .py(px(23.))
            .child(
                row()
                    .px(px(5.))
                    .child(
                        row()
                            .gap(px(9.))
                            .text_size(px(18.))
                            .font_weight(FontWeight::BOLD)
                            .child(icon(IconName::PawPrint, 21.))
                            .child("动作预览"),
                    )
                    .child(
                        row()
                            .gap(px(6.))
                            .text_size(px(13.))
                            .text_color(rgb(MUTED))
                            .child(icon(
                                if action == Action::Meow {
                                    IconName::Keyboard
                                } else {
                                    IconName::Mouse
                                },
                                15.,
                            ))
                            .child(trigger),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .relative()
                    .pb(px(23.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(self.preview.clone())
                    .child(
                        div()
                            .absolute()
                            .bottom(px(16.))
                            .left(px(2.))
                            .child(self.playback(cx)),
                    )
                    .child(
                        div()
                            .absolute()
                            .bottom(px(16.))
                            .right(px(2.))
                            .child(self.directions(cx)),
                    ),
            )
            .child(self.actions(cx))
    }
}
