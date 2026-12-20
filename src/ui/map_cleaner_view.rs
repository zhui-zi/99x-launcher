use std::collections::HashSet;

use gpui_kit::assets::IconName;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _,
    button::{Button, ButtonVariants as _},
    checkbox::Checkbox,
    h_flex,
    input::Input,
    scroll::ScrollableElement as _,
    switch::Switch,
    v_flex,
};
use gpui_kit::{
    Context, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window, div, prelude::FluentBuilder as _, px,
};

use crate::data::grouping::format_bytes;
use crate::models::{MapFileEntry, MapScanResult};
use crate::ui::LauncherApp;

#[derive(Default)]
pub struct MapCleanerState {
    pub scanning: bool,
    pub deleting: bool,
    pub move_to_trash: bool,
    pub scan_result: Option<MapScanResult>,
    pub selected_paths: HashSet<String>,
    pub status_msg: Option<(bool, String)>,
}

impl MapCleanerState {
    pub fn new() -> Self {
        Self {
            move_to_trash: true,
            ..Default::default()
        }
    }
}

pub fn render_map_cleaner_view(
    app: &LauncherApp,
    _window: &mut Window,
    cx: &mut Context<LauncherApp>,
) -> impl IntoElement {
    let theme = cx.theme();
    let st = &app.cleaner_state;
    let query = app.cleaner_search_input.read(cx).value().trim().to_lowercase();

    let items: Vec<MapFileEntry> = st
        .scan_result
        .as_ref()
        .map(|r| {
            r.entries
                .iter()
                .filter(|it| {
                    if query.is_empty() {
                        return true;
                    }
                    it.name.to_lowercase().contains(&query)
                        || it.workshop_id.as_deref().unwrap_or("").contains(&query)
                })
                .cloned()
                .collect()
        })
        .unwrap_or_default();

    let total_size: u64 = st
        .scan_result
        .as_ref()
        .map(|r| r.total_size_bytes)
        .unwrap_or(0);
    let selected_size: u64 = st
        .scan_result
        .as_ref()
        .map(|r| {
            r.entries
                .iter()
                .filter(|it| st.selected_paths.contains(&it.file_path))
                .map(|it| it.size_bytes)
                .sum()
        })
        .unwrap_or(0);
    let selected_count = st.selected_paths.len();

    let all_filtered_paths: Vec<String> = items.iter().map(|i| i.file_path.clone()).collect();
    let all_selected = !all_filtered_paths.is_empty()
        && all_filtered_paths
            .iter()
            .all(|p| st.selected_paths.contains(p));

    v_flex()
        .size_full()
        .p_5()
        .gap_4()
        .child(
            h_flex()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    v_flex()
                        .gap_1()
                        .child(
                            div()
                                .text_lg()
                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                .text_color(theme.foreground)
                                .child("创意工坊与本地地图清理"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(format!(
                                    "已扫描 {} 个地图文件 · 总计占用 {}",
                                    st.scan_result.as_ref().map(|r| r.entries.len()).unwrap_or(0),
                                    format_bytes(total_size)
                                )),
                        ),
                )
                .child(
                    h_flex()
                        .items_center()
                        .gap_2p5()
                        .child(
                            Switch::new("cleaner_trash_sw")
                                .checked(st.move_to_trash)
                                .label("移入回收站（安全）")
                                .on_click(cx.listener(|this, checked: &bool, _, cx| {
                                    this.cleaner_state.move_to_trash = *checked;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("cleaner_scan_btn")
                                .outline()
                                .icon(IconName::RefreshCw)
                                .label(if st.scanning { "扫描中..." } else { "重新扫描" })
                                .disabled(st.scanning)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.cleaner_state.scanning = true;
                                    this.cleaner_state.status_msg = None;
                                    this.backend
                                        .scan_maps(this.data.settings.cs2_path.clone());
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("cleaner_delete_btn")
                                .danger()
                                .label(format!(
                                    "清理所选 ({selected_count} · {})",
                                    format_bytes(selected_size)
                                ))
                                .disabled(selected_count == 0 || st.deleting)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let paths: Vec<String> =
                                        this.cleaner_state.selected_paths.iter().cloned().collect();
                                    if !paths.is_empty() {
                                        this.cleaner_state.deleting = true;
                                        let to_trash = this.cleaner_state.move_to_trash;
                                        this.backend.delete_maps(paths, to_trash);
                                        cx.notify();
                                    }
                                })),
                        ),
                ),
        )
        .when_some(st.status_msg.clone(), |el, (ok, msg)| {
            el.child(
                div()
                    .px_3()
                    .py_2()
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
            h_flex()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    div()
                        .w(px(380.))
                        .child(Input::new(&app.cleaner_search_input).cleanable(true)),
                )
                .child(
                    h_flex()
                        .items_center()
                        .gap_2()
                        .child(
                            Button::new("cleaner_sel_all")
                                .outline()
                                .label(if all_selected { "取消全选" } else { "全选当前列表" })
                                .disabled(all_filtered_paths.is_empty())
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if all_selected {
                                        for p in &all_filtered_paths {
                                            this.cleaner_state.selected_paths.remove(p);
                                        }
                                    } else {
                                        for p in &all_filtered_paths {
                                            this.cleaner_state.selected_paths.insert(p.clone());
                                        }
                                    }
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("cleaner_clear_sel")
                                .ghost()
                                .label("清空选择")
                                .disabled(selected_count == 0)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.cleaner_state.selected_paths.clear();
                                    cx.notify();
                                })),
                        ),
                ),
        )
        .child(
            // Clean Flexbox Table Container
            v_flex()
                .flex_1()
                .min_h_0()
                .rounded_xl()
                .border_1()
                .border_color(theme.border)
                .bg(theme.background)
                .overflow_hidden()
                .child(
                    h_flex()
                        .h(px(36.))
                        .px_3()
                        .gap_3()
                        .items_center()
                        .bg(theme.secondary.opacity(0.65))
                        .border_b_1()
                        .border_color(theme.border)
                        .text_xs()
                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                        .text_color(theme.muted_foreground)
                        .child(div().w(px(32.)).flex_shrink_0().child("选"))
                        .child(div().flex_1().min_w(px(220.)).child("地图文件 / 工坊标题"))
                        .child(div().w(px(100.)).flex_shrink_0().child("来源"))
                        .child(div().w(px(100.)).flex_shrink_0().child("体积"))
                        .child(div().w(px(140.)).flex_shrink_0().child("修改时间")),
                )
                .child(
                    v_flex()
                        .id("cleaner_rows_scroll")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scrollbar()
                        .when(items.is_empty(), |el| {
                            el.child(
                                div()
                                    .p_8()
                                    .text_center()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child(if st.scanning {
                                        "正在扫描本地地图与 Steam 创意工坊目录..."
                                    } else {
                                        "点击右上角「重新扫描」查看可清理的地图文件"
                                    }),
                            )
                        })
                        .children(items.into_iter().enumerate().map(|(i, it)| {
                            let checked = st.selected_paths.contains(&it.file_path);
                            let p_toggle = it.file_path.clone();
                            let p_row = it.file_path.clone();
                            let title = it.name.clone();
                            let sub = if let Some(wid) = &it.workshop_id {
                                format!("Workshop #{wid} · {}", it.file_path)
                            } else {
                                it.file_path.clone()
                            };
                            let source_lbl = if it.is_workshop {
                                "创意工坊"
                            } else {
                                "本地 maps"
                            };
                            let date_str = chrono::DateTime::from_timestamp_millis(it.mtime_ms)
                                .map(|dt| dt.format("%Y-%m-%d %H:%M").to_string())
                                .unwrap_or_else(|| "--".to_string());

                            h_flex()
                                .id(("map_row", i))
                                .h(px(56.))
                                .px_3p5()
                                .gap_3()
                                .items_center()
                                .border_b_1()
                                .border_color(theme.border.opacity(0.6))
                                .cursor_pointer()
                                .when(checked, |el| el.bg(theme.accent.opacity(0.45)))
                                .hover(|s| s.bg(theme.secondary.opacity(0.5)))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if this.cleaner_state.selected_paths.contains(&p_row) {
                                        this.cleaner_state.selected_paths.remove(&p_row);
                                    } else {
                                        this.cleaner_state.selected_paths.insert(p_row.clone());
                                    }
                                    cx.notify();
                                }))
                                .child(
                                    div()
                                        .id(("map_chk_wrap", i))
                                        .w(px(32.))
                                        .flex_shrink_0()
                                        .on_click(|_, _, cx| cx.stop_propagation())
                                        .child(
                                            Checkbox::new(("map_chk", i))
                                                .checked(checked)
                                                .on_click(cx.listener(
                                                    move |this, v: &bool, _, cx| {
                                                        if *v {
                                                            this.cleaner_state
                                                                .selected_paths
                                                                .insert(p_toggle.clone());
                                                        } else {
                                                            this.cleaner_state
                                                                .selected_paths
                                                                .remove(&p_toggle);
                                                        }
                                                        cx.notify();
                                                    },
                                                )),
                                        ),
                                )
                                .child(
                                    v_flex()
                                        .flex_1()
                                        .min_w(px(220.))
                                        .gap_0p5()
                                        .overflow_hidden()
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_weight(gpui_kit::FontWeight::MEDIUM)
                                                .text_color(theme.foreground)
                                                .truncate()
                                                .child(title),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(theme.muted_foreground)
                                                .truncate()
                                                .child(sub),
                                        ),
                                )
                                .child(
                                    div()
                                        .w(px(100.))
                                        .flex_shrink_0()
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .child(source_lbl),
                                )
                                .child(
                                    div()
                                        .w(px(100.))
                                        .flex_shrink_0()
                                        .text_xs()
                                        .font_family(theme.mono_font_family.clone())
                                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                        .text_color(theme.foreground)
                                        .child(format_bytes(it.size_bytes)),
                                )
                                .child(
                                    div()
                                        .w(px(140.))
                                        .flex_shrink_0()
                                        .text_xs()
                                        .font_family(theme.mono_font_family.clone())
                                        .text_color(theme.muted_foreground)
                                        .child(date_str),
                                )
                        })),
                ),
        )
}
