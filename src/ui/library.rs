use super::*;

const PAGE: usize = 4;
type Avatar = (Arc<Pet>, Arc<RenderImage>);

fn tool(label: &'static str, glyph: IconName) -> Button {
    button(label, label)
        .size(px(27.))
        .rounded(px(6.))
        .child(icon(glyph, 16.))
}

impl Panel {
    pub(super) fn load_avatars(shared: &Shared) -> Vec<Avatar> {
        shared
            .pets()
            .into_iter()
            .map(|p| {
                let image = image_for_gpui(p.avatar(120));
                (p, image)
            })
            .collect()
    }

    pub(super) fn page_for(avatars: &[Avatar], active: &Pet) -> usize {
        avatars
            .iter()
            .position(|(p, _)| p.id == active.id)
            .unwrap_or(0)
            / PAGE
    }

    fn finish_edit(
        &mut self,
        result: Result<(), &'static str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.importing = false;
        self.pack_error = result.err();
        if result.is_ok() {
            for (_, image) in self.avatars.drain(..) {
                let _ = window.drop_image(image);
            }
            self.avatars = Self::load_avatars(&self.shared);
            self.page = Self::page_for(&self.avatars, &self.shared.snapshot().1);
            self.sync(cx);
            if let Some(tray) = self.tray.upgrade() {
                tray.refresh();
            }
        }
        cx.notify();
    }

    fn import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("导入宠物资源包 (.catpet)".into()),
        });
        let shared = self.shared.clone();
        self.importing = true;
        self.pack_error = None;
        cx.notify();
        cx.spawn_in(window, async move |view, cx| {
            let result = match picker.await {
                Ok(Ok(Some(paths))) if !paths.is_empty() => {
                    cx.background_executor()
                        .spawn(async move { shared.import_pack(&paths[0]) })
                        .await
                }
                Ok(Ok(_)) => {
                    let _ = view.update(cx, |this, cx| {
                        this.importing = false;
                        cx.notify();
                    });
                    return;
                }
                _ => Err("无法打开文件选择器"),
            };
            let _ = view.update_in(cx, |this, window, cx| this.finish_edit(result, window, cx));
        })
        .detach();
    }

    fn confirm_remove(&self, window: &mut Window, cx: &mut Context<Self>) {
        let pet = self.active_pet.clone();
        let detail = if pet.is_preset() {
            "稍后可以恢复预设。"
        } else {
            "仅删除应用中的资源包副本，保留原文件。"
        };
        let answer = window.prompt(
            PromptLevel::Warning,
            &format!("删除「{}」？", pet.name),
            Some(detail),
            &[PromptButton::cancel("取消"), PromptButton::ok("删除")],
            cx,
        );
        cx.spawn_in(window, async move |view, cx| {
            if let Ok(1) = answer.await {
                let _ = view.update_in(cx, |this, window, cx| {
                    this.finish_edit(this.shared.remove_pet(&pet.id), window, cx);
                });
            }
        })
        .detach();
    }

    pub(super) fn library(&self, cx: &Context<Self>) -> Div {
        let pages = self.avatars.len().div_ceil(PAGE);
        let current_visible = self.page == Self::page_for(&self.avatars, &self.active_pet);
        let tools = row()
            .gap(px(3.))
            .when(pages > 1, |r| {
                r.child(tool("上一页", IconName::ChevronLeft).on_click(cx.listener(
                    move |this, _, _, cx| {
                        this.page = (this.page + pages - 1) % pages;
                        cx.notify();
                    },
                )))
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(rgb(MUTED))
                        .child(format!("{}/{}", self.page + 1, pages)),
                )
                .child(tool("下一页", IconName::ChevronRight).on_click(cx.listener(
                    move |this, _, _, cx| {
                        this.page = (this.page + 1) % pages;
                        cx.notify();
                    },
                )))
            })
            .when(self.shared.has_hidden_presets(), |r| {
                r.child(
                    tool("恢复预设", IconName::RotateCcw)
                        .disabled(self.importing)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.finish_edit(this.shared.restore_presets(), window, cx);
                        })),
                )
            })
            .when(current_visible && self.avatars.len() > 1, |r| {
                r.child(
                    tool("删除选中宠物", IconName::Trash)
                        .disabled(self.importing)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.confirm_remove(window, cx);
                        })),
                )
            })
            .child(
                tool("导入宠物资源包", IconName::Plus)
                    .bg(rgb(0xffe2a1))
                    .disabled(self.importing)
                    .on_click(cx.listener(|this, _, window, cx| this.import(window, cx))),
            );
        let pets = self
            .avatars
            .iter()
            .enumerate()
            .skip(self.page * PAGE)
            .take(PAGE)
            .map(|(i, (pet, image))| {
                let selected = self.active_pet.id == pet.id;
                let id = pet.id.clone();
                button(("pet", i), pet.name.clone())
                    .flex_col()
                    .gap(px(4.))
                    .w(px(66.))
                    .py(px(4.))
                    .rounded(px(10.))
                    .aria_selected(selected)
                    .when(selected, |b| b.font_weight(FontWeight::BOLD))
                    .child(
                        div()
                            .relative()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(54.))
                            .rounded_full()
                            .bg(rgb(if selected { 0xffe2a1 } else { 0xf4f1ec }))
                            .child(img(image.clone()).size(px(49.)))
                            .when(selected, |avatar| {
                                avatar.child(
                                    div()
                                        .absolute()
                                        .bottom(px(0.))
                                        .right(px(-1.))
                                        .size(px(18.))
                                        .rounded_full()
                                        .bg(rgb(HONEY))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(icon(IconName::Check, 13.)),
                                )
                            }),
                    )
                    .child(
                        div()
                            .max_w(px(62.))
                            .truncate()
                            .text_size(px(13.))
                            .child(pet.name.clone()),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.pack_error = this.shared.select_pet(&id).err();
                        this.sync(cx);
                        if let Some(tray) = this.tray.upgrade() {
                            tray.refresh();
                        }
                        cx.notify();
                    }))
            });
        column()
            .gap(px(4.))
            .child(
                row()
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .child(if self.importing {
                                "正在导入…"
                            } else {
                                "我的宠物"
                            }),
                    )
                    .child(tools),
            )
            .child(div().flex().children(pets))
            .children(self.pack_error.map(|message| {
                div()
                    .text_size(px(12.))
                    .text_color(rgb(0xb03d21))
                    .child(message)
            }))
    }
}
