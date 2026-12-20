use std::collections::HashMap;

use gpui_kit::assets::IconName;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{Input, InputState, Textarea, TextareaState},
    scroll::ScrollableElement as _,
    tab::{Tab, TabBar},
    v_flex,
};
use gpui_kit::{
    AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window, div, prelude::FluentBuilder as _, px,
};

use crate::data::CFG_PRESETS;
use crate::data::cfg_modules::{
    KaomojiChatChannel, analyze_cfg_content, create_custom_kaomoji_preset,
    remove_line_range_from_cfg, sanitize_cs2_say_text, upsert_module_in_cfg,
};
use crate::models::{CfgFileInfo, CfgProfileId, CommunityId};
use crate::ui::LauncherApp;

pub struct CfgManagerState {
    pub profile: CfgProfileId,
    pub cfg_dir: String,
    pub files: Vec<CfgFileInfo>,
    pub active_file: String,
    pub active_file_path: String,
    pub dirty: bool,
    pub saving: bool,
    pub status_msg: Option<(bool, String)>,
    pub user_keys_found: bool,
    pub user_key_bindings: HashMap<String, String>,
    pub selected_category: String,
    pub kaomoji_channel: KaomojiChatChannel,

    pub editor_state: Entity<TextareaState>,
    pub preset_search_input: Entity<InputState>,
    pub key_bind_input: Entity<InputState>,
    pub kaomoji_text_input: Entity<InputState>,
    pub new_file_input: Entity<InputState>,
}

impl CfgManagerState {
    pub fn new(comm: CommunityId, window: &mut Window, cx: &mut Context<LauncherApp>) -> Self {
        let profile = match comm {
            CommunityId::Fys => CfgProfileId::Fys,
            _ => CfgProfileId::Exg,
        };
        let editor_state = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder("// 在此编辑 autoexec.cfg 或从右侧预设库一键插入模块...")
        });
        let preset_search_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("搜索 246 条预设指令或关键词..."));
        let key_bind_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("按键如 h / f4 / mouse4")
                .default_value("h")
        });
        let kaomoji_text_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("输入自定义颜文字或喊话内容，例如 (ง •̀_•́)ง 冲呀！")
        });
        let new_file_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("新建文件名如 ze.cfg"));

        Self {
            profile,
            cfg_dir: String::new(),
            files: Vec::new(),
            active_file: "autoexec.cfg".to_string(),
            active_file_path: String::new(),
            dirty: false,
            saving: false,
            status_msg: None,
            user_keys_found: false,
            user_key_bindings: HashMap::new(),
            selected_category: "全部".to_string(),
            kaomoji_channel: KaomojiChatChannel::Say,
            editor_state,
            preset_search_input,
            key_bind_input,
            kaomoji_text_input,
            new_file_input,
        }
    }
}

