use crate::app::UserEvent;
use crate::error::AppError;
use crate::inject;
use std::path::Path;
use tao::{event_loop::EventLoopProxy, window::Window};
use wry::{PageLoadEvent, WebContext, WebView, WebViewBuilder};

pub const START_URL: &str = "https://music.apple.com/cn";

/// 允许在应用内导航的域名（精确匹配 host，不是前缀匹配）。
///
/// 曾经用 `url.starts_with("https://music.apple.com")`，但
/// `https://music.apple.com.evil.com/` 也能通过 —— 攻击者可以拿到
/// `window.ipc` 后关掉应用。必须比较解析后的 host。
const ALLOWED_HOSTS: &[&str] = &[
    "music.apple.com",
    "idmsa.apple.com",
    "authorize.music.apple.com",
    "account.apple.com",
    "appleid.apple.com",
];

/// 判断一个 URL 是否允许在应用内导航。
pub fn is_allowed_url(url: &str) -> bool {
    if url == "about:blank" || url.starts_with("about:") {
        return true;
    }
    match url::Url::parse(url) {
        Ok(u) => match (u.scheme(), u.host_str()) {
            ("https", Some(h)) => ALLOWED_HOSTS.contains(&h),
            _ => false,
        },
        Err(_) => false,
    }
}

/// 判断 IPC 消息来源是否可信。
///
/// wry 在 Windows 上把脚本注入所有 subframe（含第三方 iframe），
/// 所以必须校验 `req.uri()` 的 host 属于 Apple 主域。
pub fn is_trusted_ipc_origin(uri: &str) -> bool {
    if uri.is_empty() {
        // 部分 WebView2 版本在 about:blank 上不给 uri，放行（此时页面还没加载任何外部内容）
        return true;
    }
    is_allowed_url(uri)
}

/// 读取启动 URL。release 版忽略环境变量覆盖，避免调试开关泄漏到交付版本。
pub fn start_url() -> String {
    if cfg!(debug_assertions) {
        if let Ok(v) = std::env::var("AMRS_START_URL") {
            if !v.trim().is_empty() {
                return v;
            }
        }
    }
    START_URL.to_string()
}

/// 把字符串转义成可安全嵌入单引号 JS 字面量的形式。
/// 反斜杠必须最先替换。U+2028/U+2029 在 JS 里是行终止符，也要转义。
pub fn escape_js_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\'' => out.push_str("\\'"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            _ => out.push(c),
        }
    }
    out
}

/// 在页面底部弹一条提示。供 main.rs 在需要告知用户时调用。
pub fn show_toast(webview: &WebView, msg: &str) {
    let script = format!(
        "window.__shell_toast && window.__shell_toast('{}');",
        escape_js_string(msg)
    );
    let _ = webview.evaluate_script(&script);
}

/// 生成调用页面钩子的 JS。抽成纯函数便于测试。
pub fn maximized_state_script(is_max: bool) -> String {
    format!("window.__shell_set_maximized && window.__shell_set_maximized({is_max});")
}

/// 通知页面切换最大化图标（□ ↔ ❐）。
pub fn set_maximized_state(webview: &WebView, is_max: bool) {
    let _ = webview.evaluate_script(&maximized_state_script(is_max));
}

/// 主动注入自有 UI（标题栏、按钮、toast 容器）。
pub fn inject_ui(webview: &WebView) {
    let _ = webview.evaluate_script(&inject::initialization_script());
}

