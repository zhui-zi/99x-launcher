use std::collections::{HashMap, HashSet};

use gpui_kit::assets::IconName;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, Theme,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::Input,
    progress::Progress,
    scroll::ScrollableElement as _,
    switch::Switch,
    tab::{Tab, TabBar},
    v_flex,
};
use gpui_kit::{
    Context, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window, div, prelude::FluentBuilder as _, px,
};

use crate::data::grouping::{ServerGroupBucket, difficulty_visual, group_servers, ping_color};
use crate::models::{CommunityId, DifficultyLevel, ServerItem, SortMode, ViewMode};
use crate::ui::LauncherApp;
use crate::ui::theme::{difficulty_pill, status_dot};

pub struct ServersViewState {
    pub selected_group: String,
    pub selected_difficulty: Option<DifficultyLevel>,
    pub hide_empty: bool,
    pub only_joinable: bool,
    pub collapsed_groups: HashSet<String>,
    pub expanded_communities: HashSet<CommunityId>,
}

impl Default for ServersViewState {
    fn default() -> Self {
        let mut expanded = HashSet::new();
        expanded.insert(CommunityId::Exg);
        Self {
            selected_group: "ALL".to_string(),
            selected_difficulty: None,
            hide_empty: false,
            only_joinable: false,
            collapsed_groups: HashSet::new(),
            expanded_communities: expanded,
        }
    }
}

