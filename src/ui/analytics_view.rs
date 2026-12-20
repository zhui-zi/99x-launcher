use gpui_kit::component::{
    ActiveTheme as _, Theme,
    chart::AreaChart,
    h_flex,
    scroll::ScrollableElement as _,
    v_flex,
};
use gpui_kit::{
    Context, InteractiveElement as _, IntoElement, ParentElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _, px,
};

use crate::data::grouping::format_duration;
use crate::models::DifficultyLevel;
use crate::ui::LauncherApp;
use crate::ui::theme::{difficulty_pill, status_dot};

#[allow(dead_code)]
#[derive(Default)]
pub struct AnalyticsViewState {
    pub selected_server_id: Option<String>,
}

#[derive(Clone)]
struct ChartPoint {
    label: String,
    value: f64,
}

pub fn render_analytics_view(
    app: &LauncherApp,
    _window: &mut Window,
    cx: &mut Context<LauncherApp>,
) -> impl IntoElement {
    let theme = cx.theme().clone();
    let dark = theme.is_dark();

    let total_sec: u32 = app
        .data
        .map_play_stats
        .values()
        .map(|r| (r.total_minutes * 60.0).round() as u32)
        .sum();
    let total_sessions = app.data.play_sessions.len();
    let mut top_maps: Vec<_> = app.data.map_play_stats.values().cloned().collect();
    top_maps.sort_by(|a, b| {
        b.total_minutes
            .partial_cmp(&a.total_minutes)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let peak_exg = app
        .online_stats
        .iter()
        .map(|p| p.total_players)
        .max()
        .unwrap_or(0);

    let exg_points: Vec<ChartPoint> = app
        .online_stats
        .iter()
        .map(|pt| {
            let lbl = chrono::DateTime::from_timestamp_millis(pt.timestamp)
                .map(|dt| dt.with_timezone(&chrono::Local).format("%H:%M").to_string())
                .unwrap_or_default();
            ChartPoint {
                label: lbl,
                value: pt.total_players as f64,
            }
        })
        .collect();

    let gsi = &app.gsi_state;
    let gsi_status = if gsi.connected && gsi.in_game {
        format!("游戏中 · {} (第 {} 回合)", gsi.map, gsi.round_number)
    } else if gsi.connected {
        "已连接 · CS2 主菜单待机".to_string()
    } else if gsi.config_installed {
        "监听中 · 等待 CS2 启动 (127.0.0.1:49970)".to_string()
    } else {
        "未安装 GSI 配置（请前往设置一键安装）".to_string()
    };

    v_flex()
        .id("analytics_scroll")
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
                                .child("数据统计与 GSI 游玩记录"),
                        )
                        .child(
                            h_flex()
                                .items_center()
                                .gap_2()
                                .child(status_dot(
                                    if gsi.connected {
                                        theme.success
                                    } else {
                                        theme.muted_foreground
                                    },
                                    8.0,
                                ))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .child(gsi_status),
                                ),
                        ),
                ),
        )
        .child(
            // 4 KPI Cards
            h_flex()
                .gap_3()
                .child(stat_card(
                    "累计游玩时长",
                    format_duration(total_sec),
                    format!("共 {} 次记录", total_sessions),
                    theme.primary,
                    &theme,
                ))
                .child(stat_card(
                    "玩过的地图数",
                    format!("{}", top_maps.len()),
                    top_maps
                        .first()
                        .map(|m| {
                            if !m.map_display_name.is_empty() {
                                format!("最爱：{}", m.map_display_name)
                            } else {
                                format!("最爱：{}", m.map)
                            }
                        })
                        .unwrap_or_else(|| "暂无记录".to_string()),
                    theme.success,
                    &theme,
                ))
                .child(stat_card(
                    "EXG 24小时峰值",
                    format!("{peak_exg} 人"),
                    format!("{} 个采样点", exg_points.len()),
                    theme.warning,
                    &theme,
                ))
                .child(stat_card(
                    "本地历史采样",
                    format!("{} 服", app.data.server_history.len()),
                    "后台自动采样保存".to_string(),
                    theme.info,
                    &theme,
                )),
        )
        .child(
            // EXG 24h Online AreaChart
            v_flex()
                .rounded_xl()
                .bg(theme.secondary.opacity(0.4))
                .border_1()
                .border_color(theme.border)
                .p_4()
                .gap_3()
                .child(
                    h_flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                .text_color(theme.foreground)
                                .child("EXG 社区 24 小时实时在线趋势"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child("悬停曲线可查看具体时段人数"),
                        ),
                )
                .child(if exg_points.len() >= 2 {
                    div()
                        .w_full()
                        .h(px(230.))
                        .child(
                            AreaChart::new(exg_points)
                                .id("exg_24h_area_chart")
                                .x(|d| d.label.clone())
                                .y(|d| d.value)
                                .stroke(theme.primary)
                                .name("在线人数")
                                .tick_margin(4),
                        )
                        .into_any_element()
                } else {
                    div()
                        .h(px(160.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child("正在加载 EXG 24 小时在线统计数据...")
                        .into_any_element()
                }),
        )
        .child(
            // Bottom 2-Column: Top Maps + Recent Sessions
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
                        .gap_2p5()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                .text_color(theme.foreground)
                                .child("常玩地图排行"),
                        )
                        .when(top_maps.is_empty(), |el| {
                            el.child(
                                div()
                                    .py_6()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child("启动 CS2 并通过本启动器加入社区服后，GSI 将自动记录每张地图的游玩时长"),
                            )
                        })
                        .children(top_maps.into_iter().take(12).map(|m| {
                            let label = if !m.map_display_name.is_empty() {
                                m.map_display_name.clone()
                            } else {
                                m.map.clone()
                            };
                            h_flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .px_3()
                                .py_2()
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
                                                .font_weight(gpui_kit::FontWeight::MEDIUM)
                                                .text_color(theme.foreground)
                                                .truncate()
                                                .child(label),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_family(theme.mono_font_family.clone())
                                                .text_color(theme.muted_foreground)
                                                .truncate()
                                                .child(m.map),
                                        ),
                                )
                                .child(
                                    h_flex()
                                        .items_center()
                                        .gap_2()
                                        .flex_shrink_0()
                                        .child(difficulty_pill(
                                            DifficultyLevel::from_str_label(&m.difficulty),
                                            dark,
                                        ))
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_family(theme.mono_font_family.clone())
                                                .text_color(theme.foreground)
                                                .child(format_duration(
                                                    (m.total_minutes * 60.0).round() as u32,
                                                )),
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
                        .gap_2p5()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                .text_color(theme.foreground)
                                .child("最近游玩会话"),
                        )
                        .when(app.data.play_sessions.is_empty(), |el| {
                            el.child(
                                div()
                                    .py_6()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child("暂无游玩会话记录"),
                            )
                        })
                        .children(app.data.play_sessions.iter().rev().take(12).map(|sess| {
                            let map_lbl = if !sess.map_display_name.is_empty() {
                                sess.map_display_name.clone()
                            } else {
                                sess.map.clone()
                            };
                            h_flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .px_3()
                                .py_2()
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
                                                .font_weight(gpui_kit::FontWeight::MEDIUM)
                                                .text_color(theme.foreground)
                                                .truncate()
                                                .child(map_lbl),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(theme.muted_foreground)
                                                .truncate()
                                                .child(sess.server_name.clone()),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_family(theme.mono_font_family.clone())
                                        .text_color(theme.muted_foreground)
                                        .flex_shrink_0()
                                        .child(format_duration(
                                            (sess.duration_minutes * 60.0).round() as u32,
                                        )),
                                )
                        })),
                ),
        )
}

fn stat_card(
    title: &str,
    value: String,
    subtitle: String,
    accent: gpui_kit::Hsla,
    theme: &Theme,
) -> impl IntoElement {
    v_flex()
        .flex_1()
        .rounded_xl()
        .bg(theme.secondary.opacity(0.4))
        .border_1()
        .border_color(theme.border)
        .p_4()
        .gap_1p5()
        .child(
            div()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(title.to_string()),
        )
        .child(
            div()
                .text_xl()
                .font_weight(gpui_kit::FontWeight::BOLD)
                .text_color(accent)
                .child(value),
        )
        .child(
            div()
                .text_xs()
                .text_color(theme.muted_foreground)
                .truncate()
                .child(subtitle),
        )
}
