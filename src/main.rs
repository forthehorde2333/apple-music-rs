mod app;
mod error;
mod inject;
mod ipc;
mod paths;
mod tray;
mod webview;
mod window;

use std::time::{Duration, Instant};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};

/// 页面加载完成后的注入时间点（秒）。
/// wry 的 with_initialization_script 对远程 URL 不可靠（见 ledger Ruling 12），
/// 所以在这些时间点主动 evaluate_script 注入自有 UI。
const INJECT_SCHEDULE_SECS: [u64; 3] = [3, 12, 25];

/// 单实例锁。用命名互斥体（CreateMutexW）而不是文件锁：
/// 文件锁在进程崩溃后会留下残留，互斥体随进程结束自动释放。
#[cfg(windows)]
fn acquire_single_instance() -> Option<isize> {
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows_sys::Win32::System::Threading::CreateMutexW;
    let name: Vec<u16> = "Global\\apple-music-rs-single-instance\0".encode_utf16().collect();
    let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
    if handle.is_null() {
        return None;
    }
    let err = unsafe { GetLastError() };
    if err == ERROR_ALREADY_EXISTS {
        None
    } else {
        Some(handle as isize)
    }
}

#[cfg(not(windows))]
fn acquire_single_instance() -> Option<isize> {
    Some(0)
}

fn main() {
    // 已有实例在跑：直接退出（不做窗口激活，见 README 已知限制）
    let _lock = match acquire_single_instance() {
        Some(h) => h,
        None => {
            eprintln!("Apple Music 已在运行。");
            std::process::exit(0);
        }
    };

    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), error::AppError> {
    let data = paths::ensure_data_dir_writable()?;

    let mut builder = EventLoopBuilder::<app::UserEvent>::with_user_event();
    let event_loop = builder.build();
    let proxy = event_loop.create_proxy();
    let window = window::create(&event_loop)?;
    window::install_resize_hittest(&window);

    // 托盘必须在事件循环线程创建，且活到进程结束
    let _tray = tray::create(proxy.clone())?;
    let webview = webview::create(&window, &data, proxy)?;

    let start = Instant::now();
    let mut injected: Vec<u64> = Vec::new();

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(200));
        match event {
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                // 关窗口缩到托盘，歌继续放（目标 3）
                app::hide(&window);
            }
            Event::UserEvent(app::UserEvent::Tray(cmd)) => match cmd {
                app::TrayCmd::Show => app::show(&window),
                app::TrayCmd::Hide => app::hide(&window),
                app::TrayCmd::Quit => *control_flow = ControlFlow::Exit,
            },
            Event::UserEvent(app::UserEvent::Window(cmd)) => match cmd {
                app::WindowCmd::Close => *control_flow = ControlFlow::Exit,
                app::WindowCmd::Minimize => window.set_minimized(true),
                app::WindowCmd::ToggleMaximize => {
                    window.set_maximized(!window.is_maximized());
                }
                app::WindowCmd::Drag => {
                    let _ = window.drag_window();
                }
            },
            Event::MainEventsCleared => {
                let elapsed = start.elapsed().as_secs();
                for &t in &INJECT_SCHEDULE_SECS {
                    if elapsed >= t && !injected.contains(&t) {
                        injected.push(t);
                        webview::inject_ui(&webview);
                    }
                }
            }
            _ => {}
        }
    });
}