pub fn render_servers_view(
    app: &LauncherApp,
    all_servers: &[ServerItem],
    _window: &mut Window,
    cx: &mut Context<LauncherApp>,
) -> impl IntoElement {
    let theme = cx.theme().clone();
    let dark = theme.is_dark();

    let fav_set: HashSet<String> = app.data.favorites.iter().cloned().collect();
    let watch_set: HashSet<String> = app.data.watched_server_ids.iter().cloned().collect();
    let aj_ids: HashSet<String> = app.auto_join.tasks.keys().cloned().collect();
    let inspected_id = app.drawer_state.server_id.clone();

    let mut grp_map: HashMap<String, (i32, usize, u32)> = HashMap::new();
    for s in all_servers {
        let e = grp_map
            .entry(s.group.clone())
            .or_insert((s.group_order, 0, 0));
        e.1 += 1;
        e.2 += s.players;
    }
    let mut active_groups: Vec<(String, i32, usize, u32)> = grp_map
        .into_iter()
        .map(|(n, (ord, cnt, pl))| (n, ord, cnt, pl))
        .collect();
    active_groups.sort_by_key(|x| x.1);

    let search_q = app.search_input.read(cx).value().trim().to_lowercase();
    let filtered: Vec<ServerItem> = all_servers
        .iter()
        .filter(|s| {
            let sel = app.servers_view_state.selected_group.as_str();
            if sel == "FAV" && !fav_set.contains(&s.id) {
                return false;
            }
            if sel == "WATCH" && !watch_set.contains(&s.id) {
                return false;
            }
            if sel != "ALL" && sel != "FAV" && sel != "WATCH" && s.group != sel {
                return false;
            }
            if let Some(d) = app.servers_view_state.selected_difficulty {
                if s.map_difficulty != d {
                    return false;
                }
            }
            if app.servers_view_state.hide_empty && s.players == 0 {
                return false;
            }
            if app.servers_view_state.only_joinable
                && (!s.online || (s.max_players > 0 && s.players >= s.max_players))
            {
                return false;
            }
            if !search_q.is_empty() {
                let hay = format!(
                    "{} {} {} {} {} {} {}",
                    s.display_name,
                    s.full_title,
                    s.map,
                    s.map_display_name,
                    s.address,
                    s.group,
                    s.map_difficulty.label()
                )
                .to_lowercase();
                if !hay.contains(&search_q) {
                    return false;
                }
            }
            true
        })
        .cloned()
        .collect();

    let filtered_count = filtered.len();
    let total_count = all_servers.len();
    let buckets = group_servers(
        filtered,
        app.data.settings.sort_by,
        app.data.settings.sort_in_group,
    );

    // Build Expandable Community Accordion Tree (scales cleanly to unlimited communities!)
    let mut comm_nodes = Vec::with_capacity(CommunityId::ALL.len());
    for (ci, &comm) in CommunityId::ALL.iter().enumerate() {
        let is_active = app.data.settings.active_community == comm;
        let is_expanded = app.servers_view_state.expanded_communities.contains(&comm);

        let comm_count = if is_active {
            total_count
        } else {
            app.community_cache.get(&comm).map(|v| v.len()).unwrap_or(0)
        };

        // Gather groups for this community (live A2S for active, cached for inactive)
        let comm_groups: Vec<(String, u32)> = if is_active {
            active_groups
                .iter()
                .map(|(n, _, _, pl)| (n.clone(), *pl))
                .collect()
        } else {
            let mut m: HashMap<String, (i32, u32)> = HashMap::new();
            if let Some(raw_list) = app.community_cache.get(&comm) {
                for r in raw_list {
                    let e = m.entry(r.group.clone()).or_insert((r.group_order, 0));
                    e.1 += r.players;
                }
            }
            let mut v: Vec<_> = m.into_iter().map(|(n, (ord, pl))| (n, ord, pl)).collect();
            v.sort_by_key(|x| x.1);
            v.into_iter().map(|(n, _, pl)| (n, pl)).collect()
        };

        let header = h_flex()
            .id(("comm_node_hdr", ci))
            .w_full()
            .h(px(38.))
            .px_2p5()
            .rounded_lg()
            .items_center()
            .justify_between()
            .gap_2()
            .cursor_pointer()
            .when(is_active, |el| {
                el.bg(theme.accent)
                    .text_color(theme.accent_foreground)
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
            })
            .when(!is_active, |el| {
                el.text_color(theme.sidebar_foreground)
                    .hover(|s| s.bg(theme.sidebar_accent))
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                if this.data.settings.active_community != comm {
                    this.data.settings.active_community = comm;
                    this.servers_view_state.selected_group = "ALL".to_string();
                    this.servers_view_state.expanded_communities.insert(comm);
                    this.save_data();
                    this.trigger_refresh(Some(comm));
                } else if this
                    .servers_view_state
                    .expanded_communities
                    .contains(&comm)
                {
                    this.servers_view_state.expanded_communities.remove(&comm);
                } else {
                    this.servers_view_state.expanded_communities.insert(comm);
                }
                cx.notify();
            }))
            .child(
                h_flex()
                    .items_center()
                    .gap_2()
                    .min_w_0()
                    .child(
                        Icon::new(if is_expanded {
                            IconName::ChevronDown
                        } else {
                            IconName::ChevronRight
                        })
                        .small()
                        .text_color(if is_active {
                            theme.primary
                        } else {
                            theme.muted_foreground
                        }),
                    )
                    .child(
                        div()
                            .text_size(px(14.))
                            .truncate()
                            .child(comm.display_name().to_string()),
                    ),
            )
            .child(
                div()
                    .px_2()
                    .py(px(1.5))
                    .rounded_full()
                    .bg(if is_active {
                        theme.background.opacity(0.7)
                    } else {
                        theme.secondary
                    })
                    .text_size(px(12.))
                    .text_color(if is_active {
                        theme.primary
                    } else {
                        theme.muted_foreground
                    })
                    .flex_shrink_0()
                    .child(format!("{comm_count} 服")),
            );

        let mut node = v_flex().gap_1().child(header);

        if is_expanded {
            let mut sub_items = Vec::new();
            sub_items.push(sidebar_sub_row(
                ("comm_all", ci),
                is_active && app.servers_view_state.selected_group == "ALL",
                "全部服务器",
                format!("{comm_count}"),
                cx.listener(move |this, _, _, cx| {
                    if this.data.settings.active_community != comm {
                        this.data.settings.active_community = comm;
                        this.save_data();
                        this.trigger_refresh(Some(comm));
                    }
                    this.servers_view_state.selected_group = "ALL".to_string();
                    cx.notify();
                }),
                &theme,
            ));

            for (gi, (gname, players)) in comm_groups.into_iter().enumerate() {
                let selected = is_active && app.servers_view_state.selected_group == gname;
                let g_click = gname.clone();
                sub_items.push(sidebar_sub_row(
                    ("comm_grp", ci * 100 + gi),
                    selected,
                    &gname,
                    format!("{players} 人"),
                    cx.listener(move |this, _, _, cx| {
                        if this.data.settings.active_community != comm {
                            this.data.settings.active_community = comm;
                            this.save_data();
                            this.trigger_refresh(Some(comm));
                        }
                        this.servers_view_state.selected_group = g_click.clone();
                        cx.notify();
                    }),
                    &theme,
                ));
            }

            node = node.child(
                v_flex()
                    .ml_3p5()
                    .pl_2p5()
                    .border_l_1()
                    .border_color(theme.sidebar_border)
                    .gap_0p5()
                    .children(sub_items),
            );
        }

        comm_nodes.push(node);
    }

    let diff_chips: Vec<_> = DifficultyLevel::ALL
        .iter()
        .enumerate()
        .map(|(i, &d)| {
            let active = app.servers_view_state.selected_difficulty == Some(d);
            diff_filter_chip(
                ("diff_chip", i),
                active,
                d.label(),
                cx.listener(move |this, _, _, cx| {
                    this.servers_view_state.selected_difficulty = Some(d);
                    cx.notify();
                }),
                &theme,
            )
        })
        .collect();

    let sidebar = v_flex()
        .w(px(268.))
        .h_full()
        .flex_shrink_0()
        .bg(theme.sidebar)
        .border_r_1()
        .border_color(theme.sidebar_border)
        .child(
            // Scrollable Expandable Community Tree + Quick Views + Filters
            v_flex()
                .id("srv_sidebar_scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scrollbar()
                .p_3()
                .gap_2()
                // Quick Views
                .child(
                    v_flex()
                        .gap_1()
                        .child(sidebar_row(
                            "nav_fav",
                            app.servers_view_state.selected_group == "FAV",
                            Some(IconName::Star),
                            "我的收藏",
                            format!("{}", fav_set.len()),
                            cx.listener(|this, _, _, cx| {
                                this.servers_view_state.selected_group = "FAV".to_string();
                                cx.notify();
                            }),
                            &theme,
                        ))
                        .child(sidebar_row(
                            "nav_watch",
                            app.servers_view_state.selected_group == "WATCH",
                            Some(IconName::Bell),
                            "换图监控中",
                            format!("{}", watch_set.len()),
                            cx.listener(|this, _, _, cx| {
                                this.servers_view_state.selected_group = "WATCH".to_string();
                                cx.notify();
                            }),
                            &theme,
                        )),
                )
                // Expandable Community Tree
                .child(
                    v_flex()
                        .pt_2p5()
                        .border_t_1()
                        .border_color(theme.sidebar_border)
                        .gap_1p5()
                        .child(
                            div()
                                .px_2()
                                .text_size(px(12.5))
                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                .text_color(theme.muted_foreground)
                                .child("社区服务器（点击展开）"),
                        )
                        .children(comm_nodes),
                )
                // Difficulty Filter Pills
                .child(
                    v_flex()
                        .pt_3()
                        .mt_1()
                        .border_t_1()
                        .border_color(theme.sidebar_border)
                        .px_1()
                        .gap_2()
                        .child(
                            div()
                                .px_1()
                                .text_size(px(12.5))
                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                .text_color(theme.muted_foreground)
                                .child("地图难度"),
                        )
                        .child(
                            h_flex()
                                .flex_wrap()
                                .gap_1p5()
                                .child(diff_filter_chip(
                                    "diff_all",
                                    app.servers_view_state.selected_difficulty.is_none(),
                                    "全部",
                                    cx.listener(|this, _, _, cx| {
                                        this.servers_view_state.selected_difficulty = None;
                                        cx.notify();
                                    }),
                                    &theme,
                                ))
                                .children(diff_chips),
                        ),
                )
                // Native Medium Switch Filters
                .child(
                    v_flex()
                        .pt_3()
                        .mt_1()
                        .border_t_1()
                        .border_color(theme.sidebar_border)
                        .px_1p5()
                        .gap_2p5()
                        .child(
                            div()
                                .text_size(px(12.5))
                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                .text_color(theme.muted_foreground)
                                .child("显示选项"),
                        )
                        .child(
                            Switch::new("sw_hide_empty")
                                .checked(app.servers_view_state.hide_empty)
                                .label("隐藏空服")
                                .on_click(cx.listener(|this, checked: &bool, _, cx| {
                                    this.servers_view_state.hide_empty = *checked;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Switch::new("sw_only_joinable")
                                .checked(app.servers_view_state.only_joinable)
                                .label("仅看有空位")
                                .on_click(cx.listener(|this, checked: &bool, _, cx| {
                                    this.servers_view_state.only_joinable = *checked;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Switch::new("sw_sort_in_group")
                                .checked(app.data.settings.sort_in_group)
                                .label("按玩法分组")
                                .on_click(cx.listener(|this, checked: &bool, _, cx| {
                                    this.data.settings.sort_in_group = *checked;
                                    this.save_data();
                                    cx.notify();
                                })),
                        ),
                ),
        )
        .child(
            // Bottom Add Custom Server Button (Full Medium Size)
            div()
                .p_3()
                .border_t_1()
                .border_color(theme.sidebar_border)
                .child(
                    Button::new("sidebar_add_custom_srv")
                        .outline()
                        .w_full()
                        .icon(IconName::Plus)
                        .label("添加自定义服务器")
                        .on_click(cx.listener(|this, _, window, cx| {
                            let comm = this.data.settings.active_community;
                            this.add_modal_state.open_for(comm, window, cx);
                            cx.notify();
                        })),
                ),
        );

    let view_idx = if app.data.settings.view_mode == ViewMode::Table {
        0
    } else {
        1
    };

    let main_pane = v_flex()
        .flex_1()
        .min_w_0()
        .h_full()
        .bg(theme.background)
        .p_4()
        .gap_3p5()
        .child(
            // Modern Comfortable Toolbar Strip (Medium size controls!)
            h_flex()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    h_flex()
                        .items_center()
                        .gap_2p5()
                        .flex_1()
                        .max_w(px(500.))
                        .child(
                            div().flex_1().child(
                                Input::new(&app.search_input)
                                    .cleanable(true)
                                    .prefix(Icon::new(IconName::Search).small()),
                            ),
                        )
                        .child(
                            div()
                                .px_3()
                                .py_1p5()
                                .rounded_full()
                                .bg(theme.secondary)
                                .text_size(px(13.))
                                .text_color(theme.muted_foreground)
                                .flex_shrink_0()
                                .child(format!("{filtered_count} / {total_count} 服")),
                        ),
                )
                .child(
                    h_flex()
                        .items_center()
                        .gap_2()
                        .flex_shrink_0()
                        .child(
                            Button::new("sort_cycle_btn")
                                .outline()
                                .icon(IconName::ArrowUpDown)
                                .label(app.data.settings.sort_by.label())
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let idx = SortMode::ALL
                                        .iter()
                                        .position(|&m| m == this.data.settings.sort_by)
                                        .unwrap_or(0);
                                    let next = SortMode::ALL[(idx + 1) % SortMode::ALL.len()];
                                    this.data.settings.sort_by = next;
                                    this.save_data();
                                    cx.notify();
                                })),
                        )
                        .child(
                            TabBar::new("view_mode_tabs")
                                .segmented()
                                .selected_index(view_idx)
                                .on_click(cx.listener(|this, idx: &usize, _, cx| {
                                    let next = if *idx == 0 {
                                        ViewMode::Table
                                    } else {
                                        ViewMode::Card
                                    };
                                    if this.data.settings.view_mode != next {
                                        this.data.settings.view_mode = next;
                                        this.save_data();
                                        cx.notify();
                                    }
                                }))
                                .child(
                                    Tab::new().child(
                                        h_flex()
                                            .items_center()
                                            .gap_1p5()
                                            .text_sm()
                                            .child(Icon::new(IconName::List).small())
                                            .child("列表"),
                                    ),
                                )
                                .child(
                                    Tab::new().child(
                                        h_flex()
                                            .items_center()
                                            .gap_1p5()
                                            .text_sm()
                                            .child(Icon::new(IconName::LayoutGrid).small())
                                            .child("卡片"),
                                    ),
                                ),
                        )
                        .child(
                            Button::new("manual_refresh_btn")
                                .outline()
                                .icon(IconName::RefreshCw)
                                .label("刷新")
                                .disabled(app.is_refreshing)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.trigger_refresh(None);
                                    cx.notify();
                                })),
                        ),
                ),
        )
        .child(
            // Main Server Content
            if buckets.is_empty() {
                v_flex()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .rounded_xl()
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.secondary.opacity(0.35))
                    .gap_2p5()
                    .child(
                        Icon::new(IconName::Server)
                            .large()
                            .text_color(theme.muted_foreground),
                    )
                    .child(
                        div()
                            .text_base()
                            .text_color(theme.muted_foreground)
                            .child("未找到符合筛选条件的服务器，试试清空搜索词或切换筛选"),
                    )
                    .into_any_element()
            } else {
                match app.data.settings.view_mode {
                    ViewMode::Table => render_table_buckets(
                        app,
                        buckets,
                        &fav_set,
                        &watch_set,
                        &aj_ids,
                        inspected_id.as_deref(),
                        dark,
                        cx,
                    )
                    .into_any_element(),
                    ViewMode::Card => render_card_buckets(
                        app,
                        buckets,
                        &fav_set,
                        &watch_set,
                        &aj_ids,
                        inspected_id.as_deref(),
                        dark,
                        cx,
                    )
                    .into_any_element(),
                }
            },
        );

    h_flex()
        .size_full()
        .min_h_0()
        .child(sidebar)
        .child(main_pane)
}