pub fn render_cfg_manager_view(
    app: &LauncherApp,
    _window: &mut Window,
    cx: &mut Context<LauncherApp>,
) -> impl IntoElement {
    let theme = cx.theme();
    let st = &app.cfg_state;
    let content = st.editor_state.read(cx).value().to_string();
    let analysis = analyze_cfg_content(&content, &CFG_PRESETS, st.profile);

    let profile_idx = match st.profile {
        CfgProfileId::Exg => 0,
        CfgProfileId::Fys => 1,
    };
    let profile_str = match st.profile {
        CfgProfileId::Exg => "exg",
        CfgProfileId::Fys => "fys",
    };

    let q = st.preset_search_input.read(cx).value().trim().to_lowercase();
    let mut categories: Vec<String> = vec!["全部".to_string()];
    for p in CFG_PRESETS.iter() {
        let match_prof = p.profile == profile_str || p.profile == "common";
        if match_prof && !categories.contains(&p.category) {
            categories.push(p.category.clone());
        }
    }

    let presets: Vec<_> = CFG_PRESETS
        .iter()
        .filter(|p| p.profile == profile_str || p.profile == "common")
        .filter(|p| st.selected_category == "全部" || p.category == st.selected_category)
        .filter(|p| {
            if q.is_empty() {
                return true;
            }
            p.label.to_lowercase().contains(&q)
                || p.desc.to_lowercase().contains(&q)
                || p.command.to_lowercase().contains(&q)
                || p.category.to_lowercase().contains(&q)
        })
        .take(60)
        .collect();

    let bind_key_cur = st.key_bind_input.read(cx).value().trim().to_lowercase();
    let conflict_cmd = if !bind_key_cur.is_empty() {
        st.user_key_bindings.get(&bind_key_cur).cloned()
    } else {
        None
    };

    h_flex()
        .size_full()
        .min_h_0()
        // Left Sidebar: CFG Files
        .child(
            v_flex()
                .w(px(218.))
                .h_full()
                .flex_shrink_0()
                .bg(theme.sidebar)
                .border_r_1()
                .border_color(theme.sidebar_border)
                .p_3()
                .gap_3()
                .child(
                    h_flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                .text_color(theme.muted_foreground)
                                .child("CFG 文件列表"),
                        )
                        .child(
                            Button::new("cfg_reload_files")
                                .ghost()
                                .xsmall()
                                .icon(IconName::RefreshCw)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.reload_cfg_workspace(cx);
                                })),
                        ),
                )
                .child(
                    v_flex()
                        .id("cfg_files_scroll")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scrollbar()
                        .gap_1()
                        .children(st.files.iter().enumerate().map(|(i, f)| {
                            let active = f.name.eq_ignore_ascii_case(&st.active_file);
                            let fname = f.name.clone();
                            h_flex()
                                .id(("cfg_file_item", i))
                                .h(px(34.))
                                .px_2p5()
                                .rounded_lg()
                                .items_center()
                                .justify_between()
                                .cursor_pointer()
                                .when(active, |el| {
                                    el.bg(theme.accent)
                                        .text_color(theme.accent_foreground)
                                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                                })
                                .when(!active, |el| {
                                    el.text_color(theme.sidebar_foreground)
                                        .hover(|s| s.bg(theme.sidebar_accent))
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.cfg_state.active_file = fname.clone();
                                    this.backend.read_cfg_file(
                                        this.data.settings.cs2_path.clone(),
                                        fname.clone(),
                                    );
                                    cx.notify();
                                }))
                                .child(div().text_size(px(13.5)).truncate().child(f.name.clone()))
                        })),
                )
                .child(
                    v_flex()
                        .gap_1p5()
                        .pt_2()
                        .border_t_1()
                        .border_color(theme.sidebar_border)
                        .child(Input::new(&st.new_file_input).small())
                        .child(
                            Button::new("cfg_create_file")
                                .outline()
                                .small()
                                .w_full()
                                .icon(IconName::Plus)
                                .label("新建 / 打开 CFG")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    let mut raw = this
                                        .cfg_state
                                        .new_file_input
                                        .read(cx)
                                        .value()
                                        .trim()
                                        .to_string();
                                    if !raw.is_empty() {
                                        if !raw.to_lowercase().ends_with(".cfg") {
                                            raw.push_str(".cfg");
                                        }
                                        this.cfg_state.active_file = raw.clone();
                                        this.cfg_state.new_file_input.update(cx, |s, cx| {
                                            s.set_value("", window, cx)
                                        });
                                        this.backend.read_cfg_file(
                                            this.data.settings.cs2_path.clone(),
                                            raw,
                                        );
                                        cx.notify();
                                    }
                                })),
                        ),
                ),
        )
        // Center: Live Textarea Editor + Installed Modules
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .h_full()
                .p_4()
                .gap_3()
                .child(
                    h_flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            v_flex()
                                .gap_0p5()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                        .text_color(theme.foreground)
                                        .child(format!(
                                            "{} · 已识别 {} 个模块",
                                            st.active_file,
                                            analysis.installed_list.len()
                                        )),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .truncate()
                                        .child(if st.active_file_path.is_empty() {
                                            "请先在设置中配置 CS2 安装目录".to_string()
                                        } else {
                                            st.active_file_path.clone()
                                        }),
                                ),
                        )
                        .child(
                            h_flex()
                                .gap_2()
                                .child(
                                    Button::new("cfg_open_folder")
                                        .outline()
                                        .icon(IconName::Folder)
                                        .label("打开目录")
                                        .disabled(st.cfg_dir.is_empty())
                                        .on_click(cx.listener(|this, _, _, _| {
                                            if !this.cfg_state.cfg_dir.is_empty() {
                                                let _ = open::that(&this.cfg_state.cfg_dir);
                                            }
                                        })),
                                )
                                .child(
                                    Button::new("cfg_save_btn")
                                        .primary()
                                        .icon(IconName::Save)
                                        .label(if st.saving { "保存中..." } else { "保存到游戏" })
                                        .disabled(st.saving)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            let body = this
                                                .cfg_state
                                                .editor_state
                                                .read(cx)
                                                .value()
                                                .to_string();
                                            this.cfg_state.saving = true;
                                            this.backend.save_cfg_file(
                                                this.data.settings.cs2_path.clone(),
                                                this.cfg_state.active_file.clone(),
                                                body,
                                            );
                                            cx.notify();
                                        })),
                                ),
                        ),
                )
                .when_some(st.status_msg.clone(), |el, (ok, msg)| {
                    el.child(
                        div()
                            .px_3()
                            .py_1p5()
                            .rounded_lg()
                            .bg(if ok {
                                theme.success.opacity(0.14)
                            } else {
                                theme.danger.opacity(0.14)
                            })
                            .text_xs()
                            .text_color(if ok { theme.success } else { theme.danger })
                            .child(msg),
                    )
                })
                .child(
                    div()
                        .flex_1()
                        .min_h(px(220.))
                        .child(Textarea::new(&st.editor_state).h_full()),
                )
                .when(!analysis.installed_list.is_empty(), |el| {
                    el.child(
                        v_flex()
                            .max_h(px(136.))
                            .rounded_xl()
                            .bg(theme.secondary.opacity(0.4))
                            .border_1()
                            .border_color(theme.border)
                            .p_2p5()
                            .gap_1p5()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                    .text_color(theme.muted_foreground)
                                    .child("当前文件已启用模块（点击移除）"),
                            )
                            .child(
                                h_flex()
                                    .id("cfg_installed_scroll")
                                    .flex_wrap()
                                    .gap_1p5()
                                    .overflow_y_scrollbar()
                                    .children(analysis.installed_list.into_iter().enumerate().map(
                                        |(i, inst)| {
                                            let s_line = inst.start_line;
                                            let e_line = inst.end_line;
                                            let lbl = if !inst.bound_key.is_empty() {
                                                format!("{} [{}]", inst.preset.label, inst.bound_key)
                                            } else {
                                                inst.preset.label
                                            };
                                            Button::new(("rm_mod", i))
                                                .outline()
                                                .xsmall()
                                                .icon(IconName::X)
                                                .label(lbl)
                                                .on_click(cx.listener(
                                                    move |this, _, window, cx| {
                                                        let cur = this
                                                            .cfg_state
                                                            .editor_state
                                                            .read(cx)
                                                            .value()
                                                            .to_string();
                                                        let next = remove_line_range_from_cfg(
                                                            &cur, s_line, e_line,
                                                        );
                                                        this.cfg_state.editor_state.update(
                                                            cx,
                                                            |s, cx| s.set_value(next, window, cx),
                                                        );
                                                        this.cfg_state.dirty = true;
                                                        cx.notify();
                                                    },
                                                ))
                                        },
                                    )),
                            ),
                    )
                }),
        )
        // Right Pane: 246 Presets + Custom Kaomoji Builder
        .child(
            v_flex()
                .w(px(360.))
                .h_full()
                .flex_shrink_0()
                .bg(theme.sidebar)
                .border_l_1()
                .border_color(theme.sidebar_border)
                .p_3()
                .gap_3()
                .child(
                    TabBar::new("cfg_profile_tabs")
                        .segmented()
                        .small()
                        .w_full()
                        .selected_index(profile_idx)
                        .on_click(cx.listener(|this, idx: &usize, _, cx| {
                            this.cfg_state.profile = if *idx == 0 {
                                CfgProfileId::Exg
                            } else {
                                CfgProfileId::Fys
                            };
                            this.cfg_state.selected_category = "全部".to_string();
                            cx.notify();
                        }))
                        .child(Tab::new().label("EXG 预设"))
                        .child(Tab::new().label("FYS 预设")),
                )
                .child(
                    // Binding Key + Conflict Notice
                    v_flex()
                        .gap_1p5()
                        .child(
                            h_flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .flex_shrink_0()
                                        .child("插入按键:"),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .child(Input::new(&st.key_bind_input).small()),
                                ),
                        )
                        .when_some(conflict_cmd, |el, cmd| {
                            el.child(
                                div()
                                    .text_xs()
                                    .text_color(theme.warning)
                                    .truncate()
                                    .child(format!("⚠ CS2 当前已绑定：{cmd}")),
                            )
                        }),
                )
                .child(
                    Input::new(&st.preset_search_input)
                        .small()
                        .cleanable(true),
                )
                .child(
                    h_flex()
                        .flex_wrap()
                        .gap_1()
                        .children(categories.into_iter().enumerate().map(|(i, cat)| {
                            let active = st.selected_category == cat;
                            let cat_c = cat.clone();
                            div()
                                .id(("cfg_cat", i))
                                .px_2()
                                .py(px(2.))
                                .rounded_md()
                                .text_xs()
                                .cursor_pointer()
                                .when(active, |el| {
                                    el.bg(theme.primary)
                                        .text_color(theme.primary_foreground)
                                })
                                .when(!active, |el| {
                                    el.bg(theme.secondary)
                                        .text_color(theme.muted_foreground)
                                        .hover(|s| s.bg(theme.accent))
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.cfg_state.selected_category = cat_c.clone();
                                    cx.notify();
                                }))
                                .child(cat)
                        })),
                )
                .child(
                    v_flex()
                        .id("cfg_presets_scroll")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scrollbar()
                        .gap_1p5()
                        .children(presets.into_iter().enumerate().map(|(i, preset)| {
                            let installed = analysis.by_preset_id.contains_key(&preset.id);
                            let p_clone = preset.clone();
                            h_flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .p_2()
                                .rounded_lg()
                                .bg(theme.background)
                                .border_1()
                                .border_color(if installed {
                                    theme.success.opacity(0.6)
                                } else {
                                    theme.border
                                })
                                .child(
                                    v_flex()
                                        .min_w_0()
                                        .gap_0p5()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(gpui_kit::FontWeight::MEDIUM)
                                                .text_color(theme.foreground)
                                                .truncate()
                                                .child(preset.label.clone()),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_family(theme.mono_font_family.clone())
                                                .text_color(theme.muted_foreground)
                                                .truncate()
                                                .child(preset.command.clone()),
                                        ),
                                )
                                .child(
                                    Button::new(("add_preset", i))
                                        .outline()
                                        .small()
                                        .label(if installed { "更新" } else { "添加" })
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            let key = this
                                                .cfg_state
                                                .key_bind_input
                                                .read(cx)
                                                .value()
                                                .trim()
                                                .to_string();
                                            let needs_key = !p_clone.is_direct_cvar;
                                            let line = if needs_key {
                                                let k = if key.is_empty() {
                                                    if p_clone.default_key.is_empty() {
                                                        "h".to_string()
                                                    } else {
                                                        p_clone.default_key.clone()
                                                    }
                                                } else {
                                                    key.clone()
                                                };
                                                format!("bind \"{k}\" \"{}\"", p_clone.command)
                                            } else {
                                                p_clone.command.clone()
                                            };
                                            let cur = this
                                                .cfg_state
                                                .editor_state
                                                .read(cx)
                                                .value()
                                                .to_string();
                                            let k_opt = if needs_key { Some(key) } else { None };
                                            let next = upsert_module_in_cfg(
                                                &cur,
                                                &p_clone,
                                                &line,
                                                None,
                                                k_opt.as_deref(),
                                            );
                                            this.cfg_state.editor_state.update(cx, |s, cx| {
                                                s.set_value(next, window, cx)
                                            });
                                            this.cfg_state.dirty = true;
                                            cx.notify();
                                        })),
                                )
                        })),
                )
                .child(
                    // Custom Kaomoji Chat Bind Builder
                    v_flex()
                        .pt_2p5()
                        .border_t_1()
                        .border_color(theme.sidebar_border)
                        .gap_1p5()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                .text_color(theme.muted_foreground)
                                .child("自定义喊话 / 颜文字绑定"),
                        )
                        .child(Input::new(&st.kaomoji_text_input).small())
                        .child(
                            h_flex()
                                .gap_1p5()
                                .child(
                                    Button::new("kao_chan")
                                        .outline()
                                        .small()
                                        .label(match st.kaomoji_channel {
                                            KaomojiChatChannel::Say => "全局 say",
                                            KaomojiChatChannel::SayTeam => "队内 say_team",
                                        })
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.cfg_state.kaomoji_channel =
                                                match this.cfg_state.kaomoji_channel {
                                                    KaomojiChatChannel::Say => {
                                                        KaomojiChatChannel::SayTeam
                                                    }
                                                    KaomojiChatChannel::SayTeam => {
                                                        KaomojiChatChannel::Say
                                                    }
                                                };
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    div().flex_1().child(
                                        Button::new("kao_insert")
                                            .primary()
                                            .small()
                                            .w_full()
                                            .label("插入喊话绑定")
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                let raw = this
                                                    .cfg_state
                                                    .kaomoji_text_input
                                                    .read(cx)
                                                    .value()
                                                    .to_string();
                                                let (clean, _) = sanitize_cs2_say_text(&raw);
                                                if clean.is_empty() {
                                                    return;
                                                }
                                                let key = this
                                                    .cfg_state
                                                    .key_bind_input
                                                    .read(cx)
                                                    .value()
                                                    .trim()
                                                    .to_string();
                                                let k = if key.is_empty() {
                                                    "k".to_string()
                                                } else {
                                                    key
                                                };
                                                let preset = create_custom_kaomoji_preset(
                                                    &clean,
                                                    this.cfg_state.kaomoji_channel,
                                                    None,
                                                );
                                                let line =
                                                    format!("bind \"{k}\" \"{}\"", preset.command);
                                                let cur = this
                                                    .cfg_state
                                                    .editor_state
                                                    .read(cx)
                                                    .value()
                                                    .to_string();
                                                let next = upsert_module_in_cfg(
                                                    &cur,
                                                    &preset,
                                                    &line,
                                                    None,
                                                    Some(&k),
                                                );
                                                this.cfg_state.editor_state.update(cx, |s, cx| {
                                                    s.set_value(next, window, cx)
                                                });
                                                this.cfg_state.kaomoji_text_input.update(
                                                    cx,
                                                    |s, cx| s.set_value("", window, cx),
                                                );
                                                this.cfg_state.dirty = true;
                                                cx.notify();
                                            })),
                                    ),
                                ),
                        ),
                ),
        )
}
