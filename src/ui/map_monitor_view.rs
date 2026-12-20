use gpui_kit::assets::IconName;
use gpui_kit::component::{
    ActiveTheme as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::Input,
    scroll::ScrollableElement as _,
    v_flex,
};
use gpui_kit::{
    Context, InteractiveElement as _, IntoElement, ParentElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _, px,
};

use crate::models::ServerItem;
use crate::ui::LauncherApp;
use crate::ui::theme::difficulty_pill;

pub fn render_map_monitor_view(
    app: &LauncherApp,
    all_servers: &[ServerItem],
    _window: &mut Window,
    cx: &mut Context<LauncherApp>,
) -> impl IntoElement {
    let theme = cx.theme();
    let dark = theme.is_dark();

    let watched_servers: Vec<ServerItem> = all_servers
        .iter()
        .filter(|s| app.data.watched_server_ids.contains(&s.id))
        .cloned()
        .collect();

    v_flex()
        .id("map_monitor_scroll")
        .size_full()
        .overflow_y_scrollbar()
        .p_5()
        .gap_4()
        .child(
            h_flex()
                .items_center()
                .justify_between()
                .child(
                    v_flex()
                        .gap_1()
                        .child(
                            div()
                                .text_lg()
                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                .text_color(theme.foreground)
                                .child("换图监控与关键词提醒"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child("当监控的服务器更换地图，或任意服务器切出匹配的关键词地图（支持中英文）时发送桌面通知与提示音"),
                        ),
                )
                .when(!app.map_change_events.is_empty(), |el| {
                    el.child(
                        Button::new("clear_map_events")
                            .outline()
                            .small()
                            .label("清空历史记录")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.map_change_events.clear();
                                cx.notify();
                            })),
                    )
                }),
        )
        .child(
            // Keyword Watchlist Card
            v_flex()
                .rounded_xl()
                .bg(theme.secondary.opacity(0.4))
                .border_1()
                .border_color(theme.border)
                .p_4()
                .gap_3()
                .child(
                    div()
                        .text_sm()
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .text_color(theme.foreground)
                        .child(format!("全局地图关键词监控 ({})", app.data.watched_map_keywords.len())),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .max_w(px(520.))
                        .child(
                            div()
                                .flex_1()
                                .child(Input::new(&app.monitor_kw_input).cleanable(true)),
                        )
                        .child(
                            Button::new("add_watch_kw")
                                .primary()
                                .icon(IconName::Plus)
                                .label("添加关键词")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    let kw = this
                                        .monitor_kw_input
                                        .read(cx)
                                        .value()
                                        .trim()
                                        .to_string();
                                    if !kw.is_empty()
                                        && !this
                                            .data
                                            .watched_map_keywords
                                            .iter()
                                            .any(|k| k.eq_ignore_ascii_case(&kw))
                                    {
                                        this.data.watched_map_keywords.push(kw.clone());
                                        this.save_data();
                                        this.monitor_kw_input
                                            .update(cx, |s, cx| s.set_value("", window, cx));
                                        this.show_toast(format!("已添加地图关键词：{kw}"), cx);
                                    }
                                })),
                        ),
                )
                .child(
                    h_flex()
                        .flex_wrap()
                        .gap_2()
                        .when(app.data.watched_map_keywords.is_empty(), |el| {
                            el.child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child("暂无关键词（示例：ffxii、魔戒、神图、mako）"),
                            )
                        })
                        .children(app.data.watched_map_keywords.iter().enumerate().map(
                            |(i, kw)| {
                                let kw_del = kw.clone();
                                h_flex()
                                    .items_center()
                                    .gap_1p5()
                                    .px_2p5()
                                    .py_1()
                                    .rounded_full()
                                    .bg(theme.accent)
                                    .border_1()
                                    .border_color(theme.border)
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(gpui_kit::FontWeight::MEDIUM)
                                            .text_color(theme.accent_foreground)
                                            .child(kw.clone()),
                                    )
                                    .child(
                                        Button::new(("rm_kw", i))
                                            .ghost()
                                            .xsmall()
                                            .icon(IconName::X)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.data
                                                    .watched_map_keywords
                                                    .retain(|k| k != &kw_del);
                                                this.save_data();
                                                cx.notify();
                                            })),
                                    )
                            },
                        )),
                ),
        )
        .child(
            // Watched Servers + Recent Events 2-column split
            h_flex()
                .items_start()
                .gap_4()
                .child(
                    v_flex()
                        .flex_1()
                        .rounded_xl()
                        .bg(theme.secondary.opacity(0.4))
                        .border_1()
                        .border_color(theme.border)
                        .p_4()
                        .gap_3()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                .text_color(theme.foreground)
                                .child(format!("已监控服务器 ({})", watched_servers.len())),
                        )
                        .when(watched_servers.is_empty(), |el| {
                            el.child(
                                div()
                                    .py_6()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child("在服务器列表点击铃铛图标即可开启单服换图提醒"),
                            )
                        })
                        .children(watched_servers.into_iter().enumerate().map(|(i, srv)| {
                            let id_rm = srv.id.clone();
                            let srv_j = srv.clone();
                            h_flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .p_2p5()
                                .rounded_lg()
                                .bg(theme.background)
                                .border_1()
                                .border_color(theme.border)
                                .child(
                                    v_flex()
                                        .min_w_0()
                                        .gap_0p5()
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_weight(gpui_kit::FontWeight::MEDIUM)
                                                .text_color(theme.foreground)
                                                .truncate()
                                                .child(srv.display_name.clone()),
                                        )
                                        .child(
                                            h_flex()
                                                .items_center()
                                                .gap_2()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(theme.muted_foreground)
                                                        .truncate()
                                                        .child(if !srv.map_display_name.is_empty() {
                                                            srv.map_display_name.clone()
                                                        } else {
                                                            srv.map.clone()
                                                        }),
                                                )
                                                .child(difficulty_pill(srv.map_difficulty, dark)),
                                        ),
                                )
                                .child(
                                    h_flex()
                                        .items_center()
                                        .gap_1p5()
                                        .flex_shrink_0()
                                        .child(
                                            Button::new(("mon_join", i))
                                                .primary()
                                                .small()
                                                .icon(IconName::Play)
                                                .label("加入")
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.join_server(&srv_j, cx);
                                                })),
                                        )
                                        .child(
                                            Button::new(("mon_unwatch", i))
                                                .ghost()
                                                .small()
                                                .icon(IconName::X)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.toggle_watch(&id_rm, cx);
                                                })),
                                        ),
                                )
                        })),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .rounded_xl()
                        .bg(theme.secondary.opacity(0.4))
                        .border_1()
                        .border_color(theme.border)
                        .p_4()
                        .gap_3()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                .text_color(theme.foreground)
                                .child(format!("最近换图动态 ({})", app.map_change_events.len())),
                        )
                        .when(app.map_change_events.is_empty(), |el| {
                            el.child(
                                div()
                                    .py_6()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child("等待检测到换图事件后将在此实时记录"),
                            )
                        })
                        .children(app.map_change_events.iter().enumerate().take(20).map(
                            |(i, ev)| {
                                let sid = ev.server_id.clone();
                                h_flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .p_2p5()
                                    .rounded_lg()
                                    .bg(theme.background)
                                    .border_1()
                                    .border_color(theme.border)
                                    .child(
                                        v_flex()
                                            .min_w_0()
                                            .gap_0p5()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                                    .text_color(theme.foreground)
                                                    .truncate()
                                                    .child(ev.server_name.clone()),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(theme.muted_foreground)
                                                    .truncate()
                                                    .child(format!(
                                                        "{} → {}",
                                                        ev.old_map,
                                                        if !ev.new_map_display_name.is_empty() {
                                                            &ev.new_map_display_name
                                                        } else {
                                                            &ev.new_map
                                                        }
                                                    )),
                                            ),
                                    )
                                    .child(
                                        Button::new(("ev_join", i))
                                            .outline()
                                            .small()
                                            .label("直连")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                let list = this.build_all_servers();
                                                if let Some(s) = list.iter().find(|s| s.id == sid) {
                                                    this.join_server(s, cx);
                                                }
                                            })),
                                    )
                            },
                        )),
                ),
        )
}