fn sidebar_row(
    id: impl Into<gpui_kit::ElementId>,
    selected: bool,
    icon: Option<IconName>,
    label: &str,
    right_meta: String,
    on_click: impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
    theme: &Theme,
) -> gpui_kit::AnyElement {
    h_flex()
        .id(id)
        .w_full()
        .h(px(36.))
        .px_2p5()
        .rounded_lg()
        .items_center()
        .justify_between()
        .gap_2()
        .cursor_pointer()
        .when(selected, |el| {
            el.bg(theme.accent)
                .text_color(theme.accent_foreground)
                .font_weight(gpui_kit::FontWeight::MEDIUM)
        })
        .when(!selected, |el| {
            el.text_color(theme.sidebar_foreground)
                .hover(|s| s.bg(theme.sidebar_accent))
        })
        .on_click(on_click)
        .child(
            h_flex()
                .items_center()
                .gap_2()
                .min_w_0()
                .when_some(icon, |el, ic| {
                    el.child(
                        Icon::new(ic).small().text_color(if selected {
                            theme.primary
                        } else {
                            theme.muted_foreground
                        }),
                    )
                })
                .child(div().text_size(px(14.)).truncate().child(label.to_string())),
        )
        .child(
            div()
                .text_size(px(12.5))
                .flex_shrink_0()
                .text_color(if selected {
                    theme.primary
                } else {
                    theme.muted_foreground
                })
                .child(right_meta),
        )
        .into_any_element()
}

