use gpui_kit::assets::IconName;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    scroll::ScrollableElement as _,
    v_flex,
};
use gpui_kit::{
    Context, InteractiveElement as _, IntoElement, ParentElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _, px,
};

use crate::models::LogKind;
use crate::services::sound;
use crate::ui::LauncherApp;

pub fn render_auto_join_bar(
    app: &LauncherApp,
    _window: &mut Window,
    cx: &mut Context<LauncherApp>,
) -> impl IntoElement {
    let theme = cx.theme();
    let aj = &app.auto_join;
    let task_count = aj.tasks.len();

    let mut sorted_tasks: Vec<_> = aj.tasks.values().cloned().collect();
    sorted_tasks.sort_by(|a, b| a.server.display_name.cmp(&b.server.display_name));

    let status_summary = if let Some(v) = &aj.verifying {
        format!("正在校验进服 · {} ({}s)", v.server_name, v.remaining_sec)
    } else if task_count == 1 {
        let t = &sorted_tasks[0];
        format!(
            "挤服中 · {} · 当前 {}/{} (阈值 ≤{}) · 已检测 {} 次",
            t.server.display_name,
            t.current_players,
            t.max_players,
            t.target_max_players,
            t.attempts
        )
    } else {
        format!("多服并发挤服中 · 共 {task_count} 个服务器轮询监测空位")
    };

    v_flex()
        .w_full()
        .bg(theme.secondary)
        .border_t_1()
        .border_color(theme.border)
        .px_4()
        .py_2()
        .gap_2()
        .child(
            h_flex()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    h_flex()
                        .items_center()
                        .gap_2()
                        .min_w_0()
                        .child(
                            div()
                                .size(px(8.))
                                .rounded_full()
                                .bg(if aj.verifying.is_some() {
                                    theme.success
                                } else {
                                    theme.warning
                                }),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                .text_color(theme.foreground)
                                .truncate()
                                .child(status_summary),
                        ),
                )
                .child(
                    h_flex()
                        .items_center()
                        .gap_1p5()
                        .flex_shrink_0()
                        .when(aj.verifying.is_some(), |el| {
                            el.child(
                                Button::new("aj_confirm_ok")
                                    .primary()
                                    .small()
                                    .label("已成功进入")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.backend.confirm_auto_join();
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("aj_resume_now")
                                    .outline()
                                    .small()
                                    .label("立即重挤")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.backend.resume_auto_join();
                                        cx.notify();
                                    })),
                            )
                        })
                        .child(
                            Button::new("aj_test_sound")
                                .ghost()
                                .small()
                                .icon(IconName::Volume2)
                                .on_click(cx.listener(|this, _, _, _| {
                                    sound::play_success_sound(this.data.settings.sound_volume);
                                })),
                        )
                        .child(
                            Button::new("aj_toggle_expand")
                                .outline()
                                .small()
                                .label(if app.auto_join_expanded { "收起日志" } else { "队列详情" })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.auto_join_expanded = !this.auto_join_expanded;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("aj_stop_all")
                                .danger()
                                .small()
                                .label("全部停止")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.stop_all_auto_join(cx);
                                })),
                        ),
                ),
        )
        .when(app.auto_join_expanded, |el| {
            el.child(
                v_flex()
                    .gap_2()
                    .pt_2()
                    .border_t_1()
                    .border_color(theme.border)
                    .children(sorted_tasks.into_iter().map(|t| {
                        let sid = t.server.id.clone();
                        let sid_dec = sid.clone();
                        let sid_inc = sid.clone();
                        let cur_thr = t.target_max_players;
                        let max_p = (t.max_players.max(1)) as u32;
                        h_flex()
                            .items_center()
                            .justify_between()
                            .px_2p5()
                            .py_1p5()
                            .rounded_md()
                            .bg(theme.background)
                            .border_1()
                            .border_color(theme.border)
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(gpui_kit::FontWeight::MEDIUM)
                                            .text_color(theme.foreground)
                                            .child(t.server.display_name.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.muted_foreground)
                                            .child(format!(
                                                "{}/{} · 第 {} 次检测",
                                                t.current_players, t.max_players, t.attempts
                                            )),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_1p5()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.muted_foreground)
                                            .child(format!("空位阈值 ≤{cur_thr}")),
                                    )
                                    .child(
                                        Button::new(("aj_thr_dec", t.server.port as usize))
                                            .outline()
                                            .xsmall()
                                            .label("-")
                                            .disabled(cur_thr <= 1)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                if let Some(task) =
                                                    this.auto_join.tasks.get(&sid_dec).cloned()
                                                {
                                                    this.start_or_toggle_auto_join(
                                                        &task.server,
                                                        Some(cur_thr.saturating_sub(1).max(1)),
                                                        cx,
                                                    );
                                                }
                                            })),
                                    )
                                    .child(
                                        Button::new(("aj_thr_inc", t.server.port as usize))
                                            .outline()
                                            .xsmall()
                                            .label("+")
                                            .disabled(cur_thr >= max_p)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                if let Some(task) =
                                                    this.auto_join.tasks.get(&sid_inc).cloned()
                                                {
                                                    this.start_or_toggle_auto_join(
                                                        &task.server,
                                                        Some((cur_thr + 1).min(max_p)),
                                                        cx,
                                                    );
                                                }
                                            })),
                                    )
                                    .child(
                                        Button::new(("aj_stop_one", t.server.port as usize))
                                            .ghost()
                                            .xsmall()
                                            .icon(IconName::X)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.stop_auto_join_one(&sid, cx);
                                            })),
                                    ),
                            )
                    }))
                    .child(
                        v_flex()
                            .id("aj_logs_box")
                            .max_h(px(110.))
                            .overflow_y_scrollbar()
                            .rounded_md()
                            .bg(theme.background)
                            .border_1()
                            .border_color(theme.border)
                            .p_2()
                            .gap_1()
                            .children(aj.logs.iter().rev().take(12).map(|entry| {
                                let c = match entry.kind {
                                    LogKind::Success => theme.success,
                                    LogKind::Warn => theme.warning,
                                    LogKind::Info => theme.muted_foreground,
                                };
                                h_flex().gap_2().items_center().child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .child(entry.time.clone()),
                                )
                                .child(div().text_xs().text_color(c).child(entry.text.clone()))
                            })),
                    ),
            )
        })
}
