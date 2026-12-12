use crate::app::UserEvent;
use crate::error::AppError;
use crate::inject;
use std::path::Path;
use tao::{event_loop::EventLoopProxy, window::Window};
use wry::{WebContext, WebView, WebViewBuilder};

pub const START_URL: &str = "https://music.apple.com/cn";

pub fn create(
    window: &Window,
    data_dir: &Path,
    _proxy: EventLoopProxy<UserEvent>,
) -> Result<WebView, AppError> {
    let mut ctx = WebContext::new(Some(data_dir.to_path_buf()));

    // 关键：build 时**不**传 with_url。
    // wry 内部顺序是「异步注册初始化脚本 → 立即 Navigate」，
    // 异步注册可能晚于首次文档创建，导致脚本永远不执行。
    // 先 build（不带 URL），等脚本注册完成后再手动 load_url。
    let builder = WebViewBuilder::new_with_web_context(&mut ctx)
        .with_autoplay(true)
        .with_devtools(cfg!(debug_assertions))
        .with_initialization_script(&inject::initialization_script());

    let webview = builder.build(window).map_err(AppError::WebView)?;

    // 给 AddScriptToExecuteOnDocumentCreated 的异步注册留出时间
    std::thread::sleep(std::time::Duration::from_millis(300));

    webview.load_url(START_URL).map_err(AppError::WebView)?;

    Ok(webview)
}