fn sidebar_sub_row(
    id: impl Into<gpui_kit::ElementId>,
    selected: bool,
    label: &str,
    right_meta: String,
    on_click: impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
    theme: &Theme,
) -> gpui_kit::AnyElement {
    h_flex()
        .id(id)
        .w_full()
        .h(px(34.))
        .px_2p5()
        .rounded_md()
        .items_center()
        .justify_between()
        .gap_2()
        .cursor_pointer()
        .when(selected, |el| {
            el.bg(theme.accent)
                .text_color(theme.accent_foreground)
                .font_weight(gpui_kit::FontWeight::MEDIUM)
        })
        .when(!selected, |el| {
            el.text_color(theme.sidebar_foreground.opacity(0.9))
                .hover(|s| s.bg(theme.sidebar_accent))
        })
        .on_click(on_click)
        .child(div().text_size(px(13.5)).truncate().child(label.to_string()))
        .child(
            div()
                .text_size(px(12.))
                .flex_shrink_0()
                .text_color(if selected {
                    theme.primary
                } else {
                    theme.muted_foreground
                })
                .child(right_meta),
        )
        .into_any_element()
}

fn diff_filter_chip(
    id: impl Into<gpui_kit::ElementId>,
    active: bool,
    label: &str,
    on_click: impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
    theme: &Theme,
) -> gpui_kit::AnyElement {
    div()
        .id(id)
        .px_2p5()
        .py_1()
        .rounded_md()
        .text_size(px(13.))
        .cursor_pointer()
        .when(active, |el| {
            el.bg(theme.primary)
                .text_color(theme.primary_foreground)
                .font_weight(gpui_kit::FontWeight::MEDIUM)
        })
        .when(!active, |el| {
            el.bg(theme.secondary)
                .text_color(theme.muted_foreground)
                .hover(|s| s.bg(theme.accent).text_color(theme.foreground))
        })
        .on_click(on_click)
        .child(label.to_string())
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn render_table_buckets(
    app: &LauncherApp,
    buckets: Vec<ServerGroupBucket>,
    fav_set: &HashSet<String>,
    watch_set: &HashSet<String>,
    aj_ids: &HashSet<String>,
    inspected_id: Option<&str>,
    dark: bool,
    cx: &mut Context<LauncherApp>,
) -> impl IntoElement {
    let theme = cx.theme().clone();
    let flat_mode = !app.data.settings.sort_in_group && buckets.len() == 1;

    if flat_mode {
        let servers = buckets.into_iter().next().unwrap().servers;
        let mut rows = Vec::with_capacity(servers.len());
        for (i, srv) in servers.into_iter().enumerate() {
            rows.push(render_server_row(
                i,
                srv,
                fav_set,
                watch_set,
                aj_ids,
                inspected_id,
                dark,
                cx,
            ));
        }
        return v_flex()
            .flex_1()
            .min_h_0()
            .rounded_xl()
            .border_1()
            .border_color(theme.border)
            .bg(theme.background)
            .overflow_hidden()
            .child(render_table_header(&theme))
            .child(
                v_flex()
                    .id("flat_srv_table_scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .children(rows),
            )
            .into_any_element();
    }

    let mut group_els = Vec::with_capacity(buckets.len());
    for (bi, bucket) in buckets.into_iter().enumerate() {
        let collapsed = app.servers_view_state.collapsed_groups.contains(&bucket.name);
        let b_name = bucket.name.clone();
        let hdr = render_group_header(bi, &bucket, collapsed, b_name, cx);
        let mut section = v_flex().gap_2().child(hdr);
        if !collapsed {
            let tbl_hdr = render_table_header(&theme);
            let mut rows = Vec::with_capacity(bucket.servers.len());
            for (ri, srv) in bucket.servers.into_iter().enumerate() {
                rows.push(render_server_row(
                    bi * 1000 + ri,
                    srv,
                    fav_set,
                    watch_set,
                    aj_ids,
                    inspected_id,
                    dark,
                    cx,
                ));
            }
            section = section.child(
                v_flex()
                    .rounded_xl()
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.background)
                    .overflow_hidden()
                    .child(tbl_hdr)
                    .children(rows),
            );
        }
        group_els.push(section);
    }

    v_flex()
        .id("grouped_srv_table_scroll")
        .flex_1()
        .min_h_0()
        .overflow_y_scrollbar()
        .gap_3p5()
        .children(group_els)
        .into_any_element()
}

fn render_table_header(theme: &Theme) -> impl IntoElement {
    h_flex()
        .w_full()
        .h(px(40.))
        .px_3p5()
        .gap_3()
        .items_center()
        .bg(theme.secondary.opacity(0.65))
        .border_b_1()
        .border_color(theme.border)
        .text_size(px(13.))
        .font_weight(gpui_kit::FontWeight::MEDIUM)
        .text_color(theme.muted_foreground)
        .child(div().w(px(64.)).flex_shrink_0().child("标记"))
        .child(div().flex_1().min_w(px(200.)).child("服务器"))
        .child(div().flex_1().min_w(px(180.)).child("当前地图"))
        .child(div().w(px(84.)).flex_shrink_0().child("难度"))
        .child(div().w(px(142.)).flex_shrink_0().child("在线人数"))
        .child(div().w(px(64.)).flex_shrink_0().child("延迟"))
        .child(div().w(px(200.)).flex_shrink_0().child("操作"))
}

#[allow(clippy::too_many_arguments)]
fn render_server_row(
    idx: usize,
    srv: ServerItem,
    fav_set: &HashSet<String>,
    watch_set: &HashSet<String>,
    aj_ids: &HashSet<String>,
    inspected_id: Option<&str>,
    dark: bool,
    cx: &mut Context<LauncherApp>,
) -> gpui_kit::AnyElement {
    let theme = cx.theme();
    let is_fav = fav_set.contains(&srv.id);
    let is_watch = watch_set.contains(&srv.id);
    let is_q = aj_ids.contains(&srv.id);
    let is_sel = inspected_id == Some(srv.id.as_str());
    let is_full = srv.online && srv.max_players > 0 && srv.players >= srv.max_players;
    let ratio = if srv.max_players > 0 {
        (srv.players as f32 / srv.max_players as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let pct = (ratio * 100.0).round();

    let dot_c = if !srv.online {
        theme.muted_foreground
    } else if is_full {
        theme.danger
    } else {
        theme.success
    };
    let load_c = if !srv.online {
        theme.muted_foreground
    } else if is_full {
        theme.danger
    } else if ratio >= 0.85 {
        theme.warning
    } else {
        theme.success
    };

    let map_cn = if !srv.map_display_name.is_empty() {
        srv.map_display_name.clone()
    } else if !srv.map.is_empty() {
        srv.map.clone()
    } else {
        "--".to_string()
    };
    let map_raw = if srv.map.is_empty() {
        "--".to_string()
    } else {
        srv.map.clone()
    };
    let ping_txt = if srv.ping > 0 {
        format!("{}ms", srv.ping)
    } else {
        "--".to_string()
    };

    let id_fav = srv.id.clone();
    let id_watch = srv.id.clone();
    let id_inspect = srv.id.clone();
    let id_inspect2 = srv.id.clone();
    let id_del = srv.id.clone();
    let srv_copy = srv.clone();
    let srv_join = srv.clone();
    let srv_aj = srv.clone();

    h_flex()
        .id(("srv_row", idx))
        .w_full()
        .h(px(64.))
        .px_3p5()
        .gap_3()
        .items_center()
        .border_b_1()
        .border_color(theme.border.opacity(0.65))
        .when(is_sel || is_q, |el| el.bg(theme.accent.opacity(0.55)))
        .hover(|s| s.bg(theme.secondary.opacity(0.6)))
        // Col 0: Fav + Watch (comfortable .small() targets!)
        .child(
            h_flex()
                .w(px(64.))
                .flex_shrink_0()
                .items_center()
                .gap_1()
                .child(
                    Button::new(("fav_btn", idx))
                        .ghost()
                        .small()
                        .icon(
                            Icon::new(IconName::Star).text_color(if is_fav {
                                theme.warning
                            } else {
                                theme.muted_foreground
                            }),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.toggle_favorite(&id_fav, cx);
                        })),
                )
                .child(
                    Button::new(("watch_btn", idx))
                        .ghost()
                        .small()
                        .icon(
                            Icon::new(if is_watch {
                                IconName::BellRing
                            } else {
                                IconName::Bell
                            })
                            .text_color(if is_watch {
                                theme.primary
                            } else {
                                theme.muted_foreground
                            }),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.toggle_watch(&id_watch, cx);
                        })),
                ),
        )
        // Col 1: Server Name + Region · IP
        .child(
            v_flex()
                .flex_1()
                .min_w(px(200.))
                .gap_1()
                .overflow_hidden()
                .child(
                    h_flex()
                        .id(("srv_name_click", idx))
                        .items_center()
                        .gap_2()
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.open_inspector(&id_inspect, cx);
                        }))
                        .child(status_dot(dot_c, 8.0))
                        .child(
                            div()
                                .text_size(px(14.5))
                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                .text_color(if is_sel {
                                    theme.primary
                                } else {
                                    theme.foreground
                                })
                                .truncate()
                                .child(srv.display_name.clone()),
                        ),
                )
                .child(
                    div()
                        .id(("srv_addr_click", idx))
                        .pl(px(16.))
                        .text_size(px(12.5))
                        .text_color(theme.muted_foreground)
                        .truncate()
                        .cursor_pointer()
                        .hover(|s| s.text_color(theme.foreground))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.copy_connect_address(&srv_copy, cx);
                        }))
                        .child(format!("{} · {}", srv.region, srv.address)),
                ),
        )
        // Col 2: Map CN + Map ID
        .child(
            v_flex()
                .flex_1()
                .min_w(px(180.))
                .gap_1()
                .overflow_hidden()
                .child(
                    div()
                        .text_size(px(14.5))
                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                        .text_color(theme.foreground)
                        .truncate()
                        .child(map_cn),
                )
                .child(
                    div()
                        .text_size(px(12.5))
                        .font_family(theme.mono_font_family.clone())
                        .text_color(theme.muted_foreground)
                        .truncate()
                        .child(map_raw),
                ),
        )
        // Col 3: Difficulty Pill
        .child(
            h_flex()
                .w(px(84.))
                .flex_shrink_0()
                .items_center()
                .child(difficulty_pill(srv.map_difficulty, dark)),
        )
        // Col 4: Native Smooth GPUI Kit Progress Gauge (6px pill bar + 13px numbers)
        .child(
            v_flex()
                .w(px(142.))
                .flex_shrink_0()
                .gap_1p5()
                .child(
                    h_flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_family(theme.mono_font_family.clone())
                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                .text_color(if is_full {
                                    theme.danger
                                } else {
                                    theme.foreground
                                })
                                .child(format!("{} / {}", srv.players, srv.max_players)),
                        )
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_family(theme.mono_font_family.clone())
                                .text_color(theme.muted_foreground)
                                .child(format!("{:.0}%", pct)),
                        ),
                )
                .child(
                    Progress::new(("srv_load_bar", idx))
                        .value(pct)
                        .color(load_c)
                        .small(),
                ),
        )
        // Col 5: Ping
        .child(
            div()
                .w(px(64.))
                .flex_shrink_0()
                .text_size(px(13.5))
                .font_family(theme.mono_font_family.clone())
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .text_color(ping_color(srv.ping, dark))
                .child(ping_txt),
        )
        // Col 6: Comfortable Medium-sized shadcn Actions
        .child(
            h_flex()
                .w(px(200.))
                .flex_shrink_0()
                .items_center()
                .gap_2()
                .child(if is_full {
                    Button::new(("join_btn", idx))
                        .outline()
                        .icon(IconName::Play)
                        .label("加入")
                        .disabled(!srv.online)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.join_server(&srv_join, cx);
                        }))
                } else {
                    Button::new(("join_btn", idx))
                        .primary()
                        .icon(IconName::Play)
                        .label("加入")
                        .disabled(!srv.online)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.join_server(&srv_join, cx);
                        }))
                })
                .child(if is_q {
                    Button::new(("aj_btn", idx))
                        .danger()
                        .icon(IconName::Zap)
                        .label("挤服中")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.start_or_toggle_auto_join(&srv_aj, None, cx);
                        }))
                } else {
                    Button::new(("aj_btn", idx))
                        .outline()
                        .icon(IconName::Zap)
                        .label("挤服")
                        .disabled(!srv.online)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.start_or_toggle_auto_join(&srv_aj, None, cx);
                        }))
                })
                .child(
                    Button::new(("info_btn", idx))
                        .ghost()
                        .icon(IconName::Info)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.open_inspector(&id_inspect2, cx);
                        })),
                )
                .when(srv.is_custom, |el| {
                    el.child(
                        Button::new(("del_btn", idx))
                            .ghost()
                            .small()
                            .icon(IconName::X)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.delete_custom_server(&id_del, cx);
                            })),
                    )
                }),
        )
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn render_card_buckets(
    app: &LauncherApp,
    buckets: Vec<ServerGroupBucket>,
    fav_set: &HashSet<String>,
    watch_set: &HashSet<String>,
    aj_ids: &HashSet<String>,
    inspected_id: Option<&str>,
    dark: bool,
    cx: &mut Context<LauncherApp>,
) -> impl IntoElement {
    let mut group_els = Vec::with_capacity(buckets.len());
    for (bi, bucket) in buckets.into_iter().enumerate() {
        let collapsed = app.servers_view_state.collapsed_groups.contains(&bucket.name);
        let b_name = bucket.name.clone();
        let hdr = render_group_header(bi, &bucket, collapsed, b_name, cx);
        let mut section = v_flex().gap_2p5().child(hdr);
        if !collapsed {
            let mut cards = Vec::with_capacity(bucket.servers.len());
            for (ri, srv) in bucket.servers.into_iter().enumerate() {
                cards.push(render_server_card(
                    bi * 1000 + ri,
                    srv,
                    fav_set,
                    watch_set,
                    aj_ids,
                    inspected_id,
                    dark,
                    cx,
                ));
            }
            section = section.child(h_flex().flex_wrap().gap_3p5().children(cards));
        }
        group_els.push(section);
    }

    v_flex()
        .id("srv_cards_scroll")
        .flex_1()
        .min_h_0()
        .overflow_y_scrollbar()
        .gap_4()
        .children(group_els)
}

