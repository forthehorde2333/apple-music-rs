# apple-music-rs 实现计划

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 用 Rust + wry 构建一个无边框的 Apple Music 桌面壳，界面 100% 是 music.apple.com 网页版，支持托盘常驻与系统媒体键。

**Architecture:** `tao` 管理窗口与事件循环，`wry` 在窗口内创建 WebView2 加载远程 URL。Rust 侧只做三件事：窗口控制（无边框、拖动、缩放）、托盘、向页面注入自有 UI（红绿灯、提示条）并接收其 IPC 消息。DRM 完全由 WebView2 内部处理，Rust 不参与。

**Tech Stack:** Rust 2021 edition / wry 0.58.2 / tao 0.37 / tray-icon 0.28 / serde_json / windows-sys

**Spec:** `docs/superpowers/specs/2026-12-11-apple-music-rs-design.md`

## Global Constraints

- 目标平台：Windows x64，MSVC 工具链（`x86_64-pc-windows-msvc`）。
- WebView2 必须走 **Evergreen**（系统运行时），不指定 Fixed Version。
- 必须 `.with_autoplay(true)`，否则 Apple Music 播放路径失败。
- 注入脚本必须**幂等**：用 `document.getElementById('__shell_controls')` 早退，避免导航后重复注入。
- 注入元素一律用 `__shell_` 前缀，禁止查询或修改 Apple 的任何节点。
- data 目录固定在 exe 同级 `./data`，通过 `WebContext::new(Some(path))` 指定。
- 代码总量目标 1500 行以内；超过 3000 行视为失败。
- 依赖版本锁定：wry `=0.58.2`、tao `=0.37`、tray-icon `=0.28.0`。

## Review Focus

以下五类输入设计文档未明说，但都会让真实用户撞上。每个都在对应任务的测试里钉住。

1. **data 目录不可写**（exe 被放在 `C:\Program Files` 或只读盘）。期望：启动时明确提示「请把程序放在可写目录」，而不是静默崩溃或白屏。→ Task 2。
2. **机器没装 WebView2 运行时**。期望：提示去微软官网装运行时，而不是返回裸错误码。→ Task 3。
3. **页面导航后注入脚本重复执行**，红绿灯叠成两排。期望：导航后仍只有一组。→ Task 4。
4. **网络断开**时打开。期望：窗口不空白崩溃，能看到可理解的失败状态。→ Task 9。
5. **窗口被拖到极小**（宽度 < 400px）。期望：红绿灯不错位、不溢出。→ Task 4。

---

## File Structure

| 文件 | 职责 |
|---|---|
| `src/main.rs` | 入口。初始化、解析路径、建事件循环、组装各模块 |
| `src/app.rs` | `UserEvent` 枚举、`WindowCmd`、`TrayCmd`、hide/show 辅助 |
| `src/paths.rs` | exe 目录、data 目录解析与可写性检查 |
| `src/window.rs` | 无边框窗口创建、缩放边缘命中 |
| `src/webview.rs` | WebView 创建与配置（autoplay、UDF、IPC 注册）|
| `src/inject.rs` | 注入的 CSS 与 JS 常量生成 |
| `src/ipc.rs` | IPC 消息解析（JSON → `IpcCommand`）|
| `src/tray.rs` | 托盘图标、菜单、事件转发 |
| `src/error.rs` | 错误类型与用户可读文案 |

依赖方向：`main` → 所有；`window`/`webview`/`tray` → `app`/`error`；`inject`/`ipc`/`paths` 无内部依赖。

---

### Task 1: 项目骨架与依赖

**Files:**
- Create: `Cargo.toml`
- Create: `src/main.rs`
- Create: `.gitignore`

**Interfaces:**
- Consumes: 无
- Produces: 一个能 `cargo run` 打开空白窗口的骨架

- [ ] **Step 1: 创建项目**

```powershell
cd D:\Atlas\dsh\apple-music-rs
cargo init --name apple-music-rs
```

- [ ] **Step 2: 写 Cargo.toml**

```toml
[package]
name = "apple-music-rs"
version = "0.1.0"
edition = "2021"

[dependencies]
wry = "=0.58.2"
tao = "=0.37"
tray-icon = "=0.28.0"
serde = { version = "1", features = ["derive"] }
serde_json = "1"

[target.'cfg(windows)'.dependencies]
windows-sys = { version = "0.59", features = [
  "Win32_Foundation",
  "Win32_UI_WindowsAndMessaging",
  "Win32_UI_Shell",
] }

[profile.release]
opt-level = "z"
lto = true
codegen-units = 1
strip = true
panic = "abort"
```

- [ ] **Step 3: 写最小 main.rs**

```rust
use tao::{
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoop},
    window::WindowBuilder,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let event_loop = EventLoop::new();
    let window = WindowBuilder::new()
        .with_title("Apple Music")
        .with_inner_size(tao::dpi::LogicalSize::new(1280.0, 800.0))
        .build(&event_loop)?;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        if let Event::WindowEvent { event: WindowEvent::CloseRequested, .. } = event {
            *control_flow = ControlFlow::Exit;
        }
    });
}
```

