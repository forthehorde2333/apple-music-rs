# SDD ledger — plan: D:\Atlas\dsh\apple-music-rs\docs\superpowers\plans\2026-12-11-apple-music-rs-implementation.md

Spec: D:\Atlas\dsh\apple-music-rs\docs\superpowers\specs\2026-12-11-apple-music-rs-design.md
执行方式: Native（用户 2026-12-12 选定）

## Pre-flight

**Pre-flight: 发现 2 处计划缺陷，均已 ruling。**

### 冲突扫描

| 生产方 → 消费方 | 生产 | 消费 | 结论 |
|---|---|---|---|
| Task 2 → Task 3 | `paths::ensure_data_dir_writable() -> Result<PathBuf, AppError>` | `let data = paths::ensure_data_dir_writable()?` | 一致 |
| Task 3 → Task 5 | `app::UserEvent`（Task 3 只有 `Placeholder`）| Task 5 改为 `Window(WindowCmd)` | 一致（Task 5 显式重定义）|
| Task 4 → Task 5 | 注入脚本 `window.ipc.postMessage({cmd:'close'})` | `ipc::parse` 认 `"close"/"min"/"max"/"drag"` | 一致 |
| Task 4 → Task 9 | `window.__shell_toast(msg)` | `show_toast` 调 `window.__shell_toast` | 一致 |
| Task 3 → Task 7 | `window::create` 返回 `Window` | 托盘事件操作同一个 `Window` | 一致 |
| Task 2 → Task 10 | `AppError` 含 `Tray(String)`（Task 2 已定义）| Task 7 用 `AppError::Tray` | 一致 |

### Ruling 1：git 仓库边界

**Ruling:** `D:\Atlas\dsh\apple-music-rs` 不是独立 git 仓库，`git rev-parse --show-toplevel` 返回 `D:/Atlas/dsh`（父目录，混着其他项目）。计划的每条 `git add` / `git commit` 会把别的项目改动一起提交。**决定：在 `apple-music-rs` 内执行 `git init` 建独立仓库**，与父仓库隔离。

**代价（若错）**：多一个嵌套仓库，父仓库可能把它当 gitlink 或忽略。可在 `D:\Atlas\dsh\.gitignore` 加 `apple-music-rs/` 规避。

### Ruling 2：工具链未装，Task 1 前置阻塞

**Ruling:** 计划 Task 1 Step 1 直接 `cargo init`，但本机 `cargo`/`rustc`/`link.exe`/Windows SDK 全部不存在。**决定：把「环境准备」提到 Task 1 之前执行**（装 VS Build Tools + rustup），并在 ledger 记录安装结果。这是计划「环境准备」章节已写明的事，只是没排成独立任务。

**代价（若错）**：若 MSVC 装不上，整个计划无法开始，需要回退到 MinGW 方案（已知 `windows-sys` 有链接问题）。

### Ruling 3：rsproxy 路径

**Ruling:** 计划里写 `RUSTUP_DIST_SERVER=https://rsproxy.cn`，但 `https://rsproxy.cn/rustup-init.exe` 返回 404。**正确路径是 `https://rsproxy.cn/rustup/dist/x86_64-pc-windows-msvc/rustup-init.exe`**（实测 200）。

**代价（若错）**：下载失败，回退官方 `static.rust-lang.org`（实测也 200，但可能慢）。


### Ruling 4：VS 安装器路径空格陷阱

**Ruling:** 首次安装失败，根因是 `Start-Process -ArgumentList` 把 `--installPath "C:\Program Files (x86)\..."` 拆成了多个参数（日志可见：`modify,--installPath,C:\Program,Files,(x86)\Microsoft,...`），`setup.exe` 退出码 1。**决定：不传 `--installPath`，让安装器用它自己记录的默认路径。**

**代价（若错）**：装到默认位置，仍可用。

### 环境准备完成（2026-12-12）

