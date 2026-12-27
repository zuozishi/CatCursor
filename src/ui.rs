//! GPUI Kit settings window. The large preview never drives the system cursor.
mod preview;
mod stage;

use std::{
    rc::{Rc, Weak},
    sync::Arc,
    time::Duration,
};

use gpui_kit::{
    assets::{IconName, icon_assets},
    base::Button,
    component::{
        Disableable as _, Icon, Sizable as _, ThemeMode,
        slider::{Slider, SliderEvent, SliderState},
        switch::Switch,
    },
    prelude::FluentBuilder as _,
    *,
};

use crate::windows::{
    startup,
    tray::{Event, Tray},
};
use crate::{Settings, Shared, Theme, art};
use preview::{Preview, image_for_gpui};

icon_assets!(
    Icons,
    [
        ArrowUpLeft,
        ArrowUp,
        ArrowUpRight,
        ArrowLeft,
        ArrowRight,
        ArrowDownLeft,
        ArrowDown,
        ArrowDownRight,
        MoveVertical,
        MoveHorizontal,
        MoveDiagonal2,
        MoveDiagonal,
        Pause,
        Play,
        StepBack,
        StepForward,
        Check,
        PawPrint,
        Bone,
        Mouse,
        Moon,
        Power,
        Volume2,
        Keyboard,
    ]
);

const INK: u32 = 0x312c26;
const MUTED: u32 = 0x736858;
const LINE: u32 = 0xe9e3d9;
const STAGE: u32 = 0xfff6e4;
const HONEY: u32 = 0xffc447;
const AMBER: u32 = 0xe89b15;

pub fn run(shared: Shared, at_login: bool) {
    let app = gpui_kit::application()
        .with_assets(Icons)
        .with_quit_mode(QuitMode::Explicit);
    let (tx, rx) = async_channel::unbounded();
    if !at_login {
        let _ = tx.try_send(Event::Open);
    }
    let tray = Tray::install(shared.clone(), tx).ok().map(Rc::new);
    if at_login && tray.is_none() {
        return;
    }
    let controller = tray.as_ref().map(Rc::downgrade).unwrap_or_default();
    app.run(move |cx| {
        gpui_kit::init(cx);
        component::Theme::change(ThemeMode::Light, None, cx);
        cx.set_cursor_hide_mode(CursorHideMode::Never);
        // Wait for an explicit open request at login. No settings HWND,
        // preview task or taskbar button exists until that first request.
        cx.spawn(async move |cx| {
            while let Ok(event) = rx.recv().await {
                if matches!(event, Event::Exit) {
                    shared.quit();
                    cx.update(|cx| cx.quit());
                    break;
                }
                let opening = cx.update(|cx| {
                    if let Some(existing) = cx.windows().first() {
                        let _ = existing.update(cx, |_, window, _| window.activate_window());
                        return None;
                    }
                    let shared = shared.clone();
                    let tray = controller.clone();
                    Some(gpui_kit::open_window(
                        window_options(cx),
                        cx,
                        move |window, cx| {
                            crate::windows::prepare_panel(window);
                            let controller = tray.clone();
                            // Closing settings is silent. Quit only when there
                            // is no tray through which to reopen or exit.
                            window.on_window_should_close(cx, move |_, cx| {
                                if !controller.upgrade().is_some_and(|tray| tray.registered()) {
                                    cx.quit();
                                }
                                true
                            });
                            cx.new(|cx| Panel::new(shared, tray, window, cx))
                        },
                    ))
                });
                if let Some(opening) = opening
                    && let Err(error) = opening.await
                {
                    eprintln!("无法打开设置窗口 {error}");
                    cx.update(|cx| cx.quit());
                    break;
                }
            }
        })
        .detach();
    });
    drop(tray);
}

fn window_options(cx: &App) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::centered(None, size(px(792.), px(548.)), cx)),
        titlebar: Some(TitlebarOptions {
            title: Some("CatCursor".into()),
            ..Default::default()
        }),
        is_resizable: false,
        ..Default::default()
    }
}

struct Panel {
    shared: Shared,
    tray: Weak<Tray>,
    shortcut: Option<&'static str>,
    settings: Settings,
    status: (bool, Option<String>),
    autostart: bool,
    startup_error: Option<&'static str>,
    size: Entity<SliderState>,
    preview: Entity<Preview>,
    avatars: [Arc<RenderImage>; Theme::ALL.len()],
}

