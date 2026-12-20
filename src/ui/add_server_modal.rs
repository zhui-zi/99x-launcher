use chrono::Utc;
use gpui_kit::assets::IconName;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{Input, InputState},
    tab::{Tab, TabBar},
    v_flex,
};
use gpui_kit::{
    AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window, div, prelude::FluentBuilder as _, px,
};

use crate::models::{A2SInfoResult, CommunityId, CustomServerConfig, ServerCommunity};
use crate::ui::LauncherApp;

pub struct AddServerModalState {
    pub open: bool,
    pub community: ServerCommunity,
    pub testing: bool,
    pub test_msg: Option<(bool, String)>,
    pub addr_input: Entity<InputState>,
    pub name_input: Entity<InputState>,
    pub group_input: Entity<InputState>,
    pub region_input: Entity<InputState>,
}

impl AddServerModalState {
    pub fn new(window: &mut Window, cx: &mut Context<LauncherApp>) -> Self {
        let addr_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("例如 110.42.9.139:27035 或 connect ..."));
        let name_input = cx.new(|cx| InputState::new(window, cx).placeholder("留空则自动使用探测到的服名"));
        let group_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("例如 自定义服务器")
                .default_value("自定义服务器")
        });
        let region_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("例如 电信 / 联通 / 自定义")
                .default_value("自定义")
        });

        Self {
            open: false,
            community: ServerCommunity::Exg,
            testing: false,
            test_msg: None,
            addr_input,
            name_input,
            group_input,
            region_input,
        }
    }

    pub fn open_for(&mut self, active: CommunityId, window: &mut Window, cx: &mut Context<LauncherApp>) {
        self.open = true;
        self.community = active.into();
        self.testing = false;
        self.test_msg = None;
        self.addr_input
            .update(cx, |s, cx| s.set_value("", window, cx));
        self.name_input
            .update(cx, |s, cx| s.set_value("", window, cx));
    }

    pub fn apply_test_result(&mut self, res: A2SInfoResult, window: &mut Window, cx: &mut Context<LauncherApp>) {
        self.testing = false;
        if res.online {
            let cur_name = self.name_input.read(cx).value().to_string();
            if cur_name.trim().is_empty() {
                if let Some(n) = &res.name {
                    let n_clone = n.clone();
                    self.name_input
                        .update(cx, |s, cx| s.set_value(n_clone, window, cx));
                }
            }
            let map = res.map.unwrap_or_default();
            let players = res.players.unwrap_or(0);
            let max_p = res.max_players.unwrap_or(0);
            self.test_msg = Some((
                true,
                format!("连接成功 · {map} · {players}/{max_p} 人 · {}ms", res.ping),
            ));
        } else {
            self.test_msg = Some((
                false,
                "A2S 探测无响应（服务器可能离线或屏蔽查询，但仍可保存）".to_string(),
            ));
        }
    }

    pub fn build_config(&self, cx: &gpui_kit::App) -> Option<CustomServerConfig> {
        let raw = self.addr_input.read(cx).value().to_string();
        let (ip, port) = parse_server_address(&raw)?;
        let raw_name = self.name_input.read(cx).value().trim().to_string();
        let name = if raw_name.is_empty() {
            format!("{ip}:{port}")
        } else {
            raw_name
        };
        let raw_group = self.group_input.read(cx).value().trim().to_string();
        let group = if raw_group.is_empty() {
            "自定义服务器".to_string()
        } else {
            raw_group
        };
        let raw_region = self.region_input.read(cx).value().trim().to_string();
        let region = if raw_region.is_empty() {
            "自定义".to_string()
        } else {
            raw_region
        };
        Some(CustomServerConfig {
            id: format!("custom-{ip}-{port}-{}", Utc::now().timestamp_millis()),
            name,
            ip,
            port,
            community: self.community,
            group,
            region,
            notes: String::new(),
            created_at: Utc::now().to_rfc3339(),
        })
    }
}

pub fn parse_server_address(input: &str) -> Option<(String, u16)> {
    let mut cleaned = input.trim();
    if let Some(rest) = cleaned.strip_prefix("connect ") {
        cleaned = rest.trim();
    } else if let Some(rest) = cleaned.strip_prefix("CONNECT ") {
        cleaned = rest.trim();
    }
    if let Some(rest) = cleaned.strip_prefix("steam://connect/") {
        cleaned = rest.trim();
    }
    let cleaned = cleaned.trim_end_matches('/');
    if cleaned.is_empty() {
        return None;
    }
    if let Some((host, port_str)) = cleaned.rsplit_once(':') {
        let host = host.trim();
        let port = port_str.trim().parse::<u16>().ok()?;
        if host.is_empty() || port == 0 {
            return None;
        }
        Some((host.to_string(), port))
    } else {
        Some((cleaned.to_string(), 27015))
    }
}