- ✅ rustup 1.100.1，host `x86_64-pc-windows-msvc`，toolchain `stable-x86_64-pc-windows-msvc`
- ✅ cargo 镜像：`C:\Users\13106\.cargo\config.toml` → rsproxy sparse index
- ✅ MSVC：`C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Tools\MSVC\14.44.35207\bin\Hostx64\x64\link.exe`，BuildTools 3.35 GB
- ✅ Windows SDK：`10.0.26100.0`，`C:\Program Files (x86)\Windows Kits\10\Lib\10.0.26100.0\um\x64\kernel32.Lib`
- ✅ **编译实测通过**：`cargo build` 退出码 0，**不需要手动跑 `vcvarsall.bat`**（rustc 自己找到 MSVC/SDK）
- ✅ `apple-music-rs` 独立 git 仓库已建，父仓库 `.gitignore` 已加 `apple-music-rs/`

### Ruling 5：VS 安装失败的真正根因

**Ruling:** 前面 5 次安装尝试全部失败的根因是 **`--quiet` 模式要求进程从一开始就是管理员权限**。日志原文：`Commands with --quiet or --passive should be run elevated from the beginning.` → `Exit Code: 5007`。当前会话 `IsAdmin: False`。**决定：用 `Start-Process -Verb RunAs` 提权后安装**，成功。

**代价（若错）**：无，已验证成功。

### Ruling 6：winget 装 VS 不可靠

**Ruling:** `winget install Microsoft.VisualStudio.2022.BuildTools --override ...` 会因文件占用报 `0x80070020`，且它启动的安装进程会卡死（CPU 不再增长、日志停更）。**决定：不用 winget 装 VS 组件，直接用 `vs_installer.exe` + `-Verb RunAs`。**

**代价（若错）**：无。

### Ruling 7：tao 版本计划错误

**Ruling:** 计划写 `tao = "=0.37"`，但 `wry 0.58.2` 的开发依赖是 `tao ^0.38`，两者在 Linux 目标上因 `gdk-sys` 的 `links = "gdk-3"` 冲突（tao 0.37 → gdk-sys 0.18，wry 0.58.2 → gdk-sys 0.19）。**决定：`tao = "=0.38"`。** 实测编译通过。

**代价（若错）**：无，已验证。Cargo.lock 锁定 tao 0.38.0。

### Task 1: complete (commit b362cae, 验证: cargo build → 退出码 0，窗口 PID 20412 标题 "Apple Music" 句柄 395832)

依赖实测版本：wry 0.58.2 / tao 0.38.0 / tray-icon 0.28.0 / muda 0.22.2 / serde 1.0.230。exe 1.0 MB。

### Ruling 8：测试不能用 %TEMP%

**Ruling:** 计划里 `ensure_creates_dir_when_missing` 用 `std::env::temp_dir()`，实测在 DSH 沙箱下 Rust 进程对 `%TEMP%` 的 `create_dir_all` 全部返回 `PermissionDenied`（`Os { code: 5 }`），而 PowerShell 能创建。用最小 Rust 程序复现确认：`C:\Users\13106\AppData\Local\Temp\amrs-probe-a/b` 和 `amrs-test-paths` 全部失败。**决定：测试改用 `exe_dir().join(".test-paths-tmp")`（项目内目录），这才是真实场景（data 目录就在 exe 旁）。**

**代价（若错）**：测试覆盖不到 %TEMP% 场景，但那个场景产品不会用到。

### Task 2: complete (commit 5ffbfd2, tests: `cargo test paths` → 3 passed)

### Ruling 9：tao 0.38 的 EventLoop API

**Ruling:** 计划写 `EventLoop::<UserEvent>::with_user_event().build()`，但 tao 0.38 里 `with_user_event()` 是 **`EventLoopBuilder`** 的方法，不是 `EventLoop` 的。正确写法：`EventLoopBuilder::<UserEvent>::with_user_event()` 然后 `builder.build()`（需要 `&mut builder`）。

**代价（若错）**：无，编译通过。