fn row() -> Div {
    div().flex().items_center().justify_between()
}

fn column() -> Div {
    div().flex().flex_col()
}

fn icon(name: IconName, side: f32) -> Icon {
    Icon::new(name).size(px(side))
}

fn button(id: impl Into<ElementId>, label: &'static str) -> Button {
    Button::new(id)
        .accessibility_label(label)
        .cursor_pointer()
        .border_1()
        .border_color(transparent_black())
        .focus_visible(|s| s.border_color(rgb(INK)))
        .hover(|s| s.bg(rgb(0xffebc1)))
        .active(|s| s.bg(rgb(0xffdb8b)))
}

impl Panel {
    fn new(shared: Shared, tray: Weak<Tray>, window: &Window, cx: &mut Context<Self>) -> Self {
        let settings = shared.settings();
        let registration = if shared.is_preview() {
            Ok(false)
        } else {
            startup::enabled()
        };
        let size = cx.new(|_| {
            SliderState::new()
                .min(Settings::MIN_SIZE as f32)
                .max(Settings::MAX_SIZE as f32)
                .step(1.)
                .default_value(settings.size as f32)
        });
        cx.subscribe(&size, |this, _, event, cx| {
            if let SliderEvent::Change(value) = event {
                this.update_setting(cx, |s| s.size = value.end().round() as u32);
            }
        })
        .detach();

        // Pick up global shortcut changes and any cursor startup errors.
        cx.spawn(async move |view, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(333))
                    .await;
                if view.update(cx, |this, cx| this.sync(cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        Self {
            startup_error: registration.is_err().then_some("无法读取开机启动设置"),
            autostart: registration.unwrap_or(false),
            status: shared.status(),
            shortcut: shared.shortcut(),
            shared,
            tray,
            settings,
            size,
            preview: cx.new(|cx| Preview::new(settings.theme, window, cx)),
            avatars: Theme::ALL.map(|theme| image_for_gpui(art::avatar(theme, 128))),
        }
    }

    fn sync(&mut self, cx: &mut Context<Self>) {
        let settings = self.shared.settings();
        let status = self.shared.status();
        if settings.theme != self.settings.theme {
            self.preview
                .update(cx, |preview, _| preview.theme = settings.theme);
        }
        let shortcut = self.shared.shortcut();
        if settings != self.settings || status != self.status || shortcut != self.shortcut {
            self.shortcut = shortcut;
            self.settings = settings;
            self.status = status;
            cx.notify();
        }
    }

    fn update_setting(&mut self, cx: &mut Context<Self>, edit: impl FnOnce(&mut Settings)) {
        self.shared.update(edit);
        self.sync(cx);
    }

    fn set_autostart(&mut self, enabled: bool, cx: &mut Context<Self>) {
        if self.shared.is_preview() {
            return;
        }
        match startup::set_enabled(enabled) {
            Ok(()) => {
                self.autostart = enabled;
                self.startup_error = None;
            }
            Err(e) => {
                self.startup_error = Some(if e.kind() == std::io::ErrorKind::AlreadyExists {
                    "已存在其他同名启动项"
                } else {
                    "无法更改开机启动设置"
                });
            }
        }
        cx.notify();
    }

    fn themes(&self, cx: &Context<Self>) -> Div {
        row().children(Theme::ALL.into_iter().enumerate().map(|(i, theme)| {
            let selected = self.settings.theme == theme;
            button(("theme", i), theme.label())
                .flex_col()
                .gap(px(6.))
                .w(px(76.))
                .py(px(5.))
                .rounded(px(12.))
                .aria_selected(selected)
                .when(selected, |b| b.font_weight(FontWeight::BOLD))
                .child(
                    div()
                        .relative()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(64.))
                        .rounded_full()
                        .bg(rgb(if selected { 0xffe2a1 } else { 0xf4f1ec }))
                        .child(img(self.avatars[i].clone()).size(px(56.)))
                        .when(selected, |avatar| {
                            avatar.child(
                                div()
                                    .absolute()
                                    .bottom(px(0.))
                                    .right(px(-1.))
                                    .size(px(20.))
                                    .rounded_full()
                                    .bg(rgb(HONEY))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(icon(IconName::Check, 14.)),
                            )
                        }),
                )
                .child(theme.label())
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.update_setting(cx, |s| s.theme = theme);
                    if let Some(tray) = this.tray.upgrade() {
                        tray.refresh();
                    }
                }))
        }))
    }

    fn settings(&self, cx: &Context<Self>) -> Div {
        let settings = self.settings;
        let (active, error) = &self.status;
        let status = match (settings.enabled, *active) {
            (true, true) => "移出窗口即可使用",
            (true, false) => "正在启用…",
            (false, true) => "正在恢复系统光标…",
            (false, false) => "正在使用系统光标",
        };
        let separator = || div().h(px(1.)).w_full().bg(rgb(LINE));
        let toggle = |name, label, checked, update: fn(&mut Settings, bool)| {
            row()
                .child(row().gap(px(10.)).child(icon(name, 17.)).child(label))
                .child(
                    Switch::new(label)
                        .accessibility_label(label)
                        .color(rgb(AMBER))
                        .checked(checked)
                        .on_change(cx.listener(move |this, &value, _, cx| {
                            this.update_setting(cx, |s| update(s, value));
                        })),
                )
        };
        column()
            .h_full()
            .w(px(312.))
            .px(px(28.))
            .py(px(25.))
            .bg(rgb(0xfffefa))
            .justify_between()
            .child(
                column()
                    .gap(px(5.))
                    .child(
                        row()
                            .child(
                                div()
                                    .text_size(px(19.))
                                    .font_weight(FontWeight::BOLD)
                                    .child("猫猫光标"),
                            )
                            .child(
                                Switch::new("enabled")
                                    .large()
                                    .color(rgb(AMBER))
                                    .accessibility_label("启用猫猫光标")
                                    .checked(settings.enabled)
                                    .on_change(cx.listener(|this, _, _, cx| {
                                        this.shared.toggle();
                                        this.sync(cx);
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(rgb(if error.is_some() { 0xb03d21 } else { MUTED }))
                            .child(error.clone().unwrap_or_else(|| status.into())),
                    ),
            )
            .child(separator())
            .child(
                column()
                    .gap(px(9.))
                    .child(div().font_weight(FontWeight::BOLD).child("猫咪主题"))
                    .child(self.themes(cx)),
            )
            .child(
                column()
                    .gap(px(7.))
                    .child(
                        row()
                            .child(div().font_weight(FontWeight::BOLD).child("光标大小"))
                            .child(
                                div()
                                    .text_color(rgb(MUTED))
                                    .child(format!("{} px", settings.size)),
                            ),
                    )
                    .child(
                        div().flex().px(px(7.)).h(px(24.)).child(
                            Slider::new(&self.size)
                                .bg(rgb(AMBER))
                                .text_color(rgb(INK))
                                .accessibility_label("光标大小"),
                        ),
                    ),
            )
            .child(separator())
            .child(toggle(
                IconName::Moon,
                "摇晃与闲置互动",
                settings.playful,
                |s, v| s.playful = v,
            ))
            .child(toggle(
                IconName::Volume2,
                "喵叫声",
                settings.sound,
                |s, v| s.sound = v,
            ))
            .child(
                row()
                    .child(
                        row()
                            .gap(px(10.))
                            .child(icon(IconName::Power, 17.))
                            .child("开机启动"),
                    )
                    .child(
                        Switch::new("autostart")
                            .accessibility_label("开机启动，登录后仅在托盘运行")
                            .color(rgb(AMBER))
                            .checked(self.autostart)
                            .disabled(self.shared.is_preview())
                            .on_change(
                                cx.listener(|this, &value, _, cx| this.set_autostart(value, cx)),
                            ),
                    ),
            )
            .children(self.startup_error.map(|error| {
                div()
                    .text_size(px(12.))
                    .text_color(rgb(0xb03d21))
                    .child(error)
            }))
            .child(separator())
            .child(column().gap(px(9.)).children(self.shortcut.map(|shortcut| {
                row()
                    .text_size(px(13.))
                    .child("切换光标")
                    .child(
                        row()
                            .gap(px(4.))
                            .children(["Ctrl", "Alt", shortcut].map(|key| {
                                div()
                                    .text_size(px(12.))
                                    .px(px(6.))
                                    .py(px(2.))
                                    .bg(rgb(0xf6f3ed))
                                    .rounded(px(5.))
                                    .child(key)
                            })),
                    )
            })))
    }
}

impl Render for Panel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .size_full()
            .font_family("Microsoft YaHei UI")
            .text_size(px(14.))
            .text_color(rgb(INK))
            .child(self.stage(cx))
            .child(self.settings(cx))
    }
}
