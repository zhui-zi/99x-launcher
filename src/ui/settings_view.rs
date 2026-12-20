use gpui_kit::assets::IconName;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Theme,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::Input,
    scroll::ScrollableElement as _,
    switch::Switch,
    tab::{Tab, TabBar},
    v_flex,
};
use gpui_kit::{
    Context, InteractiveElement as _, IntoElement, ParentElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _, px,
};

use crate::models::{CloseBehavior, LaunchMode, RegionFlag, ThemeMode};
use crate::services::{sound, updater};
use crate::ui::LauncherApp;
use crate::ui::theme::apply_theme_mode;

pub fn render_settings_view(
    app: &LauncherApp,
    _window: &mut Window,
    cx: &mut Context<LauncherApp>,
) -> impl IntoElement {
    let theme = cx.theme().clone();
    let s = &app.data.settings;

    let theme_idx = match s.theme {
        ThemeMode::System => 0,
        ThemeMode::Light => 1,
        ThemeMode::Dark => 2,
    };
    let close_idx = if s.close_behavior == CloseBehavior::Tray {
        0
    } else {
        1
    };
    let launch_mode_idx = match s.launch_mode {
        LaunchMode::SteamRungameid => 0,
        LaunchMode::SteamConnect => 1,
    };
    let region_flag_idx = match s.region_flag {
        RegionFlag::Worldwide => 0,
        RegionFlag::Perfectworld => 1,
        RegionFlag::None => 2,
    };

    let refresh_options: [(u32, &str); 5] = [
        (0, "关闭"),
        (10, "10 秒"),
        (15, "15 秒"),
        (30, "30 秒"),
        (60, "60 秒"),
    ];
    let refresh_idx = refresh_options
        .iter()
        .position(|(v, _)| *v == s.auto_refresh_interval_sec)
        .unwrap_or(2);

    v_flex()
        .id("settings_scroll")
        .size_full()
        .overflow_y_scrollbar()
        .p_6()
        .gap_5()
        .child(
            v_flex()
                .max_w(px(760.))
                .gap_5()
                .child(
                    v_flex()
                        .gap_1()
                        .child(
                            div()
                                .text_lg()
                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                .text_color(theme.foreground)
                                .child("设置"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child("99x launcher · Native Rust + GPUI Kit"),
                        ),
                )
                // Section 1: Game Paths & GSI
                .child(
                    settings_card(
                        "游戏路径与 CS2 GSI 集成",
                        "用于启动 CS2、读写 CFG 目录、扫描创意工坊地图以及自动校验进服状态",
                        &theme,
                    )
                    .child(
                        v_flex()
                            .gap_1p5()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                                    .text_color(theme.foreground)
                                    .child("CS2 安装目录"),
                            )
                            .child(
                                h_flex()
                                    .gap_2()
                                    .items_center()
                                    .child(div().flex_1().child(Input::new(&app.cs2_path_input)))
                                    .child(
                                        Button::new("pick_cs2_dir")
                                            .outline()
                                            .icon(IconName::Folder)
                                            .label("浏览")
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                if let Some(p) = rfd::FileDialog::new().pick_folder()
                                                {
                                                    let s = p.to_string_lossy().to_string();
                                                    this.data.settings.cs2_path = s.clone();
                                                    this.cs2_path_input.update(cx, |st, cx| {
                                                        st.set_value(s.clone(), window, cx)
                                                    });
                                                    this.save_data();
                                                    this.backend.ensure_gsi_config(s, true);
                                                    cx.notify();
                                                }
                                            })),
                                    ),
                            ),
                    )
                    .child(
                        v_flex()
                            .gap_1p5()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                                    .text_color(theme.foreground)
                                    .child("Steam 安装目录"),
                            )
                            .child(
                                h_flex()
                                    .gap_2()
                                    .items_center()
                                    .child(div().flex_1().child(Input::new(&app.steam_path_input)))
                                    .child(
                                        Button::new("pick_steam_dir")
                                            .outline()
                                            .icon(IconName::Folder)
                                            .label("浏览")
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                if let Some(p) = rfd::FileDialog::new().pick_folder()
                                                {
                                                    let s = p.to_string_lossy().to_string();
                                                    this.data.settings.steam_path = s.clone();
                                                    this.steam_path_input.update(cx, |st, cx| {
                                                        st.set_value(s, window, cx)
                                                    });
                                                    this.save_data();
                                                    cx.notify();
                                                }
                                            })),
                                    ),
                            ),
                    )
                    .child(
                        h_flex()
                            .items_center()
                            .justify_between()
                            .pt_1()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(if app.gsi_state.config_installed {
                                        theme.success
                                    } else {
                                        theme.muted_foreground
                                    })
                                    .child(if app.gsi_state.config_installed {
                                        "✓ GSI 配置文件已安装 (127.0.0.1:49970)"
                                    } else {
                                        "GSI 配置文件尚未安装"
                                    }),
                            )
                            .child(
                                h_flex()
                                    .gap_2()
                                    .child(
                                        Button::new("auto_detect_paths")
                                            .outline()
                                            .label("自动检测路径")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.backend.detect_paths_async();
                                                this.show_toast("正在自动检测 Steam 与 CS2 路径...", cx);
                                            })),
                                    )
                                    .child(
                                        Button::new("install_gsi_btn")
                                            .primary()
                                            .label("安装 / 修复 GSI 配置")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                let cs2 = this.cs2_path_input.read(cx).value().to_string();
                                                this.data.settings.cs2_path = cs2.clone();
                                                this.save_data();
                                                this.backend.ensure_gsi_config(cs2, false);
                                                cx.notify();
                                            })),
                                    ),
                            ),
                    ),
                )
                // Section 2: Launch Protocol & Args
                .child(
                    settings_card(
                        "进服连接协议与启动参数",
                        "推荐使用 rungameid/730 协议，显式指定 CS2 AppID 避免「服务器指定的 app id 无效」报错",
                        &theme,
                    )
                    .child(
                        setting_row(
                            "连接协议模式",
                            "ZED 社区服始终自动使用 rungameid/730（与 ZED 官网一致）",
                            TabBar::new("settings_launch_mode_tabs")
                                .segmented()
                                .selected_index(launch_mode_idx)
                                .on_click(cx.listener(|this, idx: &usize, _, cx| {
                                    this.data.settings.launch_mode = if *idx == 0 {
                                        LaunchMode::SteamRungameid
                                    } else {
                                        LaunchMode::SteamConnect
                                    };
                                    this.save_data();
                                    cx.notify();
                                }))
                                .child(Tab::new().label("rungameid/730（推荐）"))
                                .child(Tab::new().label("steam://connect")),
                            &theme,
                        ),
                    )
                    .child(
                        setting_row(
                            "区服启动参数",
                            "仅在 CS2 未运行时随 rungameid/730 附加（-worldwide 可防地图错误 15）",
                            TabBar::new("settings_region_flag_tabs")
                                .segmented()
                                .selected_index(region_flag_idx)
                                .on_click(cx.listener(|this, idx: &usize, _, cx| {
                                    this.data.settings.region_flag = match *idx {
                                        0 => RegionFlag::Worldwide,
                                        1 => RegionFlag::Perfectworld,
                                        _ => RegionFlag::None,
                                    };
                                    this.save_data();
                                    cx.notify();
                                }))
                                .child(Tab::new().label("-worldwide"))
                                .child(Tab::new().label("-perfectworld"))
                                .child(Tab::new().label("不附加")),
                            &theme,
                        ),
                    )
                    .child(
                        v_flex()
                            .gap_1p5()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                                    .text_color(theme.foreground)
                                    .child("额外启动参数（可选，仅冷启动时附加）"),
                            )
                            .child(Input::new(&app.extra_launch_args_input)),
                    ),
                )
                // Section 3: Appearance & Refresh
                .child(
                    settings_card(
                        "外观与刷新行为",
                        "切换明暗主题、自动刷新频率与系统托盘行为",
                        &theme,
                    )
                    .child(
                        setting_row(
                            "界面主题",
                            "支持跟随 Windows 系统深浅色模式",
                            TabBar::new("settings_theme_tabs")
                                .segmented()
                                .selected_index(theme_idx)
                                .on_click(cx.listener(|this, idx: &usize, _, cx| {
                                    let next = match *idx {
                                        0 => ThemeMode::System,
                                        1 => ThemeMode::Light,
                                        _ => ThemeMode::Dark,
                                    };
                                    this.data.settings.theme = next;
                                    this.save_data();
                                    apply_theme_mode(next, cx);
                                    cx.notify();
                                }))
                                .child(Tab::new().label("跟随系统"))
                                .child(Tab::new().label("浅色"))
                                .child(Tab::new().label("深色")),
                            &theme,
                        ),
                    )
                    .child(
                        setting_row(
                            "自动刷新间隔",
                            "后台轮询社区接口与 UDP A2S 实时人数/延迟",
                            TabBar::new("settings_refresh_tabs")
                                .segmented()
                                .selected_index(refresh_idx)
                                .on_click(cx.listener(move |this, idx: &usize, _, cx| {
                                    if let Some(&(sec, _)) = refresh_options.get(*idx) {
                                        this.data.settings.auto_refresh_interval_sec = sec;
                                        this.countdown_sec = sec.max(1);
                                        this.save_data();
                                        cx.notify();
                                    }
                                }))
                                .children(refresh_options.iter().map(|(_, lbl)| Tab::new().label(*lbl))),
                            &theme,
                        ),
                    )
                    .child(
                        setting_row(
                            "点击关闭按钮时",
                            "隐藏到系统托盘可保持换图监控与自动挤服持续运行",
                            TabBar::new("settings_close_tabs")
                                .segmented()
                                .selected_index(close_idx)
                                .on_click(cx.listener(|this, idx: &usize, _, cx| {
                                    this.data.settings.close_behavior = if *idx == 0 {
                                        CloseBehavior::Tray
                                    } else {
                                        CloseBehavior::Exit
                                    };
                                    this.save_data();
                                    cx.notify();
                                }))
                                .child(Tab::new().label("隐藏到托盘"))
                                .child(Tab::new().label("直接退出")),
                            &theme,
                        ),
                    )
                    .child(
                        setting_row(
                            "提示音通知",
                            "挤服成功或换图提醒时播放柔和提示音",
                            h_flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    Switch::new("settings_sound_sw")
                                        .checked(s.sound_enabled)
                                        .on_click(cx.listener(|this, v: &bool, _, cx| {
                                            this.data.settings.sound_enabled = *v;
                                            this.save_data();
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    Button::new("settings_test_sound")
                                        .outline()
                                        .icon(IconName::Volume2)
                                        .label("试听")
                                        .on_click(cx.listener(|this, _, _, _| {
                                            sound::play_success_sound(this.data.settings.sound_volume);
                                        })),
                                ),
                            &theme,
                        ),
                    ),
                )
                // Section 3: About & Updates
                .child(
                    settings_card(
                        "关于与版本更新",
                        "检查 GitHub Releases 最新版本",
                        &theme,
                    )
                    .child(
                        h_flex()
                            .items_center()
                            .justify_between()
                            .child(
                                v_flex()
                                    .gap_0p5()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(gpui_kit::FontWeight::MEDIUM)
                                            .text_color(theme.foreground)
                                            .child(format!("当前版本 v{}", updater::app_version())),
                                    )
                                    .when_some(app.settings_status_msg.clone(), |el, msg| {
                                        el.child(
                                            div()
                                                .text_xs()
                                                .text_color(theme.muted_foreground)
                                                .child(msg),
                                        )
                                    }),
                            )
                            .child(
                                h_flex()
                                    .gap_2()
                                    .child(
                                        Button::new("open_github_btn")
                                            .outline()
                                            .icon(IconName::ExternalLink)
                                            .label("GitHub")
                                            .on_click(|_, _, _| {
                                                let _ = open::that(updater::GITHUB_REPO_URL);
                                            }),
                                    )
                                    .child(
                                        Button::new("check_upd_btn")
                                            .primary()
                                            .label(if app.checking_update {
                                                "检查中..."
                                            } else {
                                                "检查更新"
                                            })
                                            .disabled(app.checking_update)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.checking_update = true;
                                                this.backend.check_update(false);
                                                cx.notify();
                                            })),
                                    ),
                            ),
                    ),
                ),
        )
}

fn settings_card(title: &str, desc: &str, theme: &Theme) -> gpui_kit::Div {
    v_flex()
        .rounded_xl()
        .bg(theme.secondary.opacity(0.4))
        .border_1()
        .border_color(theme.border)
        .p_4()
        .gap_3p5()
        .child(
            v_flex()
                .gap_0p5()
                .pb_2()
                .border_b_1()
                .border_color(theme.border)
                .child(
                    div()
                        .text_sm()
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .text_color(theme.foreground)
                        .child(title.to_string()),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(desc.to_string()),
                ),
        )
}

fn setting_row(
    title: &str,
    desc: &str,
    control: impl IntoElement,
    theme: &Theme,
) -> impl IntoElement {
    h_flex()
        .items_center()
        .justify_between()
        .gap_4()
        .child(
            v_flex()
                .gap_0p5()
                .child(
                    div()
                        .text_sm()
                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                        .text_color(theme.foreground)
                        .child(title.to_string()),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(desc.to_string()),
                ),
        )
        .child(control)
}
