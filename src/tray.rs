use crate::app::{TrayCmd, UserEvent};
use crate::error::AppError;
use tao::event_loop::EventLoopProxy;
use tray_icon::{
    menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem},
    MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
};

pub struct Tray {
    /// 持有 TrayIcon 保证它不被 drop——drop 掉图标就消失了。
    #[allow(dead_code)]
    pub icon: TrayIcon,
}

/// 托盘图标与任务栏、exe 用同一份红底 Apple Music 图标。
/// 用原始 RGBA 而不是 PNG：Windows 上 tray-icon 的 from_path 只认 .ico/.bmp，
/// from_rgba 才是跨平台可靠路径。
/// 数据由 `scripts/build-icon.cjs` 生成。
const TRAY_ICON_RGBA: &[u8] = include_bytes!("../assets/app-32.rgba");
const TRAY_ICON_SIZE: u32 = 32;

pub fn create(proxy: EventLoopProxy<UserEvent>) -> Result<Tray, AppError> {
    let show = MenuItem::new("显示窗口", true, None);
    let hide = MenuItem::new("隐藏到托盘", true, None);
    let reload = MenuItem::new("刷新页面", true, None);
    let quit = MenuItem::new("退出", true, None);

    let show_id = show.id().clone();
    let hide_id = hide.id().clone();
    let reload_id = reload.id().clone();
    let quit_id = quit.id().clone();

    // 分隔线把「窗口操作」和「页面操作」分开
    let menu = Menu::new();
    menu.append(&show)
        .map_err(|e| AppError::Tray(e.to_string()))?;
    menu.append(&hide)
        .map_err(|e| AppError::Tray(e.to_string()))?;
    menu.append(&PredefinedMenuItem::separator())
        .map_err(|e| AppError::Tray(e.to_string()))?;
    menu.append(&reload)
        .map_err(|e| AppError::Tray(e.to_string()))?;
    menu.append(&quit)
        .map_err(|e| AppError::Tray(e.to_string()))?;

    let mut builder = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("Apple Music")
        .with_menu_on_left_click(false);

    match load_icon() {
        Ok(icon) => builder = builder.with_icon(icon),
        Err(e) => eprintln!("[amrs-tray] 图标加载失败: {e}"),
    }

    let icon = builder.build().map_err(|e| AppError::Tray(e.to_string()))?;

    // 菜单项点击
    let proxy_menu = proxy.clone();
    MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |event: MenuEvent| {
        let cmd = if event.id == show_id {
            TrayCmd::Show
        } else if event.id == hide_id {
            TrayCmd::Hide
        } else if event.id == reload_id {
            TrayCmd::Reload
        } else if event.id == quit_id {
            TrayCmd::Quit
        } else {
            return;
        };
        let _ = proxy_menu.send_event(UserEvent::Tray(cmd));
    })));

    // 左键单击托盘图标 = 切换显示/隐藏。
    // 这是「缩到托盘」播放器的核心交互，缺了它用户只能右键→菜单→显示。
    TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
        if let TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } = event
        {
            let _ = proxy.send_event(UserEvent::Tray(TrayCmd::Toggle));
        }
    }));

    Ok(Tray { icon })
}

fn load_icon() -> Result<tray_icon::Icon, String> {
    tray_icon::Icon::from_rgba(TRAY_ICON_RGBA.to_vec(), TRAY_ICON_SIZE, TRAY_ICON_SIZE)
        .map_err(|e| e.to_string())
}
