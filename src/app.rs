#[derive(Debug, Clone, Copy)]
pub enum WindowCmd {
    Close,
    Minimize,
    ToggleMaximize,
    Drag,
}

#[derive(Debug, Clone, Copy)]
pub enum TrayCmd {
    Show,
    Hide,
    /// 左键点托盘：在显示与隐藏之间切换
    Toggle,
    /// 重新加载页面（登录态错乱、页面卡死时用）
    Reload,
    Quit,
}

#[derive(Debug)]
pub enum UserEvent {
    Window(WindowCmd),
    Tray(TrayCmd),
    /// 页面加载完成，请求注入自有 UI
    Inject,
}
#[cfg(windows)]
use tao::platform::windows::WindowExtWindows;

/// 隐藏方式。
///
/// - `Invisible`：`set_visible(false)`。Electron 下不停音频，但 WebView2 可能被 Chromium
///   强节流导致 play() 不 resolve（见设计文档「托盘隐藏的播放风险」）。
/// - `Offscreen`：保持 visible 但移到屏幕外，绕过节流。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum HideMode {
    Invisible,
    Offscreen,
}

/// 实测后选定。默认先用 Invisible，若停播改为 Offscreen（Q38）。
pub const HIDE_MODE: HideMode = HideMode::Invisible;

const OFFSCREEN_POS: (i32, i32) = (-32000, -32000);

pub fn hide(window: &tao::window::Window) {
    match HIDE_MODE {
        HideMode::Invisible => window.set_visible(false),
        HideMode::Offscreen => {
            let _ = window.set_skip_taskbar(true);
            window.set_outer_position(tao::dpi::PhysicalPosition::new(
                OFFSCREEN_POS.0,
                OFFSCREEN_POS.1,
            ));
        }
    }
}

pub fn show(window: &tao::window::Window) {
    // 先取消最小化，否则 set_visible(true) 只是把最小化窗口显示出来
    window.set_minimized(false);
    match HIDE_MODE {
        HideMode::Invisible => window.set_visible(true),
        HideMode::Offscreen => {
            let _ = window.set_skip_taskbar(false);
            window.set_outer_position(tao::dpi::PhysicalPosition::new(100, 100));
        }
    }
    window.set_focus();
}