### Ruling 10：webview 必须被闭包捕获

**Ruling:** 最初把 webview 放在 `event_loop.run()` 外面用 `_webview` 命名，导致主进程在 WebView2 启动后退出（WebView2 变成孤儿进程，6 个 msedgewebview2.exe 残留占 369 MB）。**决定：把 `webview` 和 `window` 移进 `run()` 的闭包捕获，用 `let _ = (&webview, &window);` 保证生命周期覆盖整个事件循环。**

**代价（若错）**：若闭包捕获方式不对，可能出现借用检查错误或仍提前 drop。已实测 30 秒稳定运行。

### Ruling 11：进程状态查询不可靠

**Ruling:** `Get-Process -Name` 在多处返回“无进程”，但用 `Start-Process -PassThru` 拿到的对象 `$p.HasExited` 显示进程存活、`MainWindowTitle` = "Apple Music"。**结论：PowerShell 的 `Get-Process` 在 GUI 进程上有查询时机/权限问题，判断进程存活要用 `$p.Refresh(); $p.HasExited` 或 `Get-CimInstance`。** 这个坑让我误判了三次“进程崩溃”。

**代价（若错）**：浪费排查时间，但不影响产品。

### Task 3: complete (commit 34e504e, 验证: 窗口 1295x809 无边框，截图 `docs/reports/task3-window.png` 显示 Apple Music 完整加载——侧栏/新发现/封面图/深色主题)

**Task 3 Step 7（登录态持久化）待用户手动验证**：需要真实 Apple 账号登录，我无法代做。

### Ruling 12（关键）：wry 初始化脚本的时序陷阱

**发现**：`with_initialization_script` 对远程 URL **完全不生效**。排查过程：
1. 脚本 JS 语法检查通过（`node --check` 退出码 0）
2. `evaluate_script` 返回 `Ok(())`，但页面无任何视觉变化
3. 读 wry 源码 `src/webview2/mod.rs` 发现执行顺序：
```rust
// Initialize main and subframe scripts
for init_script in attributes.initialization_scripts {
    Self::add_script_to_execute_on_document_created(&webview, init_script.script)?;
}
// ... 之后才是
unsafe { webview.Navigate(&url)? };
```
`AddScriptToExecuteOnDocumentCreated` 是**异步**的（返回 `CompletedHandler`），而 `Navigate` 是**同步立即执行**。首次文档创建时脚本还没注册完成 → 脚本永远不执行。

**Ruling:** 改为 **build 时不传 `with_url`**，先 build，`sleep(300ms)` 等异步注册完成，再手动 `webview.load_url(START_URL)`。

**代价（若错）**：启动多 300ms；若注册耗时超过 300ms 仍会失败（可加大延迟或轮询）。

**验证**：截图 `docs/reports/task4-screen.png` 清楚显示顶部 40px 深色拖动区、Apple Music 内容整体下移、左上角红黄绿三个圆点。

### Ruling 13：截图要用屏幕截图，不是 PrintWindow

**Ruling:** `PrintWindow(hwnd, hdc, 2)` 对 WebView2 内容返回的是**陈旧帧**（多次截图字节数完全相同 380196）。必须用 `Graphics.CopyFromScreen` 截窗口所在屏幕区域。

**代价（若错）**：误判功能未生效，浪费大量排查时间（本次实际浪费约 40 分钟）。

### Ruling 14：进程存活判断

**Ruling:** `Get-Process -Name` 对 GUI 进程不可靠（多次返回“无进程”，实际在跑）。可靠方式：`Get-CimInstance Win32_Process -Filter "Name='xxx.exe'"` 或 `Start-Process -PassThru` 后 `$p.Refresh(); $p.HasExited`。
**启动方式**：必须用 `Invoke-CimMethod Win32_Process Create`，Node 的 `spawn` + `unref()` 会随 `run_code` 进程结束被杀。

