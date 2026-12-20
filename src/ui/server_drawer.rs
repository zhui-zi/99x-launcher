use std::time::Instant;

use gpui_kit::assets::IconName;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _, Theme,
    button::{Button, ButtonVariants as _},
    h_flex,
    scroll::ScrollableElement as _,
    v_flex,
};
use gpui_kit::{
    Context, InteractiveElement as _, IntoElement, ParentElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _, px,
};

use crate::data::grouping::{format_duration, ping_color};
use crate::models::{A2SInfoResult, A2SPlayer, A2SPlayersResult, ServerItem};
use crate::ui::LauncherApp;
use crate::ui::theme::difficulty_pill;

#[derive(Default)]
pub struct ServerDrawerState {
    pub server_id: Option<String>,
    pub live_info: Option<A2SInfoResult>,
    pub players: Vec<A2SPlayer>,
    pub ping_history: Vec<i32>,
    pub loading: bool,
    pub last_probe: Option<Instant>,
}

impl ServerDrawerState {
    pub fn open_server(&mut self, srv: &ServerItem) {
        self.server_id = Some(srv.id.clone());
        self.live_info = None;
        self.players.clear();
        self.ping_history.clear();
        if srv.ping > 0 {
            self.ping_history.push(srv.ping);
        }
        self.loading = true;
        self.last_probe = Some(Instant::now());
    }

    pub fn apply_probe(
        &mut self,
        server_id: &str,
        info: A2SInfoResult,
        players_res: A2SPlayersResult,
    ) {
        if self.server_id.as_deref() != Some(server_id) {
            return;
        }
        self.loading = false;
        if info.online && info.ping > 0 {
            self.ping_history.push(info.ping);
            if self.ping_history.len() > 24 {
                self.ping_history.remove(0);
            }
        }
        self.live_info = Some(info);
        if players_res.online {
            self.players = players_res.players;
        }
    }
}