- [ ] **Step 4: 编译验证**

Run: `cargo build`
Expected: 编译成功，生成 `target/debug/apple-music-rs.exe`

- [ ] **Step 5: 运行验证**

Run: `cargo run`
Expected: 出现一个 1280×800 的空白窗口，标题 "Apple Music"，点 × 能关闭

- [ ] **Step 6: 写 .gitignore 并提交**

```gitignore
/target
/data
```

```powershell
git add Cargo.toml Cargo.lock src/main.rs .gitignore
git commit -m "chore: scaffold rust project with wry and tao"
```

---

### Task 2: 路径解析与可写性检查

**Files:**
- Create: `src/paths.rs`
- Create: `src/error.rs`
- Modify: `src/main.rs`

**Interfaces:**
- Consumes: 无
- Produces:
  - `paths::exe_dir() -> PathBuf`
  - `paths::data_dir() -> PathBuf`（= exe_dir/data）
  - `paths::ensure_data_dir_writable() -> Result<PathBuf, AppError>`
  - `error::AppError` 枚举，含 `DataDirNotWritable { path: PathBuf, source: io::Error }`

- [ ] **Step 1: 写失败的测试**

在 `src/paths.rs` 末尾：

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_dir_is_sibling_of_exe() {
        let exe = exe_dir();
        assert_eq!(data_dir(), exe.join("data"));
    }

    #[test]
    fn ensure_creates_dir_when_missing() {
        let tmp = std::env::temp_dir().join("amrs-test-paths");
        let _ = std::fs::remove_dir_all(&tmp);
        let got = ensure_writable(&tmp).expect("should create");
        assert!(got.is_dir());
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn ensure_fails_on_unwritable_path() {
        let bad = std::path::PathBuf::from("Z:\\nonexistent\\data");
        let err = ensure_writable(&bad).unwrap_err();
        assert!(matches!(err, AppError::DataDirNotWritable { .. }));
    }
}
```

- [ ] **Step 2: 运行测试确认失败**

Run: `cargo test paths`
Expected: FAIL，`error[E0425]: cannot find function exe_dir`

- [ ] **Step 3: 写 error.rs**

```rust
use std::path::PathBuf;

#[derive(Debug)]
pub enum AppError {
    DataDirNotWritable { path: PathBuf, source: std::io::Error },
    WebView2RuntimeMissing,
    WebView2Init(String),
    Window(tao::error::OsError),
    WebView(wry::Error),
    Tray(String),
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DataDirNotWritable { path, source } => write!(
                f,
                "无法在 {} 创建数据目录：{}\n请把程序放在可写的位置（例如桌面或 D 盘），不要放在 Program Files 下。",
                path.display(), source
            ),
            Self::WebView2RuntimeMissing => write!(
                f,
                "这台机器没有安装 WebView2 运行时。\n请从 https://developer.microsoft.com/microsoft-edge/webview2/ 下载安装后重试。"
            ),
            Self::WebView2Init(e) => write!(f, "WebView2 初始化失败：{e}"),
            Self::Window(e) => write!(f, "窗口创建失败：{e}"),
            Self::WebView(e) => write!(f, "WebView 创建失败：{e}"),
            Self::Tray(e) => write!(f, "托盘创建失败：{e}"),
        }
    }
}

impl std::error::Error for AppError {}
```

- [ ] **Step 4: 写 paths.rs**

四个函数，签名固定，行为由 Step 1 的测试钉死：

```rust
pub fn exe_dir() -> PathBuf
pub fn data_dir() -> PathBuf
pub fn ensure_writable(dir: &Path) -> Result<PathBuf, AppError>
pub fn ensure_data_dir_writable() -> Result<PathBuf, AppError>
```

实现约束（测试没覆盖但必须遵守的）：
- `exe_dir` 用 `std::env::current_exe()` 取父目录；取不到时回退 `.`，**不 panic**。
- `ensure_writable` 用 `std::fs::create_dir_all`（不是 `create_dir`，要能建多级），失败时把 `io::Error` 装进 `AppError::DataDirNotWritable` 的 `source` 字段。
- 成功时返回传入路径本身，便于链式使用。

- [ ] **Step 5: 运行测试确认通过**

Run: `cargo test paths`
Expected: 3 passed

- [ ] **Step 6: 在 main.rs 里接入**

`main` 开头加：

```rust
mod error;
mod paths;

fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), error::AppError> {
    let data = paths::ensure_data_dir_writable()?;
    Ok(())
}
```

- [ ] **Step 7: 提交**

```powershell
git add src/paths.rs src/error.rs src/main.rs
git commit -m "feat: resolve data dir beside exe with writability check"
```

---
### Task 3: 无边框窗口加载 Apple Music

**Files:**
- Create: `src/window.rs`
- Create: `src/webview.rs`
- Create: `src/app.rs`
- Modify: `src/main.rs`

**Interfaces:**
- Consumes: `paths::ensure_data_dir_writable()`
- Produces:
  - `window::create(event_loop) -> Result<Window, AppError>`
  - `webview::create(window, data_dir, proxy) -> Result<WebView, AppError>`
  - `app::UserEvent` 枚举
  - 常量 `window::DEFAULT_WIDTH/HEIGHT/MIN_WIDTH/MIN_HEIGHT`、`webview::START_URL`

- [ ] **Step 1: 写 app.rs**

```rust
#[derive(Debug)]
pub enum UserEvent {
    Placeholder,
}
```

- [ ] **Step 2: 写 window.rs**

```rust
use crate::error::AppError;
use tao::{
    dpi::LogicalSize,
    event_loop::EventLoop,
    window::{Window, WindowBuilder},
};

pub const DEFAULT_WIDTH: f64 = 1280.0;
pub const DEFAULT_HEIGHT: f64 = 800.0;
pub const MIN_WIDTH: f64 = 400.0;
pub const MIN_HEIGHT: f64 = 300.0;

pub fn create(event_loop: &EventLoop<crate::app::UserEvent>) -> Result<Window, AppError> {
    WindowBuilder::new()
        .with_title("Apple Music")
        .with_decorations(false)
        .with_inner_size(LogicalSize::new(DEFAULT_WIDTH, DEFAULT_HEIGHT))
        .with_min_inner_size(LogicalSize::new(MIN_WIDTH, MIN_HEIGHT))
        .with_resizable(true)
        .build(event_loop)
        .map_err(AppError::Window)
}
```

- [ ] **Step 3: 写 webview.rs**

```rust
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
    WebViewBuilder::new_with_web_context(&mut ctx)
        .with_url(START_URL)
        .with_autoplay(true)
        .with_devtools(cfg!(debug_assertions))
        .build(window)
        .map_err(AppError::WebView)
}
```

- [ ] **Step 4: 改 main.rs**

```rust
fn run() -> Result<(), error::AppError> {
    let data = paths::ensure_data_dir_writable()?;

    let event_loop = EventLoop::<app::UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    let window = window::create(&event_loop)?;
    let _webview = webview::create(&window, &data, proxy)?;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        if let Event::WindowEvent { event: WindowEvent::CloseRequested, .. } = event {
            *control_flow = ControlFlow::Exit;
        }
    });
}
```

- [ ] **Step 5: 编译**

Run: `cargo build`
Expected: 编译成功

- [ ] **Step 6: 运行验证（关键里程碑）**

Run: `cargo run`
Expected:
- 出现无边框窗口（没有 Windows 标题栏）
- 窗口内显示 Apple Music 网页，能看到 Apple 的侧栏和播放条
- 关闭窗口后进程退出
- `target/debug/data/` 目录被创建，里面有 WebView2 缓存文件

- [ ] **Step 7: 手工验证登录态持久化**

在窗口内登录 Apple Music，关闭程序，重新 `cargo run`。
Expected: 仍是登录状态，不需要重新登录。

- [ ] **Step 8: 提交**

```powershell
git add src/app.rs src/window.rs src/webview.rs src/main.rs
git commit -m "feat: frameless window hosting Apple Music in WebView2"
```

---

### Task 4: 注入红绿灯与拖动区

**Files:**
- Create: `src/inject.rs`
- Modify: `src/webview.rs`

**Interfaces:**
- Consumes: 无
- Produces:
  - `inject::initialization_script() -> String`
  - 常量 `inject::DRAG_REGION_HEIGHT: u32 = 40`
  - 注入的 DOM id：`__shell_drag_region`、`__shell_controls`、`__shell_toast`
  - 页面全局函数 `window.__shell_toast(msg: string)`

- [ ] **Step 1: 写失败的测试**

在 `src/inject.rs` 末尾：

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_is_idempotent() {
        let s = initialization_script();
        assert!(s.contains("getElementById('__shell_controls')"), "必须用 getElementById 检查是否已注入");
    }

    #[test]
    fn script_contains_all_three_buttons() {
        let s = initialization_script();
        for cls in ["__shell-close", "__shell-min", "__shell-max"] {
            assert!(s.contains(cls), "缺少按钮 {cls}");
        }
    }

    #[test]
    fn script_sets_padding_top() {
        let s = initialization_script();
        assert!(s.contains("padding-top"), "必须把内容下移");
        assert!(s.contains("40"), "padding 值必须是 40px");
    }

    #[test]
    fn drag_region_uses_app_region() {
        let s = initialization_script();
        assert!(s.contains("app-region: drag"), "拖动区必须用 app-region");
        assert!(s.contains("app-region: no-drag"), "按钮必须 no-drag");
    }
}
```

- [ ] **Step 2: 运行测试确认失败**

Run: `cargo test inject`
Expected: FAIL，`cannot find function initialization_script`

- [ ] **Step 3: 写 inject.rs**

`initialization_script()` 返回一段 JS 字符串，用 `format!` 把 `DRAG_REGION_HEIGHT` 插入。脚本必须做这几件事，顺序固定：