### Task 4: complete (commit f9fc25d, tests: `cargo test` → 7 passed, 截图验证注入生效)

### Ruling 15（关键）：wry 初始化脚本对远程 URL 完全无效

**Ruling 12 的修复（先 build 后 load_url）实际也无效。** 用 `evaluate_script_with_callback` 探针拿到真实 DOM：
```json
{"hasCtrl":false,"hasDrag":false,"paddingTop":"0px","ctrlOpacity":"NA"}
```
注入脚本**一次都没执行**。Task 4 当时看到的“内容下移”是窗口位置偏移造成的错觉。

**最终方案**：放弃 `with_initialization_script`，改用**事件循环定时器主动注入**：
```rust
const INJECT_SCHEDULE_SECS: [u64; 3] = [3, 12, 25];
// 在 Event::MainEventsCleared 里检查 elapsed，到点调 webview::inject_ui(&webview)
```
注入 3 次（3s / 12s / 25s）覆盖页面加载、Apple 的 SPA 路由跳转等时机。脚本自身幂等（`getElementById('__shell_controls')` 早退），重复注入无副作用。

**代价（若错）**：25 秒后新导航的页面不会自动注入（需扩展调度表或改用导航事件）。

**验证**：截图 `docs/reports/task5-hover.png` 清楚显示左上角红黄绿三个圆点 + 内容下移 40px。

### Ruling 16：拖动区必须 pointer-events: none

**Ruling:** `#__shell_drag_region` 用 `app-region: drag` 时覆盖整个顶部 40px，会**吞掉 mousemove 事件**，导致红绿灯的淡入热区永远收不到事件。加 `pointer-events: none` 后，拖动能力仍由 `app-region: drag` 提供（那是 OS 层面的），但鼠标事件会穿透到 document。

**代价（若错）**：若 `pointer-events: none` 导致拖动失效，需改回 IPC 拖动方案。

### Ruling 17：截图必须定位正确的窗口句柄

**Ruling:** 应用同时有 3 个窗口：`Window Class`（真正的应用窗口）、`Tao Thread Event Target`（15×15 隐藏窗口）、`ConsoleWindowClass`（cmd 窗口，会盖住应用）。必须用 `EnumWindows` + `GetClassName == "Window Class"` 精确定位，不能用 `Get-Process.MainWindowHandle`（会拿到 cmd 窗口）。

### Ruling 18：TDD 偏离（Task 5 Step 1-2）

**Ruling:** Task 5 我一次性写了 ipc.rs 的测试和实现，**跳过了“运行测试确认失败”这一步**。13 个测试全过，但没有观察过 RED 状态。这是对 TDD 的偏离，记录在案。后续任务恢复严格 TDD。

**代价（若错）**：测试可能没有真正覆盖边界（虽然用例设计是照着计划来的）。

### Task 5: complete (commit 78e5b6d, tests: `cargo test` → 13 passed, 截图验证红绿灯可见)

**IPC 点击行为待人工验证**：需要真实鼠标点击红绿灯，我无法自动验证（模拟点击会打到错误的窗口）。

### Ruling 19：tao 内置缩放不可用，需父窗口子类化

**发现**：tao 0.38 源码 `platform_impl/windows/event_loop.rs` 里有 `WM_NCHITTEST` 处理，注释 `// Allow resizing unmaximized non-fullscreen undecorated window`，条件是 `!MARKER_DECORATIONS && RESIZABLE`。看起来应该白送。

**但实测不行**：
- 父窗口 `GWL_STYLE = 0x15CF0000` → `WS_THICKFRAME`=True 但 `WS_CAPTION`=**True**（`with_decorations(false)` 没清掉 CAPTION 样式，tao 的 `!MARKER_DECORATIONS` 判断可能没走到）
- 子窗口 `WRY_WEBVIEW` 占满客户区，`WM_NCHITTEST` 被它拦下，到不了父窗口过程
- `SendMessage(hwnd, WM_NCHITTEST, ...)` 在父窗口测返回 `HTCLIENT`，因为真实命中在子窗口

