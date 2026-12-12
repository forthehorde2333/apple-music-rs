mod app;
mod error;
mod paths;
mod webview;
mod window;

use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};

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

    // 必须让 webview 活到事件循环结束：移进闭包捕获，而不是留在外部
    let webview = webview::create(&window, &data, proxy)?;

    event_loop.run(move |event, _, control_flow| {
        // 捕获 webview 和 window，保证它们在循环期间不被 drop
        let _ = (&webview, &window);
        *control_flow = ControlFlow::Wait;
        if let Event::WindowEvent { event: WindowEvent::CloseRequested, .. } = event {
            *control_flow = ControlFlow::Exit;
        }
    });
}