#[allow(clippy::too_many_arguments)]
fn render_server_card(
    idx: usize,
    srv: ServerItem,
    fav_set: &HashSet<String>,
    watch_set: &HashSet<String>,
    aj_ids: &HashSet<String>,
    inspected_id: Option<&str>,
    dark: bool,
    cx: &mut Context<LauncherApp>,
) -> gpui_kit::AnyElement {
    let theme = cx.theme();
    let is_fav = fav_set.contains(&srv.id);
    let is_watch = watch_set.contains(&srv.id);
    let is_q = aj_ids.contains(&srv.id);
    let is_sel = inspected_id == Some(srv.id.as_str());
    let is_full = srv.online && srv.max_players > 0 && srv.players >= srv.max_players;
    let ratio = if srv.max_players > 0 {
        (srv.players as f32 / srv.max_players as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let pct = (ratio * 100.0).round();
    let diff_vis = difficulty_visual(srv.map_difficulty, dark);
    let load_c = if !srv.online {
        theme.muted_foreground
    } else if is_full {
        theme.danger
    } else if ratio >= 0.85 {
        theme.warning
    } else {
        theme.success
    };
    let dot_c = if !srv.online {
        theme.muted_foreground
    } else if is_full {
        theme.danger
    } else {
        theme.success
    };

    let id_fav = srv.id.clone();
    let id_watch = srv.id.clone();
    let id_inspect = srv.id.clone();
    let id_inspect2 = srv.id.clone();
    let srv_copy = srv.clone();
    let srv_join = srv.clone();
    let srv_aj = srv.clone();

    let map_cn = if !srv.map_display_name.is_empty() {
        srv.map_display_name.clone()
    } else if !srv.map.is_empty() {
        srv.map.clone()
    } else {
        "未知地图".to_string()
    };

    v_flex()
        .id(("srv_card", idx))
        .w(px(356.))
        .rounded_xl()
        .bg(theme.secondary.opacity(0.45))
        .border_1()
        .border_color(if is_sel || is_q {
            theme.primary
        } else {
            theme.border
        })
        .p_4()
        .gap_3()
        .child(
            h_flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    h_flex()
                        .id(("card_name", idx))
                        .items_center()
                        .gap_2()
                        .min_w_0()
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.open_inspector(&id_inspect, cx);
                        }))
                        .child(status_dot(dot_c, 8.0))
                        .child(
                            div()
                                .text_size(px(14.5))
                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                .text_color(theme.foreground)
                                .truncate()
                                .child(srv.display_name.clone()),
                        ),
                )
                .child(
                    h_flex()
                        .items_center()
                        .gap_1()
                        .flex_shrink_0()
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_family(theme.mono_font_family.clone())
                                .font_weight(gpui_kit::FontWeight::MEDIUM)
                                .text_color(ping_color(srv.ping, dark))
                                .child(if srv.ping > 0 {
                                    format!("{}ms", srv.ping)
                                } else {
                                    "--".to_string()
                                }),
                        )
                        .child(
                            Button::new(("cfav", idx))
                                .ghost()
                                .small()
                                .icon(Icon::new(IconName::Star).text_color(if is_fav {
                                    theme.warning
                                } else {
                                    theme.muted_foreground
                                }))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.toggle_favorite(&id_fav, cx);
                                })),
                        )
                        .child(
                            Button::new(("cwatch", idx))
                                .ghost()
                                .small()
                                .icon(Icon::new(IconName::Bell).text_color(if is_watch {
                                    theme.primary
                                } else {
                                    theme.muted_foreground
                                }))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.toggle_watch(&id_watch, cx);
                                })),
                        ),
                ),
        )
        .child(
            div()
                .id(("caddr", idx))
                .text_size(px(12.5))
                .text_color(theme.muted_foreground)
                .cursor_pointer()
                .hover(|s| s.text_color(theme.foreground))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.copy_connect_address(&srv_copy, cx);
                }))
                .child(format!("{} · {}", srv.region, srv.address)),
        )
        .child(
            h_flex()
                .items_center()
                .justify_between()
                .gap_2()
                .rounded_lg()
                .bg(theme.background)
                .border_1()
                .border_color(theme.border)
                .border_l(px(3.))
                .border_color(diff_vis.dot)
                .px_3()
                .py_2p5()
                .child(
                    v_flex()
                        .min_w_0()
                        .gap_1()
                        .child(
                            div()
                                .text_size(px(14.))
                                .font_weight(gpui_kit::FontWeight::MEDIUM)
                                .text_color(theme.foreground)
                                .truncate()
                                .child(map_cn),
                        )
                        .child(
                            div()
                                .text_size(px(12.5))
                                .font_family(theme.mono_font_family.clone())
                                .text_color(theme.muted_foreground)
                                .truncate()
                                .child(if srv.map.is_empty() {
                                    "--".to_string()
                                } else {
                                    srv.map.clone()
                                }),
                        ),
                )
                .child(difficulty_pill(srv.map_difficulty, dark)),
        )
        .child(
            v_flex()
                .gap_1p5()
                .child(
                    h_flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(12.5))
                                .text_color(theme.muted_foreground)
                                .child("在线人数"),
                        )
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_family(theme.mono_font_family.clone())
                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                .text_color(if is_full {
                                    theme.danger
                                } else {
                                    theme.foreground
                                })
                                .child(format!("{} / {}", srv.players, srv.max_players)),
                        ),
                )
                .child(
                    Progress::new(("card_prog", idx))
                        .value(pct)
                        .color(load_c)
                        .small(),
                ),
        )
        .child(
            h_flex()
                .items_center()
                .gap_2()
                .child(
                    div().flex_1().child(
                        Button::new(("cjoin", idx))
                            .primary()
                            .w_full()
                            .icon(IconName::Play)
                            .label("加入")
                            .disabled(!srv.online)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.join_server(&srv_join, cx);
                            })),
                    ),
                )
                .child(if is_q {
                    Button::new(("caj", idx))
                        .danger()
                        .icon(IconName::Zap)
                        .label("挤服中")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.start_or_toggle_auto_join(&srv_aj, None, cx);
                        }))
                } else {
                    Button::new(("caj", idx))
                        .outline()
                        .icon(IconName::Zap)
                        .label("挤服")
                        .disabled(!srv.online)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.start_or_toggle_auto_join(&srv_aj, None, cx);
                        }))
                })
                .child(
                    Button::new(("cinfo", idx))
                        .ghost()
                        .icon(IconName::Info)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.open_inspector(&id_inspect2, cx);
                        })),
                ),
        )
        .into_any_element()
}

