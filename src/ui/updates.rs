use super::*;

impl Panel {
    pub(super) fn updates(&self, cx: &Context<Self>) -> Div {
        let preview = self.shared.is_preview();
        let (label, glyph) = match &self.update_status {
            Status::Idle => ("检查更新".into(), IconName::RefreshCw),
            Status::Checking => ("正在检查…".into(), IconName::RefreshCw),
            Status::Current => ("已是最新版".into(), IconName::Check),
            Status::Available(update) if preview => {
                (format!("发现 v{}", update.version), IconName::Download)
            }
            Status::Available(update) => (format!("下载 v{}", update.version), IconName::Download),
            Status::Downloading(percent) => (format!("下载中 {percent}%"), IconName::Download),
            Status::Ready(update) => (
                format!("重启更新至 v{}", update.version),
                IconName::RefreshCw,
            ),
            Status::Failed(_) => ("重试".into(), IconName::RefreshCw),
        };
        let busy = matches!(
            self.update_status,
            Status::Checking | Status::Downloading(_)
        ) || (preview && matches!(self.update_status, Status::Available(_)));
        let version = match self.update_status {
            Status::Failed(error) => error,
            _ => concat!("v", env!("CARGO_PKG_VERSION")),
        };
        column()
            .gap(px(3.))
            .text_size(px(12.))
            .child(
                row()
                    .child(
                        div()
                            .text_color(rgb(if matches!(self.update_status, Status::Failed(_)) {
                                0xb03d21
                            } else {
                                MUTED
                            }))
                            .child(version),
                    )
                    .child(
                        button("update", label.clone())
                            .gap(px(5.))
                            .px(px(7.))
                            .h(px(28.))
                            .rounded(px(6.))
                            .disabled(busy)
                            .when(
                                matches!(
                                    self.update_status,
                                    Status::Ready(_) | Status::Available(_)
                                ),
                                |b| b.bg(rgb(0xffe2a1)),
                            )
                            .child(icon(glyph, 14.))
                            .child(label)
                            .on_click(cx.listener(|this, _, _, cx| {
                                match this.update_status {
                                    Status::Available(_) if !this.shared.is_preview() => {
                                        this.updater.start_download()
                                    }
                                    Status::Ready(_) if !this.shared.is_preview() => {
                                        if this.updater.restart() {
                                            this.shared.quit();
                                            cx.quit();
                                            return;
                                        }
                                    }
                                    _ => this.updater.check(),
                                }
                                this.sync(cx);
                            })),
                    ),
            )
            .when_some(
                if let Status::Downloading(pct) = self.update_status {
                    Some(pct)
                } else {
                    None
                },
                |bar, pct| {
                    bar.child(
                        div().w_full().h(px(4.)).rounded_full().bg(rgb(LINE)).child(
                            div()
                                .h_full()
                                .w(relative(pct as f32 / 100.))
                                .rounded_full()
                                .bg(rgb(AMBER)),
                        ),
                    )
                },
            )
    }
}
