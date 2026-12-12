use crate::app::UserEvent;
use crate::error::AppError;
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
    let mut builder = WebViewBuilder::new_with_web_context(&mut ctx)
        .with_url(START_URL)
        .with_autoplay(true)
        .with_devtools(true);

    // 调试构建时开远程调试端口，便于用 CDP 检查 DOM
    if cfg!(debug_assertions) {
        builder = builder.with_initialization_script(
            "window.addEventListener('load', () => { console.log('[amrs] loaded: ' + document.title); });",
        );
    }

    builder.build(window).map_err(AppError::WebView)
}