1. 幂等早退：`if (document.getElementById('__shell_controls')) return;`
2. 创建 `<style id='__shell_style'>`，内容含：`html { padding-top: 40px !important; }`、`#__shell_drag_region { position: fixed; top:0; left:0; right:0; height:40px; app-region: drag; -webkit-app-region: drag; z-index: 2147483646; }`、`#__shell_controls { position: fixed; top:14px; left:16px; display:flex; gap:8px; app-region: no-drag; opacity:0; transition: opacity 160ms; z-index: 2147483647; }`、`#__shell_controls.visible { opacity: 1; }`、三个圆点按钮的 12px 圆形样式（`. __shell-close` 红 `#ff5f57`、`.__shell-min` 黄 `#febc2e`、`.__shell-max` 绿 `#28c840`）、`#__shell_toast` 的底部居中黑底白字样式（默认 `display:none`）
3. 创建 `div#__shell_drag_region` 挂到 `document.documentElement`
4. 创建 `div#__shell_controls`，循环 `['close','min','max']` 生成三个 `button`，每个按钮 `addEventListener('click', () => window.ipc.postMessage(JSON.stringify({cmd: k})))`
5. 创建 `div#__shell_toast`
6. `document.addEventListener('mousemove', e => box.classList.toggle('visible', e.clientX < 160 && e.clientY < 60))`
7. 定义 `window.__shell_toast = msg => { ...显示 6 秒后隐藏... }`

Rust 侧签名：

```rust
pub const DRAG_REGION_HEIGHT: u32 = 40;

pub fn initialization_script() -> String {
    // 用 format! 插入 DRAG_REGION_HEIGHT
}
```

- [ ] **Step 4: 运行测试确认通过**

Run: `cargo test inject`
Expected: 4 passed

- [ ] **Step 5: 接入 webview.rs**

在 `WebViewBuilder` 链上加：

```rust
.with_initialization_script(&inject::initialization_script())
```

- [ ] **Step 6: 运行验证**

Run: `cargo run`
Expected:
- 页面内容整体下移 40px，顶部出现空白拖动区
- 鼠标移到左上角时出现三个圆点（红、黄、绿）
- 移开鼠标后圆点淡出
- 点圆点**没有反应**（IPC 在 Task 5 实现）

- [ ] **Step 7: 验证幂等（Review Focus 3）**

在窗口内点 Apple 的侧栏切换页面几次，再按 `Ctrl+R` 刷新。
Expected: 仍然只有一组红绿灯，没有叠成两排。

- [ ] **Step 8: 验证极小窗口（Review Focus 5）**

把窗口拖到宽度约 400px。
Expected: 红绿灯位置正常，不溢出、不错位。

- [ ] **Step 9: 提交**

```powershell
git add src/inject.rs src/webview.rs
git commit -m "feat: inject traffic lights and drag region"
```

---
### Task 5: IPC 通道与窗口控制

**Files:**
- Create: `src/ipc.rs`
- Modify: `src/app.rs`
- Modify: `src/webview.rs`
- Modify: `src/main.rs`

**Interfaces:**
- Consumes: `app::UserEvent`
- Produces:
  - `ipc::IpcCommand` 枚举：`Close` / `Minimize` / `Maximize` / `Drag` / `Unknown`
  - `ipc::parse(body: &str) -> IpcCommand`
  - `app::WindowCmd` 枚举：`Close` / `Minimize` / `ToggleMaximize` / `Drag`
  - `app::UserEvent::Window(WindowCmd)`

- [ ] **Step 1: 写失败的测试**