pub fn render_server_inspector(
    app: &LauncherApp,
    srv: &ServerItem,
    _window: &mut Window,
    cx: &mut Context<LauncherApp>,
) -> impl IntoElement {
    let theme = cx.theme().clone();
    let dark = theme.is_dark();
    let state = &app.drawer_state;

    let live_players = state
        .live_info
        .as_ref()
        .filter(|i| i.online)
        .and_then(|i| i.players)
        .unwrap_or(srv.players);
    let live_max = state
        .live_info
        .as_ref()
        .filter(|i| i.online)
        .and_then(|i| i.max_players)
        .unwrap_or(srv.max_players);
    let live_ping = state
        .live_info
        .as_ref()
        .filter(|i| i.online)
        .map(|i| i.ping)
        .unwrap_or(srv.ping);
    let vac_ok = state
        .live_info
        .as_ref()
        .and_then(|i| i.vac)
        .or(srv.vac)
        .unwrap_or(true);
    let live_map = state
        .live_info
        .as_ref()
        .filter(|i| i.online)
        .and_then(|i| i.map.as_deref())
        .filter(|m| !m.is_empty())
        .unwrap_or(&srv.map)
        .to_string();

    let subtitle = state
        .live_info
        .as_ref()
        .and_then(|i| i.name.as_deref())
        .unwrap_or(&srv.full_title)
        .to_string();

    let srv_probe = srv.clone();
    let srv_copy = srv.clone();
    let srv_join = srv.clone();
    let srv_aj = srv.clone();

    let mut sorted_players = state.players.clone();
    sorted_players.sort_by(|a, b| b.score.cmp(&a.score));

    v_flex()
        .w(px(390.))
        .h_full()
        .flex_shrink_0()
        .bg(theme.sidebar)
        .border_l_1()
        .border_color(theme.border)
        .child(
            // Header
            h_flex()
                .items_start()
                .justify_between()
                .gap_2()
                .p_4()
                .border_b_1()
                .border_color(theme.border)
                .child(
                    v_flex()
                        .min_w_0()
                        .gap_1()
                        .child(
                            h_flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .text_base()
                                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                        .text_color(theme.foreground)
                                        .truncate()
                                        .child(srv.display_name.clone()),
                                )
                                .child(difficulty_pill(srv.map_difficulty, dark)),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .truncate()
                                .child(subtitle),
                        ),
                )
                .child(
                    h_flex()
                        .items_center()
                        .gap_1()
                        .flex_shrink_0()
                        .child(
                            Button::new("insp_probe")
                                .ghost()
                                .small()
                                .icon(IconName::RefreshCw)
                                .disabled(state.loading)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.drawer_state.loading = true;
                                    this.drawer_state.last_probe = Some(Instant::now());
                                    this.backend.probe_server_detail(
                                        srv_probe.id.clone(),
                                        srv_probe.ip.clone(),
                                        srv_probe.port,
                                    );
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("insp_close")
                                .ghost()
                                .small()
                                .icon(IconName::X)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.drawer_state.server_id = None;
                                    cx.notify();
                                })),
                        ),
                ),
        )
        .child(
            // Scrollable Body
            v_flex()
                .id("inspector_body_scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scrollbar()
                .p_4()
                .gap_3p5()
                .child(
                    // 3 KPI Tiles
                    h_flex()
                        .gap_2p5()
                        .child(kpi_box(
                            "实时人数",
                            format!("{live_players}/{live_max}"),
                            theme.foreground,
                            &theme,
                        ))
                        .child(kpi_box(
                            "A2S 延迟",
                            if live_ping > 0 {
                                format!("{live_ping}ms")
                            } else {
                                "--".to_string()
                            },
                            ping_color(live_ping, dark),
                            &theme,
                        ))
                        .child(kpi_box(
                            "保护状态",
                            if vac_ok {
                                "VAC 安全".to_string()
                            } else {
                                "未启用".to_string()
                            },
                            if vac_ok { theme.success } else { theme.warning },
                            &theme,
                        )),
                )
                .child(
                    // Map & Address Card
                    v_flex()
                        .rounded_lg()
                        .bg(theme.background)
                        .border_1()
                        .border_color(theme.border)
                        .p_3()
                        .gap_2()
                        .child(
                            v_flex()
                                .gap_0p5()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .child("当前地图"),
                                )
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                        .text_color(theme.foreground)
                                        .child(if !srv.map_display_name.is_empty() {
                                            srv.map_display_name.clone()
                                        } else {
                                            live_map.clone()
                                        }),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_family(theme.mono_font_family.clone())
                                        .text_color(theme.muted_foreground)
                                        .child(live_map),
                                ),
                        )
                        .child(
                            h_flex()
                                .pt_2()
                                .border_t_1()
                                .border_color(theme.border)
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_family(theme.mono_font_family.clone())
                                        .text_color(theme.foreground)
                                        .child(format!("connect {}", srv.address)),
                                )
                                .child(
                                    Button::new("insp_copy")
                                        .outline()
                                        .small()
                                        .icon(IconName::Copy)
                                        .label("复制")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.copy_connect_address(&srv_copy, cx);
                                        })),
                                ),
                        ),
                )
                .when(!state.ping_history.is_empty(), |el| {
                    let max_p = (*state.ping_history.iter().max().unwrap_or(&50)).max(20) as f32;
                    el.child(
                        v_flex()
                            .rounded_lg()
                            .bg(theme.background)
                            .border_1()
                            .border_color(theme.border)
                            .p_3()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child("实时延迟采样"),
                            )
                            .child(h_flex().h(px(44.)).items_end().gap_1().children(
                                state.ping_history.iter().map(|&ms| {
                                    let h = ((ms as f32 / max_p) * 38.0).clamp(4.0, 38.0);
                                    div()
                                        .flex_1()
                                        .h(px(h))
                                        .rounded_sm()
                                        .bg(ping_color(ms, dark).opacity(0.85))
                                }),
                            )),
                    )
                })
                .child(
                    // Online Players List
                    v_flex()
                        .rounded_lg()
                        .bg(theme.background)
                        .border_1()
                        .border_color(theme.border)
                        .overflow_hidden()
                        .child(
                            h_flex()
                                .px_3()
                                .py_2()
                                .bg(theme.secondary.opacity(0.5))
                                .border_b_1()
                                .border_color(theme.border)
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                        .text_color(theme.foreground)
                                        .child(format!("在线玩家 ({})", sorted_players.len())),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .child("分数 · 时长"),
                                ),
                        )
                        .when(sorted_players.is_empty(), |el| {
                            el.child(
                                div()
                                    .p_4()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child(if state.loading {
                                        "正在通过 A2S_PLAYERS 探测在线玩家..."
                                    } else {
                                        "暂无玩家列表数据（部分服务器会隐藏 A2S 玩家列表）"
                                    }),
                            )
                        })
                        .children(sorted_players.into_iter().take(64).map(|pl| {
                            h_flex()
                                .px_3()
                                .py_1p5()
                                .border_b_1()
                                .border_color(theme.border.opacity(0.5))
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.foreground)
                                        .truncate()
                                        .child(if pl.name.is_empty() {
                                            "(匿名玩家)".to_string()
                                        } else {
                                            pl.name
                                        }),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_family(theme.mono_font_family.clone())
                                        .text_color(theme.muted_foreground)
                                        .flex_shrink_0()
                                        .child(format!(
                                            "{} · {}",
                                            pl.score,
                                            format_duration(pl.duration as u32)
                                        )),
                                )
                        })),
                ),
        )
        .child(
            // Footer Actions
            h_flex()
                .p_3()
                .gap_2()
                .border_t_1()
                .border_color(theme.border)
                .child(
                    div().flex_1().child(
                        Button::new("insp_join")
                            .primary()
                            .w_full()
                            .icon(IconName::Play)
                            .label("立即连接服务器")
                            .disabled(!srv.online)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.join_server(&srv_join, cx);
                            })),
                    ),
                )
                .child(
                    Button::new("insp_aj")
                        .outline()
                        .icon(IconName::Zap)
                        .label("自动挤服")
                        .disabled(!srv.online)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.start_or_toggle_auto_join(&srv_aj, None, cx);
                        })),
                ),
        )
}

fn kpi_box(
    title: &str,
    value: String,
    value_color: gpui_kit::Hsla,
    theme: &Theme,
) -> impl IntoElement {
    v_flex()
        .flex_1()
        .rounded_lg()
        .bg(theme.background)
        .border_1()
        .border_color(theme.border)
        .p_2p5()
        .gap_1()
        .child(
            div()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(title.to_string()),
        )
        .child(
            div()
                .text_sm()
                .font_family(theme.mono_font_family.clone())
                .font_weight(gpui_kit::FontWeight::BOLD)
                .text_color(value_color)
                .child(value),
        )
}
