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

fn main() {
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
                *control_flow = ControlFlow::Exit;
            }
            Event::UserEvent(app::UserEvent::Tray(cmd)) => match cmd {
                app::TrayCmd::Show => {
                    window.set_visible(true);
                    window.set_focus();
                }
                app::TrayCmd::Hide => window.set_visible(false),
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