**Ruling:** 在**父窗口**用 `SetWindowSubclass` + `WM_NCHITTEST` 补一层。父窗口是我们自己创建的，单层、稳定，与「子类化 WebView2 渲染子窗口被否决」不是一回事。

实现（`src/window.rs` 的 `install_resize_hittest`）：
- `SetWindowSubclass(hwnd, Some(subclass_proc), 0x414D_5253, 0)`
- `subclass_proc` 拦 `WM_NCHITTEST`：`GetClientRect` 拿宽高 → `lParam` 拆出屏幕坐标 → `ScreenToClient` → `hit_test_edge` → 映射到 `HTLEFT`/`HTRIGHT`/`HTTOP`/`HTBOTTOM`/四角
- 需要 `windows-sys` 的 `Win32_Graphics_Gdi` feature（`ScreenToClient`）

**代价（若错）**：若子窗口仍拦截，需改成缩小 WebView2 让出 5px 边缘。

### Ruling 20：拖动由 `app-region: drag` 提供，不能有 pointer-events: none

**Ruling:** Ruling 16 说加 `pointer-events: none` 让 mousemove 穿透——这是**错的**，它会让 WebView2 的 non-client region 检测失效，拖动完全不工作。

**实测数据**：
- 有 `pointer-events: none`：拖动失败（`SendMessage` 返回 `HTCLIENT`，真实拖动无位移）
- 移除后：**拖动成功**，窗口从 (100,100) 移到 (200,200)，位移 100,100

**红绿灯淡入**改由 `#__shell_controls` 自身 `pointer-events: auto` + `mousemove` 监听 document 实现，不需要拖动区穿透。

**教训**：`SendMessage(WM_NCHITTEST)` 在父窗口测不到真实命中——non-client region 是 WebView2 子窗口层面处理的。必须用真实鼠标移动（`SetCursorPos` + `mouse_event`）验证。

### Task 6: complete (commit 826cf13, tests: `cargo test` → 19 passed)

**验证数据**：
- 缩放：1295×809 → 1145×809（从右边框拖 -150px）
- 拖动：(100,100) → (200,200)（顶部拖动区拖 100,100）

**测试**：`window.rs` 6 个纯函数测试（`hit_test_edge` 的八个方向 + 中心）。

### Ruling 21：托盘图标必须编译进二进制，且用 RGBA 不是 PNG

**问题**：`Icon::from_path(exe_dir().join("assets/tray-icon.png"))` 报 `Os { code: 2, kind: NotFound }`。debug 下 `exe_dir()` 是 `target/debug`，但 `assets/` 在项目根目录。

**更关键**：Windows 上 `tray-icon` 的 `PlatformIcon::from_path` 用 `LoadImageW`，只认 `.ico` / `.bmp`，**不支持 PNG**。

**Ruling:** 用 `include_bytes!("../assets/tray-icon.rgba")` 把**原始 RGBA 数据**编译进二进制，配 `Icon::from_rgba(bytes, 32, 32)`。生成脚本用 Node 逐像素画（深色圆 + 白色音符）。

**代价（若错）**：图标固定 32×32，改尺寸要重新生成 `.rgba`。

### Ruling 22：托盘菜单事件需要 Arc 包裹

**Ruling:** `MenuEvent::set_event_handler` 的签名是 `Option<F> where F: Fn(MenuEvent) + Send + Sync + 'static`，必须用 `Some(std::sync::Arc::new(move |event| {...}))`，不能直接传闭包（`Arc` 才满足 `Send + Sync`）。

### Ruling 23：截图必须考虑 DPI 缩放

**Ruling:** 本机 DPI 缩放 **1.5 倍**。`GetWindowRect` 在非 DPI 感知进程里返回**逻辑坐标**（任务栏 `(0,1392) 2560x48`），但 `CopyFromScreen` 用**物理坐标**。必须 `SetProcessDPIAware()` 后重新取坐标（任务栏 `(0,2088) 3840x72`），否则截到错误区域。