pub fn create(
    window: &Window,
    data_dir: &Path,
    proxy: EventLoopProxy<UserEvent>,
) -> Result<WebView, AppError> {
    let mut ctx = WebContext::new(Some(data_dir.to_path_buf()));
    // 页面加载完成时通过事件循环回到主线程注入（WebView 不是 Send，不能跨线程）
    let proxy_for_inject = proxy.clone();

    let builder = WebViewBuilder::new_with_web_context(&mut ctx)
        .with_autoplay(true)
        .with_devtools(cfg!(debug_assertions))
        // 初始化脚本：现在脚本内部等 DOMContentLoaded，不会再因 documentElement 为 null 失败
        .with_initialization_script(inject::initialization_script())
        // 每次导航加载完成都重新注入一次，覆盖登录跳转、Apple 改版跳转等整页导航。
        // 脚本本身幂等，重复注入无副作用。
        .with_on_page_load_handler(move |event, _url| {
            if matches!(event, PageLoadEvent::Finished) {
                let _ = proxy_for_inject.send_event(crate::app::UserEvent::Inject);
            }
        })
        .with_navigation_handler(move |url| {
            let allowed = is_allowed_url(&url);
            if !allowed {
                // 外部链接直接拦截，不打开系统浏览器。
                // release 版无控制台，用户点外链不会有任何反应 —— 记为已知限制。
                eprintln!("[amrs] 拦截外部导航: {url}");
            }
            allowed
        })
        .with_ipc_handler(move |req| {
            // 校验来源：只接受 Apple 主域发来的消息
            if !is_trusted_ipc_origin(&req.uri().to_string()) {
                return;
            }
            let mapped = match crate::ipc::parse(req.body()) {
                crate::ipc::IpcCommand::Close => Some(crate::app::WindowCmd::Close),
                crate::ipc::IpcCommand::Minimize => Some(crate::app::WindowCmd::Minimize),
                crate::ipc::IpcCommand::Maximize => Some(crate::app::WindowCmd::ToggleMaximize),
                crate::ipc::IpcCommand::Drag => Some(crate::app::WindowCmd::Drag),
                crate::ipc::IpcCommand::Unknown => None,
            };
            if let Some(c) = mapped {
                let _ = proxy.send_event(crate::app::UserEvent::Window(c));
            }
        })
        .with_url(start_url());

    builder.build(window).map_err(AppError::WebView)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maximized_state_script_calls_hook() {
        let js = maximized_state_script(true);
        assert!(js.contains("__shell_set_maximized"), "必须调用页面里的钩子");
        assert!(js.contains("true"), "true 时必须传 true");
    }

    #[test]
    fn restored_state_script_passes_false() {
        let js = maximized_state_script(false);
        assert!(js.contains("false"), "false 时必须传 false");
    }

    #[test]
    fn escapes_single_quote() {
        assert_eq!(escape_js_string("it's"), "it\\'s");
    }

    #[test]
    fn escapes_backslash() {
        assert_eq!(escape_js_string("a\\b"), "a\\\\b");
    }

    #[test]
    fn escapes_newline() {
        assert_eq!(escape_js_string("a\nb"), "a\\nb");
    }

    #[test]
    fn plain_text_unchanged() {
        assert_eq!(escape_js_string("hello"), "hello");
    }

    #[test]
    fn escapes_line_separators() {
        assert_eq!(escape_js_string("a\u{2028}b"), "a\\u2028b");
    }

    #[test]
    fn allowed_apple_hosts() {
        assert!(is_allowed_url("https://music.apple.com/cn"));
        assert!(is_allowed_url("https://idmsa.apple.com/x"));
        assert!(is_allowed_url("https://appleid.apple.com/auth"));
    }

    /// 回归：前缀匹配会被 `music.apple.com.evil.com` 绕过。
    #[test]
    fn rejects_lookalike_hosts() {
        assert!(!is_allowed_url("https://music.apple.com.evil.com/"));
        assert!(!is_allowed_url("https://evil.com/music.apple.com"));
        assert!(!is_allowed_url("https://music.apple.com.attacker.tld/x"));
        assert!(!is_allowed_url("https://appleid.apple.com.attacker.tld/"));
    }

    #[test]
    fn rejects_non_https() {
        assert!(!is_allowed_url("http://music.apple.com/cn"));
        assert!(!is_allowed_url("file:///etc/passwd"));
        assert!(!is_allowed_url("javascript:alert(1)"));
    }

    #[test]
    fn allows_about_blank() {
        assert!(is_allowed_url("about:blank"));
    }

    #[test]
    fn rejects_untrusted_ipc_origin() {
        assert!(!is_trusted_ipc_origin("https://evil.com/"));
        assert!(!is_trusted_ipc_origin("https://music.apple.com.evil.com/"));
        assert!(is_trusted_ipc_origin("https://music.apple.com/cn"));
    }
}