pub fn render_add_server_modal(
    app: &LauncherApp,
    _window: &mut Window,
    cx: &mut Context<LauncherApp>,
) -> impl IntoElement {
    let theme = cx.theme();
    let state = &app.add_modal_state;
    let raw_addr = state.addr_input.read(cx).value().to_string();
    let parsed = parse_server_address(&raw_addr);

    let comm_idx = match state.community {
        ServerCommunity::Exg => 0,
        ServerCommunity::Zed => 1,
        ServerCommunity::Fys => 2,
        ServerCommunity::Custom => 3,
    };

    div()
        .id("add_server_backdrop")
        .absolute()
        .inset_0()
        .bg(gpui_kit::black().opacity(0.55))
        .flex()
        .items_center()
        .justify_center()
        .on_click(cx.listener(|this, _, _, cx| {
            this.add_modal_state.open = false;
            cx.notify();
        }))
        .child(
            v_flex()
                .id("add_server_dialog_card")
                .w(px(500.))
                .rounded_xl()
                .bg(theme.popover)
                .border_1()
                .border_color(theme.border)
                .p_5()
                .gap_4()
                .on_click(|_, _, cx| cx.stop_propagation())
                .child(
                    h_flex()
                        .items_center()
                        .justify_between()
                        .child(
                            v_flex()
                                .gap_0p5()
                                .child(
                                    div()
                                        .text_base()
                                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                        .text_color(theme.foreground)
                                        .child("添加自定义服务器"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .child("支持直接粘贴 IP:端口、connect 指令或 steam://connect/ 链接"),
                                ),
                        )
                        .child(
                            Button::new("close_add_modal")
                                .ghost()
                                .small()
                                .icon(IconName::X)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.add_modal_state.open = false;
                                    cx.notify();
                                })),
                        ),
                )
                .child(
                    v_flex()
                        .gap_3()
                        .child(
                            v_flex()
                                .gap_1p5()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                                        .text_color(theme.foreground)
                                        .child("服务器地址 *"),
                                )
                                .child(
                                    h_flex()
                                        .gap_2()
                                        .items_center()
                                        .child(
                                            div()
                                                .flex_1()
                                                .child(Input::new(&state.addr_input).cleanable(true)),
                                        )
                                        .child(
                                            Button::new("test_a2s_btn")
                                                .outline()
                                                .icon(IconName::Wifi)
                                                .label(if state.testing { "探测中..." } else { "探测 A2S" })
                                                .disabled(parsed.is_none() || state.testing)
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    let raw = this
                                                        .add_modal_state
                                                        .addr_input
                                                        .read(cx)
                                                        .value()
                                                        .to_string();
                                                    if let Some((ip, port)) =
                                                        parse_server_address(&raw)
                                                    {
                                                        this.add_modal_state.testing = true;
                                                        this.add_modal_state.test_msg = None;
                                                        this.backend.test_custom_server(ip, port);
                                                        cx.notify();
                                                    }
                                                })),
                                        ),
                                )
                                .when_some(state.test_msg.clone(), |el, (ok, msg)| {
                                    el.child(
                                        div()
                                            .text_xs()
                                            .px_2p5()
                                            .py_1p5()
                                            .rounded_md()
                                            .bg(if ok {
                                                theme.success.opacity(0.14)
                                            } else {
                                                theme.warning.opacity(0.14)
                                            })
                                            .text_color(if ok {
                                                theme.success
                                            } else {
                                                theme.warning
                                            })
                                            .child(msg),
                                    )
                                }),
                        )
                        .child(
                            v_flex()
                                .gap_1p5()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                                        .text_color(theme.foreground)
                                        .child("显示名称"),
                                )
                                .child(Input::new(&state.name_input).cleanable(true)),
                        )
                        .child(
                            v_flex()
                                .gap_1p5()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                                        .text_color(theme.foreground)
                                        .child("所属社区列表"),
                                )
                                .child(
                                    TabBar::new("add_srv_comm_tabs")
                                        .segmented()
                                        .small()
                                        .selected_index(comm_idx)
                                        .on_click(cx.listener(|this, idx: &usize, _, cx| {
                                            this.add_modal_state.community = match *idx {
                                                0 => ServerCommunity::Exg,
                                                1 => ServerCommunity::Zed,
                                                2 => ServerCommunity::Fys,
                                                _ => ServerCommunity::Custom,
                                            };
                                            cx.notify();
                                        }))
                                        .child(Tab::new().label("EXG"))
                                        .child(Tab::new().label("ZED"))
                                        .child(Tab::new().label("FYS"))
                                        .child(Tab::new().label("全局通用")),
                                ),
                        )
                        .child(
                            h_flex()
                                .gap_3()
                                .child(
                                    v_flex()
                                        .flex_1()
                                        .gap_1p5()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(gpui_kit::FontWeight::MEDIUM)
                                                .text_color(theme.foreground)
                                                .child("玩法分组"),
                                        )
                                        .child(Input::new(&state.group_input)),
                                )
                                .child(
                                    v_flex()
                                        .flex_1()
                                        .gap_1p5()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(gpui_kit::FontWeight::MEDIUM)
                                                .text_color(theme.foreground)
                                                .child("节点地区"),
                                        )
                                        .child(Input::new(&state.region_input)),
                                ),
                        ),
                )
                .child(
                    h_flex()
                        .justify_end()
                        .gap_2()
                        .pt_2()
                        .border_t_1()
                        .border_color(theme.border)
                        .child(Button::new("cancel_add_srv").outline().label("取消").on_click(
                            cx.listener(|this, _, _, cx| {
                                this.add_modal_state.open = false;
                                cx.notify();
                            }),
                        ))
                        .child(
                            Button::new("save_add_srv")
                                .primary()
                                .icon(IconName::Plus)
                                .label("保存并添加")
                                .disabled(parsed.is_none())
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if let Some(cfg) = this.add_modal_state.build_config(cx) {
                                        let name = cfg.name.clone();
                                        this.data.custom_servers.push(cfg);
                                        this.save_data();
                                        this.add_modal_state.open = false;
                                        this.trigger_refresh(None);
                                        this.show_toast(format!("已添加自定义服务器：{name}"), cx);
                                    }
                                })),
                        ),
                ),
        )
}
