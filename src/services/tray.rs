use std::sync::mpsc::Sender;
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    ShowWindow,
    StopAutoJoin,
    Quit,
}

pub struct SystemTray {
    _tray: TrayIcon,
    show_id: MenuId,
    stop_id: MenuId,
    quit_id: MenuId,
}

impl SystemTray {
    pub fn create(ico_bytes: &[u8]) -> Option<Self> {
        let icon = decode_tray_icon(ico_bytes)?;
        let menu = Menu::new();
        let show_item = MenuItem::new("显示主界面", true, None);
        let stop_item = MenuItem::new("停止自动挤服", true, None);
        let quit_item = MenuItem::new("退出 99x launcher", true, None);

        let show_id = show_item.id().clone();
        let stop_id = stop_item.id().clone();
        let quit_id = quit_item.id().clone();

        let _ = menu.append(&show_item);
        let _ = menu.append(&stop_item);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&quit_item);

        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("99x launcher · CS2 社区服登录器")
            .with_icon(icon)
            .build()
            .ok()?;

        Some(Self {
            _tray: tray,
            show_id,
            stop_id,
            quit_id,
        })
    }

    pub fn poll_actions(&self, tx: &Sender<TrayAction>) {
        while let Ok(ev) = MenuEvent::receiver().try_recv() {
            if ev.id == self.show_id {
                let _ = tx.send(TrayAction::ShowWindow);
            } else if ev.id == self.stop_id {
                let _ = tx.send(TrayAction::StopAutoJoin);
            } else if ev.id == self.quit_id {
                let _ = tx.send(TrayAction::Quit);
            }
        }
        while let Ok(ev) = TrayIconEvent::receiver().try_recv() {
            match ev {
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
                | TrayIconEvent::DoubleClick {
                    button: MouseButton::Left,
                    ..
                } => {
                    let _ = tx.send(TrayAction::ShowWindow);
                }
                _ => {}
            }
        }
    }
}

fn decode_tray_icon(ico_bytes: &[u8]) -> Option<Icon> {
    let img = image::load_from_memory(ico_bytes).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    Icon::from_rgba(img.into_raw(), w, h).ok()
}
