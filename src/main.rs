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
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::System::Threading::CreateMutexW;

    // Local\ 而非 Global\：Global 命名空间需要 SeCreateGlobalPrivilege，
    // 普通用户创建会失败。本场景只需同会话内互斥。
    let name: Vec<u16> = "Local\\apple-music-rs-single-instance\0"
        .encode_utf16()
        .collect();

    // 时序约束（实测）：CreateMutexW 与 GetLastError 之间不得插入任何 Win32 调用。
    // 插入 eprintln! 后 last-error 从 183 (ERROR_ALREADY_EXISTS) 变成 6 (ERROR_INVALID_HANDLE)，
    // 导致「已有实例」被误判成「拿到锁」，两个实例同时运行并抢同一个 data 目录。
    // 因此下面两行必须紧邻，且 handle.is_null() 的判断不能插在中间。
    let (handle, last_error) = unsafe {
        let h = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        (h, GetLastError())
    };
    if handle.is_null() {
        return Err(error::AppError::SingleInstanceCreate(format!(
            "CreateMutexW 失败，错误码 {last_error}"
        )));
    }
    if is_already_running(last_error) {
        Ok(None)
    } else {
        Ok(Some(handle as isize))
    }
}

/// 判定 `GetLastError` 的返回值是否表示「已有实例」。
///
/// 抽成纯函数是为了可测：判定逻辑与 Win32 调用分离，测试不需要真的创建互斥体。
/// 只认 183（`ERROR_ALREADY_EXISTS`），其余一律视为「拿到锁」——
/// 这与 `CreateMutexW` 的语义一致：只有成功创建且对象已存在时才置 183。
#[cfg(windows)]
fn is_already_running(last_error: u32) -> bool {
    use windows_sys::Win32::Foundation::ERROR_ALREADY_EXISTS;
    last_error == ERROR_ALREADY_EXISTS
}

#[cfg(not(windows))]
fn acquire_single_instance() -> Result<Option<isize>, error::AppError> {
    Ok(Some(0))
}

#[cfg(all(test, windows))]
mod single_instance_tests {
    use super::is_already_running;
    use windows_sys::Win32::Foundation::ERROR_ALREADY_EXISTS;

    /// 固化判定常量：183 = ERROR_ALREADY_EXISTS。
    ///
    /// 这条测试存在的意义不是「验证 Windows 常量」，而是防止有人把判定
    /// 改成别的错误码（例如误用 ERROR_INVALID_HANDLE=6）。
    /// 实测：CreateMutexW 与 GetLastError 之间插入任何 Win32 调用，
    /// last-error 会从 183 变成 6，判定反转导致双开。
    #[test]
    fn already_exists_is_183() {
        assert_eq!(ERROR_ALREADY_EXISTS, 183);
    }

    /// 判定函数只认 183，其余一律视为「拿到锁」。
    #[test]
    fn only_183_counts_as_already_running() {
        assert!(is_already_running(183));
        assert!(!is_already_running(6));
        assert!(!is_already_running(0));
    }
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
    //
    // 隐式契约：Rust 侧不存在任何定时任务。ControlFlow::Wait 让 GetMessageW 永久阻塞，
    // 没有消息时事件循环完全不醒。任何「N 秒后重试 / 轮询 / 超时」的需求都不能靠这里
    // 实现，必须改成事件驱动（WebView2 回调、tray 事件、或 WaitUntil + 显式唤醒）。
    //
    // 唯一的定时器在 `src/shell.js` 的 `setTimeout(..., 6000)`（toast 自动隐藏），
    // 它跑在 WebView2 渲染进程，不依赖本事件循环，所以即使这里永久阻塞也照常触发。
    // 这里不写死行号：shell.js 改动会让行号失效，用 `setTimeout` + `6000` 检索即可。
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
                // tao 对所有 WM_SIZE 都改 MAXIMIZED 标志，最小化发 SIZE_MINIMIZED
                // 会把标志写成 false。最小化时跳过，避免图标闪回且污染状态。
                if !window.is_minimized() {
                    let now = window.is_maximized();
                    if now != last_maximized {
                        last_maximized = now;
                        webview::set_maximized_state(&webview, now);
                    }
                }
            }
            Event::UserEvent(app::UserEvent::Tray(cmd)) => match cmd {
                app::TrayCmd::Show => app::show(&window),
                app::TrayCmd::Hide => app::hide(&window),
                app::TrayCmd::Toggle => {
                    // 不能用 is_visible()：Offscreen 模式下窗口仍 visible，
                    // 恒为 true 会让托盘左键永远走 hide 分支，用户点不回来。
                    if app::is_hidden(&window) {
                        app::show(&window);
                    } else {
                        app::hide(&window);
                    }
                }
                app::TrayCmd::Reload => {
                    let _ = webview.reload();
                }
                app::TrayCmd::Quit => *control_flow = ControlFlow::Exit,
            },
            Event::UserEvent(app::UserEvent::Inject) => {
                webview::inject_ui(&webview);
                // 整页导航（刷新/登录跳转）会重建 DOM，新按钮默认显示「最大化」，
                // 必须按当前窗口状态同步一次，否则图标停在错误状态。
                webview::set_maximized_state(&webview, window.is_maximized());
                // 首次注入后检查 WebView2 版本是否过旧（Widevine 需要 123+）
                if !inject_warned {
                    inject_warned = true;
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