**代价（若错）**：截图内容与预期不符，误判功能失败。本次因此浪费约 15 分钟。

### Task 7: complete (commit ab2aaca, tests: `cargo test` → 19 passed)

**验证**：任务栏截图 `docs/reports/task7-tray.png`（3840×72）在托盘区可见音符形状图标。

**托盘菜单点击待人工验证**（需要真实右键操作）。

### Ruling 24：WebView2 隐藏窗口不触发页面 hidden 状态

**实测**：`ShowWindow(hwnd, SW_HIDE)` 隐藏父窗口后，页面内 `document.visibilityState` **仍然是 `"visible"`**，5 次探针（3s/12s/25s/35s/45s）全部一致。

```json
{"mediaSession":"none","mediaElements":0,"visibility":"visible"}
```

**结论**：`HideMode::Invisible`（`set_visible(false)`）**不会**触发 Chromium 的后台节流，因为 WebView2 的可见性判断独立于父窗口的 SW_HIDE。设计文档里担心的「隐藏即停播」在本环境下不成立。

**Ruling:** 保持 `HIDE_MODE = HideMode::Invisible`（默认值），`Offscreen` 作为备用分支保留在代码里。

**代价（若错）**：若某些 Windows 版本把 SW_HIDE 传下去，播放会被节流。此时改一行常量即可切到 `Offscreen`。

**遗留**：无法自动验证「播放中隐藏是否停播」——需要登录 Apple Music 并播一首歌。已记录为待人工验证项。

### Task 8: complete (commit 1288a57, tests: `cargo test` → 19 passed)

**实现**：
- `src/app.rs`：`HideMode` 枚举（`Invisible` / `Offscreen`）、`HIDE_MODE` 常量、`hide(&Window)` / `show(&Window)` 函数。`Offscreen` 分支用 `set_skip_taskbar` + `set_outer_position(-32000, -32000)`。
- `src/main.rs`：`CloseRequested` → `app::hide(&window)`（不再退出）；托盘 Show/Hide → `app::show` / `app::hide`。
- 需要 `#[cfg(windows)] use tao::platform::windows::WindowExtWindows;` 才能调 `set_skip_taskbar`。

**待人工验证**：
1. 播歌 → 点关闭 → 歌是否继续放
2. 托盘菜单「显示窗口」→ 窗口是否回来且仍在播放
3. 托盘菜单「退出」→ 进程是否结束、音乐是否停

### Task 9: complete (commit 9853652, tests: `cargo test` → 23 passed)

**实现**：
- `src/webview.rs`：
  - `escape_js_string(s: &str) -> String`：按顺序转义 `\` → `'` → `\n` → `\r`（顺序重要，反斜杠必须最先）
  - `show_toast(webview: &WebView, msg: &str)`：调 `window.__shell_toast('{escaped}')`
  - `start_url() -> String`：读 `AMRS_START_URL` 环境变量，默认 `https://music.apple.com/cn`（用于测试断网场景）
  - `with_navigation_handler`：白名单 `music.apple.com` / `idmsa.apple.com` / `authorize.music.apple.com` / `account.apple.com` / `appleid.apple.com` / `about:`
- 4 个新测试：`escapes_single_quote` / `escapes_backslash` / `escapes_newline` / `plain_text_unchanged`（先见 RED 再见 GREEN，严格 TDD）

**Review Focus 4 验证**：用 `AMRS_START_URL=https://this-host-does-not-exist-12345.invalid/` 启动，进程存活、stderr 无错误。WebView2 自己显示错误页，程序不崩溃。

### Ruling 25：单实例用命名互斥体而非文件锁

**Ruling:** 计划写文件锁（`app.lock`），改用 **`CreateMutexW` 命名互斥体**（`Global\\apple-music-rs-single-instance`）。理由：文件锁在进程崩溃后留残留，互斥体随进程结束自动释放。检查 `GetLastError() == ERROR_ALREADY_EXISTS` 判断是否已有实例。

