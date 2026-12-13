#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod error;
mod inject;
mod ipc;
mod paths;
mod tray;
mod webview;
mod window;

use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};

/// 单实例锁。用命名互斥体而不是文件锁：互斥体随进程结束自动释放，不会留残留。
///
/// 注意区分两种失败：
/// - `Ok(Some(h))` 拿到了锁，正常启动
/// - `Ok(None)` 已有实例在跑
/// - `Err(_)` 创建失败（权限等），必须报错而不是假装「已在运行」
#[cfg(windows)]
fn acquire_single_instance() -> Result<Option<isize>, error::AppError> {
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows_sys::Win32::System::Threading::CreateMutexW;

    // Local\ 而非 Global\：Global 命名空间需要 SeCreateGlobalPrivilege，
    // 普通用户创建会失败。本场景只需同会话内互斥。
    let name: Vec<u16> = "Local\\apple-music-rs-single-instance\0"
        .encode_utf16()
        .collect();
    let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
    if handle.is_null() {
        let code = unsafe { GetLastError() };
        return Err(error::AppError::SingleInstanceCreate(format!(
            "CreateMutexW 失败，错误码 {code}"
        )));
    }
    let err = unsafe { GetLastError() };
    if err == ERROR_ALREADY_EXISTS {
        Ok(None)
    } else {
        Ok(Some(handle as isize))
    }
}

#[cfg(not(windows))]
fn acquire_single_instance() -> Result<Option<isize>, error::AppError> {
    Ok(Some(0))
}

fn main() {
    if let Err(e) = real_main() {
        error::show_error_dialog(&e.to_string());
        std::process::exit(1);
    }
}

fn real_main() -> Result<(), error::AppError> {
    let _lock = match acquire_single_instance()? {
        Some(h) => h,
        None => {
            // 已有实例：静默退出（不做窗口激活，见 README 已知限制）
            return Ok(());
        }
    };

    // WebView2 运行时检查：缺失时给出可读提示，而不是裸 HRESULT
    if error::webview2_runtime_version().is_none() {
        return Err(error::AppError::WebView2RuntimeMissing);
    }

    let data = paths::ensure_data_dir_writable()?;

    let mut builder = EventLoopBuilder::<app::UserEvent>::with_user_event();
    let event_loop = builder.build();
    let proxy = event_loop.create_proxy();
    let window = window::create(&event_loop)?;
    window::install_resize_hittest(&window);

    // 任务栏用 ICON_BIG，with_window_icon 只设了 ICON_SMALL，必须补这一刀。
    #[cfg(windows)]
    {
        use tao::platform::windows::WindowExtWindows;
        window.set_taskbar_icon(Some(window::app_icon()?));
    }

    // 托盘必须在事件循环线程创建，且活到进程结束
    let _tray = tray::create(proxy.clone())?;
    let webview = webview::create(&window, &data, proxy)?;
    let mut inject_warned = false;

    // 调试构建提示当前 WebView2 版本，便于排查 DRM 问题
    if cfg!(debug_assertions) {
        if let Some(v) = error::webview2_runtime_version() {
            eprintln!("[amrs] WebView2 运行时 {v}");
        }
    }

    // 注入完全由 on_page_load_handler 驱动，不再需要定时器轮询。
    // 事件循环保持 Wait（空闲时不唤醒，CPU 才能真正休息）。
    let mut last_maximized = window.is_maximized();
    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                // 关窗口缩到托盘，歌继续放（目标 3）
                app::hide(&window);
            }
            Event::WindowEvent {
                event: WindowEvent::Resized(_),
                ..
            } => {
                // 双击标题栏、Win+↑、拖到屏幕顶边都可能改变最大化状态，
                // 这些路径不经过 ToggleMaximize，必须单独同步。
                let now = window.is_maximized();
                if now != last_maximized {
                    last_maximized = now;
                    webview::set_maximized_state(&webview, now);
                }
            }
            Event::UserEvent(app::UserEvent::Tray(cmd)) => match cmd {
                app::TrayCmd::Show => app::show(&window),
                app::TrayCmd::Hide => app::hide(&window),
                app::TrayCmd::Toggle => {
                    if window.is_visible() {
                        app::hide(&window);
                    } else {
                        app::show(&window);
                    }
                }
                app::TrayCmd::Reload => {
                    let _ = webview.reload();
                }
                app::TrayCmd::Quit => *control_flow = ControlFlow::Exit,
            },
            Event::UserEvent(app::UserEvent::Inject) => {
                webview::inject_ui(&webview);
                // 首次注入后检查 WebView2 版本是否过旧（Widevine 需要 123+）
                if !inject_warned {
                    inject_warned = true;
                    if cfg!(debug_assertions) {
                        // 注入脚本等 DOMContentLoaded 才 mount，所以探针要延迟读。
                        // 用 setTimeout 写结果到 window.__probeResult，2 秒后再读。
                        let _ = webview.evaluate_script(
                            "setTimeout(function(){var h=document.documentElement,b=document.body;var bar=document.getElementById('__shell_titlebar');var btns=document.querySelectorAll('#__shell_controls button');var mx=document.querySelector('.__shell-max');var ctl=document.getElementById('__shell_controls');window.__probeResult=JSON.stringify({scrollH:h.scrollHeight,clientH:h.clientHeight,pad:getComputedStyle(b).paddingTop,barH:bar?Math.round(bar.getBoundingClientRect().height):0,btnCount:btns.length,btnW:btns[0]?Math.round(btns[0].getBoundingClientRect().width):0,btnH:btns[0]?Math.round(btns[0].getBoundingClientRect().height):0,controlsRight:ctl?Math.round(innerWidth-ctl.getBoundingClientRect().right):-1,maxLabel:mx?mx.getAttribute('aria-label'):'',hasHook:typeof window.__shell_set_maximized});},1200);",
                        );
                        std::thread::sleep(std::time::Duration::from_millis(2000));
                        let _ = webview.evaluate_script_with_callback(
                            "window.__probeResult || 'none'",
                            |r| eprintln!("[amrs-dom] {r}"),
                        );
                    }
                    if let Some(v) = error::webview2_runtime_version() {
                        if let Some(major) = v.split('.').next().and_then(|s| s.parse::<u32>().ok()) {
                            if major < 123 {
                                webview::show_toast(
                                    &webview,
                                    &format!("WebView2 版本 {v} 过旧，播放可能失败。请更新 WebView2 运行时。"),
                                );
                            }
                        }
                    }
                }
            }
            Event::UserEvent(app::UserEvent::Window(cmd)) => match cmd {
                // 红点与标题栏关闭按钮语义一致：缩到托盘，不退出进程
                app::WindowCmd::Close => app::hide(&window),
                app::WindowCmd::Minimize => window.set_minimized(true),
                app::WindowCmd::ToggleMaximize => {
                    let now_max = !window.is_maximized();
                    window.set_maximized(now_max);
                    last_maximized = now_max;
                    webview::set_maximized_state(&webview, now_max);
                }
                app::WindowCmd::Drag => {
                    let _ = window.drag_window();
                }
            },
            _ => {}
        }
        // webview 被闭包捕获（Inject 分支使用），防止主进程退出后 WebView2 变孤儿进程
    });
}