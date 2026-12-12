use crate::app::UserEvent;
use crate::error::AppError;
use crate::inject;
use crate::ipc;
use std::path::Path;
use tao::{event_loop::EventLoopProxy, window::Window};
use wry::{WebContext, WebView, WebViewBuilder};

pub const START_URL: &str = "https://music.apple.com/cn";

pub fn create(
    window: &Window,
    data_dir: &Path,
    proxy: EventLoopProxy<UserEvent>,
) -> Result<WebView, AppError> {
    let mut ctx = WebContext::new(Some(data_dir.to_path_buf()));

    let builder = WebViewBuilder::new_with_web_context(&mut ctx)
        .with_autoplay(true)
        .with_devtools(cfg!(debug_assertions))
        .with_ipc_handler(move |req| {
            let mapped = match ipc::parse(req.body()) {
                ipc::IpcCommand::Close => Some(crate::app::WindowCmd::Close),
                ipc::IpcCommand::Minimize => Some(crate::app::WindowCmd::Minimize),
                ipc::IpcCommand::Maximize => Some(crate::app::WindowCmd::ToggleMaximize),
                ipc::IpcCommand::Drag => Some(crate::app::WindowCmd::Drag),
                ipc::IpcCommand::Unknown => None,
            };
            if let Some(c) = mapped {
                let _ = proxy.send_event(UserEvent::Window(c));
            }
        });

    let webview = builder.build(window).map_err(AppError::WebView)?;
    webview.load_url(START_URL).map_err(AppError::WebView)?;

    Ok(webview)
}

/// 页面加载完成后调用，注入自有 UI。
/// 由 main.rs 的事件循环在合适时机调用（见 ledger Ruling 12）。
/// 调试用：读取 Apple Music 的播放状态。
pub fn probe_playback(webview: &WebView) {
    let probe = r#"(function(){
      try {
        var ms = navigator.mediaSession;
        var state = ms ? (ms.playbackState || 'none') : 'no-mediasession';
        var audioCount = document.querySelectorAll('audio,video').length;
        return JSON.stringify({ mediaSession: state, mediaElements: audioCount, visibility: document.visibilityState });
      } catch(e) { return JSON.stringify({ error: String(e) }); }
    })()"#;
    let _ = webview.evaluate_script_with_callback(probe, |r| {
        eprintln!("[amrs-play] {r}");
    });
}

pub fn inject_ui(webview: &WebView) {
    let _ = webview.evaluate_script(&inject::initialization_script());
}

/// 调试用：读取注入元素的真实计算样式。
pub fn probe_styles(webview: &WebView) {
    let probe = r#"(function(){
      var d = document.getElementById('__shell_drag_region');
      var c = document.getElementById('__shell_controls');
      return JSON.stringify({
        dragExists: !!d,
        dragAppRegion: d ? getComputedStyle(d).getPropertyValue('app-region') : 'NA',
        dragWebkitAppRegion: d ? getComputedStyle(d).getPropertyValue('-webkit-app-region') : 'NA',
        dragHeight: d ? getComputedStyle(d).height : 'NA',
        dragPointerEvents: d ? getComputedStyle(d).pointerEvents : 'NA',
        dragZIndex: d ? getComputedStyle(d).zIndex : 'NA',
        ctrlExists: !!c,
        htmlPaddingTop: getComputedStyle(document.documentElement).paddingTop
      });
    })()"#;
    let _ = webview.evaluate_script_with_callback(probe, |r| {
        eprintln!("[amrs-style] {r}");
    });
}