在 `src/ipc.rs` 末尾：

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_close() {
        assert!(matches!(parse(r#"{"cmd":"close"}"#), IpcCommand::Close));
    }

    #[test]
    fn parses_minimize() {
        assert!(matches!(parse(r#"{"cmd":"min"}"#), IpcCommand::Minimize));
    }

    #[test]
    fn parses_maximize() {
        assert!(matches!(parse(r#"{"cmd":"max"}"#), IpcCommand::Maximize));
    }

    #[test]
    fn unknown_cmd_is_not_panic() {
        assert!(matches!(parse(r#"{"cmd":"whatever"}"#), IpcCommand::Unknown));
    }

    #[test]
    fn malformed_json_is_not_panic() {
        assert!(matches!(parse("not json at all"), IpcCommand::Unknown));
    }

    #[test]
    fn empty_body_is_not_panic() {
        assert!(matches!(parse(""), IpcCommand::Unknown));
    }
}
```

- [ ] **Step 2: 运行测试确认失败**

Run: `cargo test ipc`
Expected: FAIL，`cannot find function parse`

- [ ] **Step 3: 写 ipc.rs**

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IpcCommand { Close, Minimize, Maximize, Drag, Unknown }

pub fn parse(body: &str) -> IpcCommand
```

实现约束：
- 用 `serde::Deserialize` 定义一个私有结构体 `Raw { cmd: String }`。
- JSON 解析失败、字段缺失、`cmd` 值不认识 —— **全部返回 `Unknown`，绝不 panic、不 unwrap**。这是 Step 1 里三个测试的要求。
- 映射表：`"close"`→`Close`、`"min"`→`Minimize`、`"max"`→`Maximize`、`"drag"`→`Drag`。

- [ ] **Step 4: 运行测试确认通过**

Run: `cargo test ipc`
Expected: 6 passed

- [ ] **Step 5: 扩展 app.rs**

```rust
#[derive(Debug, Clone, Copy)]
pub enum WindowCmd {
    Close,
    Minimize,
    ToggleMaximize,
    Drag,
}

#[derive(Debug)]
pub enum UserEvent {
    Window(WindowCmd),
}
```

- [ ] **Step 6: 在 webview.rs 注册 IPC handler**

`create` 的 `_proxy` 改为 `proxy` 并在链上加：

```rust
.with_ipc_handler(move |req| {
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
```

- [ ] **Step 7: 在 main.rs 处理事件**

```rust
event_loop.run(move |event, _, control_flow| {
    *control_flow = ControlFlow::Wait;
    match event {
        Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
            *control_flow = ControlFlow::Exit;
        }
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
        _ => {}
    }
});
```

- [ ] **Step 8: 运行验证**

Run: `cargo run`
Expected:
- 鼠标移到左上角，点绿点 → 窗口最大化；再点 → 还原
- 点黄点 → 窗口最小化
- 点红点 → 程序退出

- [ ] **Step 9: 提交**

```powershell
git add src/ipc.rs src/app.rs src/webview.rs src/main.rs
git commit -m "feat: wire IPC for traffic light window controls"
```

---

### Task 6: 窗口拖动与边缘缩放

**Files:**
- Modify: `src/window.rs`
- Modify: `src/main.rs`

**Interfaces:**
- Consumes: `app::WindowCmd::Drag`
- Produces:
  - `window::hit_test_edge(x: i32, y: i32, w: i32, h: i32, border: i32) -> Option<ResizeEdge>`
  - `window::install_resize_hittest(window: &Window)`
  - `window::ResizeEdge` 枚举、常量 `window::RESIZE_BORDER: i32 = 5`

- [ ] **Step 1: 先验证拖动是否已可用**

Run: `cargo run`，按住顶部 40px 区域拖动。
Expected: 窗口跟着移动（`app-region: drag` 由 wry 默认开启）。

若不能拖动 → 跳到 Step 2 用 IPC 兜底；若能拖动 → 跳过 Step 2。

- [ ] **Step 2:（仅在 Step 1 失败时）改用 IPC 拖动**

在 `inject.rs` 的拖动区加：

```javascript
drag.addEventListener('mousedown', function (e) {
  if (e.button === 0) window.ipc.postMessage(JSON.stringify({ cmd: 'drag' }));
});
```

并把拖动区的 CSS 从 `app-region: drag` 改为 `app-region: no-drag`。

- [ ] **Step 3: 写缩放的测试**

缩放依赖 Win32，无法直接单测。把「坐标 → 命中区域」抽成纯函数后测它：

```rust
#[cfg(test)]
mod tests {
    use super::*;

    fn hit(x: i32, y: i32, w: i32, h: i32) -> Option<ResizeEdge> {
        hit_test_edge(x, y, w, h, RESIZE_BORDER)
    }

    #[test]
    fn left_edge_hits() {
        assert_eq!(hit(2, 400, 1280, 800), Some(ResizeEdge::Left));
    }

    #[test]
    fn right_edge_hits() {
        assert_eq!(hit(1278, 400, 1280, 800), Some(ResizeEdge::Right));
    }

    #[test]
    fn top_edge_hits() {
        assert_eq!(hit(600, 2, 1280, 800), Some(ResizeEdge::Top));
    }

    #[test]
    fn bottom_edge_hits() {
        assert_eq!(hit(600, 798, 1280, 800), Some(ResizeEdge::Bottom));
    }

    #[test]
    fn top_left_corner_hits() {
        assert_eq!(hit(2, 2, 1280, 800), Some(ResizeEdge::TopLeft));
    }

    #[test]
    fn center_hits_nothing() {
        assert_eq!(hit(640, 400, 1280, 800), None);
    }
}
```

- [ ] **Step 4: 运行测试确认失败**

Run: `cargo test window`
Expected: FAIL，`cannot find function hit_test_edge`

- [ ] **Step 5: 实现 hit_test_edge**

```rust
pub const RESIZE_BORDER: i32 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResizeEdge {
    Left, Right, Top, Bottom,
    TopLeft, TopRight, BottomLeft, BottomRight,
}

pub fn hit_test_edge(x: i32, y: i32, w: i32, h: i32, border: i32) -> Option<ResizeEdge> {
    let l = x < border;
    let r = x >= w - border;
    let t = y < border;
    let b = y >= h - border;
    match (l, r, t, b) {
        (true, _, true, _) => Some(ResizeEdge::TopLeft),
        (_, true, true, _) => Some(ResizeEdge::TopRight),
        (true, _, _, true) => Some(ResizeEdge::BottomLeft),
        (_, true, _, true) => Some(ResizeEdge::BottomRight),
        (true, _, _, _) => Some(ResizeEdge::Left),
        (_, true, _, _) => Some(ResizeEdge::Right),
        (_, _, true, _) => Some(ResizeEdge::Top),
        (_, _, _, true) => Some(ResizeEdge::Bottom),
        _ => None,
    }
}
```

- [ ] **Step 6: 运行测试确认通过**

Run: `cargo test window`
Expected: 6 passed

- [ ] **Step 7: 实现 install_resize_hittest**

用 `SetWindowSubclass` 挂在**父窗口** HWND 上（`window.hwnd()`），拦 `WM_NCHITTEST`：先调 `DefSubclassProc` 拿默认结果，若默认是 `HTCLIENT`，用 `GetClientRect` + `ScreenToClient` + `hit_test_edge` 算出边缘并返回对应的 `HTLEFT`/`HTRIGHT`/`HTTOP`/`HTBOTTOM`/`HTTOPLEFT`/`HTTOPRIGHT`/`HTBOTTOMLEFT`/`HTBOTTOMRIGHT`，否则返回默认结果。

```rust
pub fn install_resize_hittest(window: &Window) {
    // SetWindowSubclass(window.hwnd(), Some(proc_), 0x414D_5253, 0)
}
```

**注意**：这和「子类化 WebView2 被否决」不是同一件事。被否决的是 WebView2 的渲染子窗口（`Chrome_WidgetWin_*`，别人的窗口、多层、会重建）；这里是我们的父窗口，稳定且只有一层。

- [ ] **Step 8: 在 main.rs 接入**

`window::create` 之后调用 `window::install_resize_hittest(&window);`

- [ ] **Step 9: 运行验证**

Run: `cargo run`
Expected:
- 鼠标移到窗口四条边，光标变成缩放箭头
- 拖边缘能改变窗口大小
- 顶部 40px 仍能拖动窗口（不冲突）

- [ ] **Step 10: 提交**

```powershell
git add src/window.rs src/main.rs
git commit -m "feat: window resize via parent hwnd hit test"
```

---
### Task 7: 托盘图标与菜单

**Files:**
- Create: `src/tray.rs`
- Create: `assets/tray-icon.png`（32×32 PNG）
- Modify: `src/app.rs`
- Modify: `src/error.rs`
- Modify: `src/main.rs`

**Interfaces:**
- Consumes: `app::UserEvent`
- Produces:
  - `tray::create(proxy) -> Result<Tray, AppError>`
  - `app::TrayCmd` 枚举：`Show` / `Hide` / `Quit`
  - `app::UserEvent::Tray(TrayCmd)`

- [ ] **Step 1: 扩展 app.rs**

```rust
#[derive(Debug, Clone, Copy)]
pub enum TrayCmd {
    Show,
    Hide,
    Quit,
}

#[derive(Debug)]
pub enum UserEvent {
    Window(WindowCmd),
    Tray(TrayCmd),
}
```

- [ ] **Step 2: 写 tray.rs**

`tray-icon` 和 `MenuEvent` 的事件回调必须转发回主事件循环，不能直接在回调里操作窗口。

```rust
use crate::app::{TrayCmd, UserEvent};
use crate::error::AppError;
use tao::event_loop::EventLoopProxy;
use tray_icon::{
    menu::{Menu, MenuEvent, MenuItem},
    TrayIcon, TrayIconBuilder,
};

pub struct Tray {
    pub icon: TrayIcon,
}

pub fn create(proxy: EventLoopProxy<UserEvent>) -> Result<Tray, AppError> {
    let show = MenuItem::new("显示窗口", true, None);
    let hide = MenuItem::new("隐藏到托盘", true, None);
    let quit = MenuItem::new("退出", true, None);
    let (show_id, hide_id, quit_id) = (show.id().clone(), hide.id().clone(), quit.id().clone());

    let menu = Menu::new();
    menu.append(&show).ok();
    menu.append(&hide).ok();
    menu.append(&quit).ok();

    let icon = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("Apple Music")
        .with_menu_on_left_click(false)
        .build()
        .map_err(|e| AppError::Tray(e.to_string()))?;

    MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
        let cmd = if event.id == show_id {
            TrayCmd::Show
        } else if event.id == hide_id {
            TrayCmd::Hide
        } else if event.id == quit_id {
            TrayCmd::Quit
        } else {
            return;
        };
        let _ = proxy.send_event(UserEvent::Tray(cmd));
    }));

    Ok(Tray { icon })
}
```

**注意**：`MenuEvent::set_event_handler` 是全局单例，闭包必须 `move` 且捕获克隆出来的 `MenuId`，不能捕获 `MenuItem` 本身（生命周期不够长）。

- [ ] **Step 3: 准备图标**

放一个 32×32 的 PNG 到 `assets/tray-icon.png`。用 `tray_icon::Icon::from_path("assets/tray-icon.png", None)` 加载，并 `.with_icon(icon)` 加到 builder 上。

图标找不到时应降级为无图标托盘而不是崩溃：`if let Ok(icon) = Icon::from_path(...) { builder = builder.with_icon(icon); }`。

- [ ] **Step 4: 在 main.rs 接入**

```rust
let tray = tray::create(proxy.clone())?;
// 注意：tray 必须在 event_loop.run 之前创建，且整个生命周期内不能 drop
```

事件处理加：

```rust
Event::UserEvent(app::UserEvent::Tray(cmd)) => match cmd {
    app::TrayCmd::Show => {
        window.set_visible(true);
        window.set_focus();
    }
    app::TrayCmd::Hide => window.set_visible(false),
    app::TrayCmd::Quit => *control_flow = ControlFlow::Exit,
},
```

- [ ] **Step 5: 编译验证**

Run: `cargo build`
Expected: 编译成功

- [ ] **Step 6: 运行验证**

Run: `cargo run`
Expected:
- 系统托盘出现 Apple Music 图标
- 右键图标出现菜单：显示窗口 / 隐藏到托盘 / 退出
- 点「隐藏到托盘」窗口消失
- 点「显示窗口」窗口回来
- 点「退出」进程结束

- [ ] **Step 7: 提交**

```powershell
git add src/tray.rs src/app.rs src/error.rs src/main.rs assets/tray-icon.png
git commit -m "feat: tray icon with show/hide/quit menu"
```

---

### Task 8: 关窗口缩到托盘 + 播放保活

**Files:**
- Modify: `src/app.rs`
- Modify: `src/main.rs`

**Interfaces:**
- Consumes: `app::TrayCmd`
- Produces:
  - `app::HideMode` 枚举：`Invisible` / `Offscreen`
  - `app::hide(window: &Window)` / `app::show(window: &Window)`

- [ ] **Step 1: 改 CloseRequested 行为**

把原来的 `ControlFlow::Exit` 改成缩到托盘：

```rust
Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
    window.set_visible(false);
}
```

- [ ] **Step 2: 实测隐藏是否停播（关键）**

Run: `cargo run`

1. 在窗口里播一首歌
2. 点红绿灯的红点（或点关闭）
3. 等 30 秒
4. 检查：音频是否还在响？任务栏媒体浮层的进度条是否在走？

Expected: 若在响且在走 → `Invisible` 模式可用，**跳过 Step 3**。
若停播 → 进入 Step 3。

- [ ] **Step 3:（仅在 Step 2 停播时）改用移出屏幕**

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HideMode {
    Invisible,
    Offscreen,
}

pub const HIDE_MODE: HideMode = HideMode::Offscreen;

pub fn hide(window: &Window) {
    match HIDE_MODE {
        HideMode::Invisible => window.set_visible(false),
        HideMode::Offscreen => {
            window.set_skip_taskbar(true);
            window.set_outer_position(tao::dpi::PhysicalPosition::new(-32000, -32000));
        }
    }
}

pub fn show(window: &Window) {
    match HIDE_MODE {
        HideMode::Invisible => window.set_visible(true),
        HideMode::Offscreen => {
            window.set_skip_taskbar(false);
            window.set_outer_position(tao::dpi::PhysicalPosition::new(100, 100));
        }
    }
    window.set_focus();
}
```

- [ ] **Step 4: 替换所有 hide/show 调用**

托盘菜单的 Show/Hide 与 CloseRequested 都改用 `app::hide` / `app::show`。

- [ ] **Step 5: 运行验证**

Run: `cargo run`
Expected:
- 播歌时点关闭 → 窗口消失（或移出屏幕），**歌继续放**
- 托盘菜单点「显示窗口」→ 窗口回来，仍在播放
- 托盘菜单点「退出」→ 进程结束，音乐停止

- [ ] **Step 6: 提交**

```powershell
git add src/app.rs src/main.rs
git commit -m "feat: close to tray keeps playback alive"
```

---
### Task 9: 错误提示与网络失败处理

**Files:**
- Modify: `src/webview.rs`
- Modify: `src/main.rs`

**Interfaces:**
- Consumes: `window.__shell_toast(msg)`（Task 4 已注入）
- Produces: `webview::show_toast(webview: &WebView, msg: &str)`

- [ ] **Step 1: 写 toast 调用的辅助函数**

在 `src/webview.rs`：

```rust
pub fn show_toast(webview: &WebView, msg: &str) {
    let escaped = msg.replace('\\', "\\\\").replace('\'', "\\'");
    let script = format!("window.__shell_toast && window.__shell_toast('{escaped}');");
    let _ = webview.evaluate_script(&script);
}
```

- [ ] **Step 2: 写 escaping 的测试**

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toast_script_escapes_single_quote() {
        assert_eq!(escape_js_string("it's"), "it\\'s");
    }

    #[test]
    fn toast_script_escapes_backslash() {
        assert_eq!(escape_js_string("a\\b"), "a\\\\b");
    }
}
```

把转义抽成 `pub fn escape_js_string(s: &str) -> String` 以便测试。

- [ ] **Step 3: 运行测试确认失败再通过**

Run: `cargo test webview`
Expected: 先 FAIL（函数不存在），实现后 2 passed

- [ ] **Step 4: 限制导航到 Apple 域名**

`WebViewBuilder` 链上加：

```rust
.with_navigation_handler(|url| {
    url.starts_with("https://music.apple.com")
        || url.starts_with("https://idmsa.apple.com")
        || url.starts_with("https://authorize.music.apple.com")
})
```

**注意**：不要在这个 handler 里调 `open_in_browser`，因为它可能在 WebView 初始化前触发。外部链接的打开留到 Task 10 之后的增强，本任务只做「拦住非 Apple 域名」。

- [ ] **Step 5: 验证断网表现（Review Focus 4）**

断开网络，运行 `cargo run`。
Expected: 窗口不崩溃，WebView2 显示它自己的错误页（不是纯白），程序仍能正常关闭和退出。

- [ ] **Step 6: 编译并提交**

```powershell
cargo build
git add src/webview.rs src/main.rs
git commit -m "feat: toast helper and navigation allowlist"
```

---

### Task 10: 单实例、构建脚本与收尾

**Files:**
- Modify: `src/main.rs`
- Create: `README.md`
- Create: `build.ps1`

**Interfaces:**
- Consumes: 全部
- Produces: 可交付的 release 构建

- [ ] **Step 1: 加单实例锁**

用文件锁，不引新依赖：

```rust
fn acquire_single_instance(data_dir: &std::path::Path) -> Option<std::fs::File> {
    let lock_path = data_dir.join("app.lock");
    std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(&lock_path)
        .ok()
}
```

`run()` 里在拿到 `data` 之后调用。返回 `None` 时打印提示并退出。

**已知限制（写进 README）**：这只是最小实现，不做跨进程检测。第二次启动**不会**激活已有窗口，而是直接退出。真正要做需要命名互斥体（`CreateMutexW`）+ `FindWindowW` 激活，列为后续增强。

- [ ] **Step 2: 写 README.md**

必须覆盖：
- 如何构建（`cargo build --release` 或 `build.ps1`）
- data 目录在哪（exe 同级 `./data`）
- **登录态不跨机**：同机换目录保留，换机器或换 Windows 用户需重登
- **Widevine 出问题时的排查顺序**：先确认 WebView2 版本，再确认 CDM 是否还在，最后看 Apple 侧
- 已知缺陷：任务栏媒体浮层的应用名会显示成「Microsoft Edge WebView2」

- [ ] **Step 3: 写 build.ps1**

```powershell
cargo build --release
New-Item -ItemType Directory -Force -Path dist | Out-Null
Copy-Item target/release/apple-music-rs.exe dist/
Copy-Item -Recurse -Force assets dist/
Write-Host "输出在 dist\apple-music-rs.exe"
```

- [ ] **Step 4: 构建 release 并验证**

```powershell
.\build.ps1
```

Expected:
- `dist/apple-music-rs.exe` 存在
- 双击它能启动，能播歌
- 检查 exe 体积（目标 < 10 MB）

- [ ] **Step 5: 全量验证清单**

逐条跑一遍，全部打勾才算完成：

- [ ] 双击 exe，1 秒内出现窗口（目标 1）
- [ ] 能完整播放一首歌，不是 30 秒试听（目标 2）
- [ ] 关窗口缩托盘，歌继续放（目标 3）
- [ ] 键盘媒体键生效（目标 4）
- [ ] 任务栏媒体浮层显示歌名封面（目标 5）
- [ ] 整个文件夹拷到 `D:\tmp\amrs-test`，登录态还在（目标 6）
- [ ] exe 体积 < 10 MB（目标 7）
- [ ] `cargo build` 无 warning，`cargo clippy` 无 error（目标 8）
- [ ] 代码行数 `Get-ChildItem src -Recurse -Filter *.rs | Get-Content | Measure-Object -Line` < 1500
- [ ] 拖动窗口后内存不暴涨（Q34）

- [ ] **Step 6: 提交并打 tag**

```powershell
git add README.md build.ps1 src/main.rs
git commit -m "feat: single instance lock, build script and readme"
git tag v0.1.0
```

---

## 执行顺序说明

**Task 1–3 是阻塞链**：没有编译环境就没有后续。Task 3 是**关键里程碑** —— 能加载 Apple Music 就证明整条技术路线通了。

**如果 Task 3 就失败**（WebView2 初始化不了、Apple Music 加载不了），停下来重新评估，不要继续做 Task 4 之后的事。

Task 4–6 都改 `inject.rs` / `window.rs`，实现上必须串行。

Task 7–8 依赖 Task 3 的窗口对象。Task 9–10 是收尾，可以在任何时点插入。

**关于 Task 6 的拖动**：wry 0.58.2 默认开启了 `ICoreWebView2Settings9::SetIsNonClientRegionSupportEnabled`，所以 `app-region: drag` 应该开箱可用。Step 1 是验证这一点；如果可用，Step 2 整步跳过，能省掉 IPC 拖动和 `tao#1470` 的坑。