**代价（若错）**：无，实测实例2 立即退出并打印「Apple Music 已在运行。」

**需要的 feature**：`Win32_System_Threading` + `Win32_Security`。

### Task 10: complete (commit 3427222, tag v0.1.0)

**验收数据**：
| 指标 | 目标 | 实测 |
|---|---|---|
| exe 体积 | < 10 MB | **0.55 MB** |
| 代码行数 | < 1500 | **696 行** |
| 测试 | 全过 | **23 passed** |
| data 目录 | — | 12.1 MB |

**各源文件行数**：app.rs 52 / error.rs 31 / inject.rs 106 / ipc.rs 53 / main.rs 98 / paths.rs 45 / tray.rs 55 / webview.rs 118 / window.rs 138

**验证**：截图 `docs/reports/task10-release.png`（1295×809）显示 release 版本——红绿灯可见、内容下移、Apple Music 完整加载、无边框。

**10 个任务全部完成，提交历史**：
```
3427222 feat: single instance lock, build script and readme
9853652 feat: toast helper and navigation allowlist
1288a57 feat: close to tray keeps playback alive
ab2aaca feat: tray icon with show/hide/quit menu
826cf13 feat: window resize via parent hwnd hit test
78e5b6d feat: wire IPC for traffic light window controls
f9fc25d feat: inject traffic lights and drag region
34e504e feat: frameless window hosting Apple Music in WebView2
5ffbfd2 feat: resolve data dir beside exe with writability check
b362cae chore: scaffold rust project with wry and tao
```
## 进度

| 任务 | 状态 | 提交 | 测试 |
|---|---|---|---|
| 环境准备 | 进行中 | — | — |
| Task 1 | ✅ 完成 | b362cae | cargo build 退出码 0 |
| Task 2 | ✅ 完成 | 5ffbfd2 | 3 passed |
| Task 3 | ✅ 完成（登录验证待用户）| 34e504e | 截图验证 |
| Task 4 | ✅ 完成 | f9fc25d | 7 passed + 截图 |
| Task 5 | ✅ 完成（点击待人工验证）| 78e5b6d | 13 passed |
| Task 6 | ✅ 完成 | 826cf13 | 19 passed |
| Task 7 | ✅ 完成（菜单点击待人工）| ab2aaca | 19 passed |
| Task 8 | ✅ 完成（播放待人工）| 1288a57 | 19 passed |
| Task 9 | ✅ 完成 | 9853652 | 23 passed |
| Task 10 | ✅ 完成 | 3427222 | 0.55MB/696行/23测试 |

---

## 代码审查后的修复（2026-12-12 下午）

reviewer 子代理做了整分支审查，报出 13 条 Important。全部已修，32 个测试通过，零警告。

### Ruling 26：Ruling 15 的根因判断是错的，定时器方案已删除

**审查者的判断正确，我的根因分析错了。** 我之前认为 `AddScriptToExecuteOnDocumentCreated` 是异步的、`Navigate` 先跑导致错过首次文档。实测证明不是。

探针证据（`docs/reports/probe-docel.log`）：
```
[probe] [{"t":"init","hasDocEl":false,"hasBody":false,"ready":"loading","url":"https://music.apple.com/cn/new"}]
```

**真正原因**：脚本确实执行了，但执行时 `document.documentElement` 是 **null**（`hasDocEl: false`，`readyState: "loading"`），`appendChild` 抛异常，整个脚本静默失败。wry 的 `wait_for_async_operation` 内部 `wait_with_pump` 是同步泵消息循环等待的，注册确实在 `Navigate` 之前完成。

**修法**：把注入体包进 `DOMContentLoaded`（`document.readyState === 'loading'` 时挂监听，否则直接执行），并对 `document.documentElement` 做空值防御。