fn render_group_header(
    idx: usize,
    bucket: &ServerGroupBucket,
    collapsed: bool,
    group_name: String,
    cx: &mut Context<LauncherApp>,
) -> impl IntoElement {
    let theme = cx.theme();
    h_flex()
        .id(("grp_hdr", idx))
        .items_center()
        .gap_2()
        .py_1()
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| {
            if this.servers_view_state.collapsed_groups.contains(&group_name) {
                this.servers_view_state.collapsed_groups.remove(&group_name);
            } else {
                this.servers_view_state
                    .collapsed_groups
                    .insert(group_name.clone());
            }
            cx.notify();
        }))
        .child(
            Icon::new(if collapsed {
                IconName::ChevronRight
            } else {
                IconName::ChevronDown
            })
            .small()
            .text_color(theme.muted_foreground),
        )
        .child(
            div()
                .text_base()
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .text_color(theme.foreground)
                .child(bucket.name.clone()),
        )
        .child(
            div()
                .px_2p5()
                .py(px(2.))
                .rounded_full()
                .bg(theme.secondary)
                .text_size(px(12.5))
                .text_color(theme.muted_foreground)
                .child(format!(
                    "{}/{} 服 · {}/{} 人",
                    bucket.online_count,
                    bucket.servers.len(),
                    bucket.total_players,
                    bucket.total_capacity
                )),
        )
}