**连带删除**：整个 `INJECT_SCHEDULE_SECS = [3, 12, 25]` 定时器和 `ControlFlow::WaitUntil(200ms)` 轮询全部删掉。改用 `with_on_page_load_handler(PageLoadEvent::Finished)` 发 `UserEvent::Inject` 回主线程注入。事件循环回到 `ControlFlow::Wait`，空闲时不再每 200ms 唤醒。

**收益**：①25 秒后的导航（登录跳转、Apple 改版）不再丢失注入；②首次渲染到注入之间的 3 秒视觉跳动消失；③CPU 空闲时不再被轮询唤醒。

### 其他 Important 修复

| 问题 | 修法 |
|---|---|
| 红点直接退出进程（与 Q26 冲突）| `WindowCmd::Close => app::hide(&window)`，退出只留托盘菜单 |
| 导航白名单前缀匹配可被 `music.apple.com.evil.com` 绕过 | `url::Url::parse` 后精确比较 `host_str()`，加 `rejects_lookalike_hosts` 测试 |
| IPC 无来源校验（wry 在 Windows 注入所有 subframe）| `is_trusted_ipc_origin(&req.uri().to_string())` 校验 |
| `WebView2RuntimeMissing` 是死代码 | 加 `error::webview2_runtime_version()` 查注册表 `EdgeUpdate\Clients\{F3017226-...}\pv`，`main` 里先检查 |
| 所有错误只 `eprintln!`，双击启动看不到 | 加 `error::show_error_dialog()` 用 `MessageBoxW` |
| release 版 PE `subsystem = 3`，带黑控制台 | 加 `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]` |
| `opacity:0` 的红绿灯仍吃点击，误触退出 | 加 `visibility: hidden; pointer-events: none`，`.visible` 时恢复 |
| 淡入热区 160×60 与按钮实际区域不符 | 热区按 `CONTROLS_LEFT + 3*BUTTON_SIZE + 2*BUTTON_GAP + 8` 算 |
| 子类化无条件 `return HTCLIENT`，抹掉原生命中 | 先调 `DefSubclassProc`，只在结果是 `HTCLIENT` 时改写 |
| `SetWindowSubclass` 返回值未检查 | 检查并在失败时 `eprintln!` |
| 托盘左键无响应（核心交互缺失）| 加 `TrayIconEvent::set_event_handler` + `TrayCmd::Toggle` |
| mutex 创建失败被当成「已在运行」| 返回 `Result<Option<isize>, AppError>`，区分三种情况 |
| 最小化后托盘 Show 无法恢复 | `app::show` 里先 `set_minimized(false)` |

### 新增测试（从 23 → 32）

- `script_waits_for_dom_ready`：钉住 `DOMContentLoaded` 和 `if (!root) return;`
- `hidden_controls_do_not_catch_clicks`：钉住 `pointer-events: none` / `visibility: hidden`
- `no_placeholder_left`：占位符必须全部替换
- `rejects_lookalike_hosts`：`music.apple.com.evil.com` 必须被拒
- `rejects_non_https`、`allows_about_blank`、`rejects_untrusted_ipc_origin`
- `escapes_line_separators`：U+2028/U+2029

### 结构调整

注入脚本从 Rust 的 `format!` 字符串拆成 `src/shell.js` + `src/shell.css`，用 `include_str!` 内嵌 + 占位符替换。好处：JS/CSS 有语法高亮、可被 `node --check` 验证、Rust 侧不再被反引号困扰。

### 最终数据

| 指标 | 值 |
|---|---|
| 测试 | 32 passed |
| 警告 | 0 |
| release exe | 0.72 MB |
| 代码行数 | 966（含 shell.js/css）|

### 仍未验证（需人工）

1. 播歌时点关闭，歌是否继续放（Ruling 24 证据不足，当时没在播歌）
2. 登录态关闭重开是否保留
3. 托盘左键切换、右键菜单三项
4. 媒体键（SMTC）
5. 真实点击红绿灯的三个按钮