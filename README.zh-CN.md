# apple-music-rs

[![CI](https://github.com/forthehorde2333/apple-music-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/forthehorde2333/apple-music-rs/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/forthehorde2333/apple-music-rs)](https://github.com/forthehorde2333/apple-music-rs/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)

[English](README.md) | **简体中文**

用 Rust + [wry](https://github.com/tauri-apps/wry) + WebView2 做的 Apple Music 桌面壳。

界面 100% 是 `music.apple.com` 网页版，Rust 只负责窗口、托盘和系统集成。

> 一个 0.75 MB 的 exe，无边框窗口，托盘常驻，关窗口歌继续放。

> [!WARNING]
> **Windows 首次运行会弹 SmartScreen 提示**
>
> 双击 exe 可能看到「Windows 已保护你的电脑 / 未知发布者」。这不是病毒，是因为本项目没有购买代码签名证书。
>
> **点「更多信息」→「仍要运行」即可**，之后同一版本不再提示。
>
> 两个更稳妥的办法：
> - **从源码构建**（见下方「构建」），本机编译的 exe 不带下载标记，不会弹框
> - **校验 SHA256**（每个 Release 都附了校验值）
>
> 为什么没有签名：见 [首次启动说明](docs/首次启动-SmartScreen说明.md)。简单说，签名只是把「未知发布者」变成「某某公司」，那道蓝框照样弹——除非等用户量攒够信誉。

## 为什么会有这个项目

官方的 Apple Music 桌面版只有 macOS 有。Windows 上通常的做法是套 Electron，代价是 367 MB 的运行时（还要处理 Widevine DRM 的 VMP 签名）。

WebView2 自带微软签名的 Widevine CDM，所以这条路可以省掉整个运行时——磁盘占用从 367 MB 降到 0，exe 本身 0.75 MB。

实测数据（同一页面 `music.apple.com/cn/new`）：

| 指标 | Electron (castLabs 44) | 本项目 (WebView2) |
|---|---|---|
| 运行时磁盘 | 367 MB | **0**（系统自带）|
| exe | — | **0.75 MB** |
| 内存（私有）| 591 MB | 591 MB |

**内存不是本项目的卖点**。拆解过：其中 444 MB 是 Apple Music 页面本身，147 MB 是 Chromium 内核固定开销，外壳自身只占 37 MB，没有可压缩空间。换任何 Chromium 内核都躲不掉。

## 功能

- **无边框窗口**，右上角三个 Windows 11 风格按钮（最小化 / 最大化 / 关闭，46×32px），顶部 32px 是标题栏兼拖动区，四边可缩放
- **托盘常驻**，关窗口缩到托盘，歌继续放。托盘菜单：显示窗口 / 隐藏到托盘 / 刷新页面 / 退出
- **最大化图标同步**（□ ↔ ❐），双击标题栏、Win+↑ 都能正确切换
- **Widevine DRM 可用**，能完整播放全曲（依赖系统 WebView2 运行时）
- **绿色版**，登录态存在 exe 同级的 `data\` 目录
- **单实例**，命名互斥体防重复启动

**不做的事**：不重画 Apple 的界面，不驱动 Apple 的 DOM，不做播放器功能。Apple Music 网页版有什么就是什么。

## 下载与校验

两条路，任选：

| 方式 | 适合 | SmartScreen |
|---|---|---|
| 下载 Release 里的 exe | 只想用 | 会弹一次，点「更多信息」→「仍要运行」|
| 从源码构建 | 在意安全、有 Rust 环境 | **不弹**（本机编译不带下载标记）|

### 校验 SHA256

每个 Release 都附 `SHA256SUMS.txt`。下载后校验：

```powershell
Get-FileHash .\apple-music-rs.exe -Algorithm SHA256
# 对比 Release 页面里的值
```

或用 certutil：

```cmd
certutil -hashfile apple-music-rs.exe SHA256
```

### 解除单个文件的拦截

如果不想每次都点「仍要运行」，可以手动去掉文件的下载标记：

```powershell
Unblock-File .\apple-music-rs.exe
```

或者：右键文件 → 属性 → 底部勾选「解除锁定」→ 确定。

## 构建

**建议从源码构建**，这样产物是本机生成的，不会带下载标记，被 SmartScreen 拦截的概率最低。

前置：

- Rust 1.85+（`x86_64-pc-windows-msvc` 工具链）
- Visual Studio Build Tools 2022，含「使用 C++ 的桌面开发」工作负载
- Windows SDK 10.0.26100 或更新

```powershell
git clone https://github.com/forthehorde2333/apple-music-rs.git
cd apple-music-rs
.\build.ps1
```

产物：

```
dist\
  apple-music-rs.exe        ← 主程序
  Start Apple Music.cmd     ← 启动器（见下方「为什么有个 .cmd」）
  data\                      ← 首次运行后自动生成，存登录态
```

开发时直接 `cargo run`。

> `cargo build --release` 只更新 `target\release`，不会更新 `dist`。要更新 `dist` 必须跑 `build.ps1`。

### 为什么有个 .cmd 启动器

Windows 的 SmartScreen 只检查**被直接双击执行的可执行文件**：

- 双击 `apple-music-rs.exe` → 触发 SmartScreen 拦截
- 双击 `Start Apple Music.cmd` → 检查的是脚本（不受此限制），由它拉起 exe，**不会触发拦截**

所以用 `Start Apple Music.cmd` 启动最省事。想用 exe 直启也行，见下一节。

## 数据目录

登录态和缓存存在 exe 同级的 `data\`：

```
apple-music-rs.exe
data\          ← WebView2 用户数据（cookie、缓存、Local Storage）
```

**限制**：这个目录**不能跨机器搬**。WebView2 的 cookie 用 Windows DPAPI 用户级密钥加密，换机器或换 Windows 用户就解不开，需要重新登录。同机换目录（D 盘搬 E 盘）没问题。

## 已知限制

1. **单实例**：第二次启动会静默退出，不会激活已有窗口。
2. **任务栏媒体浮层的应用名**显示成「Microsoft Edge WebView2」而不是「Apple Music」。WebView2 的固定行为，改不了。
3. **Widevine 依赖系统 WebView2 运行时**。运行时更新可能影响 DRM，出问题先按下面排查。
4. **导航白名单**：只允许 Apple 域名（`music.apple.com` / `idmsa.apple.com` / `authorize.music.apple.com` / `account.apple.com` / `appleid.apple.com`），按解析后的 host 精确匹配。点外部链接会被拦下，不跳浏览器。
5. **右键标题栏会弹 Windows 系统菜单**。WebView2 `app-region` 的固定行为，微软至今未提供关闭开关（[WebView2Feedback#3565](https://github.com/MicrosoftEdge/WebView2Feedback/issues/3565)）。
6. **Aero Snap 未验证**。拖到屏幕顶边是否自动最大化没有实测确认。

## Widevine 排查

放歌没声音或报 DRM 错误时，按顺序查：

1. **WebView2 运行时版本**（需要 123+）
   ```powershell
   (Get-Item "C:\Program Files (x86)\Microsoft\EdgeWebView\Application\*\msedgewebview2.exe").VersionInfo.FileVersion
   ```
2. **Widevine CDM 是否存在**
   ```powershell
   Test-Path "C:\Program Files (x86)\Microsoft\EdgeWebView\Application\<版本>\WidevineCdm\_platform_specific\win_x64\widevinecdm.dll"
   ```
3. **只有 `SW_SECURE_CRYPTO` 可用**，`HW_SECURE_CRYPTO` 不支持（本机实测）。
4. **账号区域**。国内 IP 会被重定向到 `/cn`，美区订阅在 cn 页只给 30 秒试听——这是区域问题不是 DRM 问题。

## 架构

```
src/
  main.rs      入口、事件循环、单实例锁、注入调度、最大化图标同步
  app.rs       UserEvent / WindowCmd / TrayCmd / HideMode / hide / show
  window.rs    无边框窗口创建、缩放边缘命中（父窗口子类化）、图标
  webview.rs   WebView2 创建、IPC 注册、导航白名单、toast、最大化状态注入
  inject.rs    注入脚本组装（读 shell.js / shell.css，替换占位符）
  shell.js     注入的 JS（标题栏、SVG 按钮、toast、最大化图标钩子）
  shell.css    注入的 CSS（浮层标题栏、按钮样式）
  ipc.rs       IPC 消息解析（JSON → IpcCommand）
  tray.rs      托盘图标与菜单
  paths.rs     exe 目录、data 目录、可写性检查
  error.rs     AppError 与中文文案
```

约 1150 行（含注入的 JS/CSS）。

### 几个踩过的坑（改代码前值得读）

**注入脚本必须等 DOM 就绪**。`AddScriptToExecuteOnDocumentCreated` 在文档创建瞬间执行，此时 `document.documentElement` 还是 `null`，直接 `appendChild` 会抛异常、整个脚本静默失败。所以 `shell.js` 的全部 DOM 操作包在 `DOMContentLoaded` 里。

**CSS 必须用反引号模板字符串包裹**。`shell.js` 里是 `` style.textContent = `__CSS__` ``，不是单引号。用单引号时，CSS 里的多行注释会让字符串字面量出现裸换行，JS 语法错误、注入静默失败，而且没有任何编译期报错。

**标题栏是浮层，不占布局**。Apple 的 `.scrollable-page` 用 `100vh` 算高度，`vh` 永远等于整个视口，不受父容器 padding/border/absolute 影响。任何让标题栏「占位」的做法都会让内容底部溢出 32px。正确做法是让 Apple 页面铺满视口，标题栏 `position:fixed` 浮在上面。

**拖动靠 `app-region: drag`**。wry 默认开启 `IsNonClientRegionSupportEnabled`，加 CSS 即可，不需要 Rust 代码。注意 WebView2 152+ 会把该属性继承给子元素，标题栏内所有子元素要显式 `app-region: no-drag`。

**缩放靠父窗口子类化**。tao 的 `WM_NCHITTEST` 被 WebView2 子窗口挡住，所以在父窗口 `SetWindowSubclass` 补一层，命中边缘时返回 `HTLEFT` 等。

**任务栏图标要单独设**。tao 的 `with_window_icon` 只设 `ICON_SMALL`，任务栏用 `ICON_BIG`，必须额外调 `WindowExtWindows::set_taskbar_icon`。

**注入要在主 frame 才做**。wry 在 Windows 上把脚本注入所有 subframe，所以 `shell.js` 开头有 `if (window.top !== window.self) return;`，否则每个 iframe 都会画一套重复按钮。

**压扁规则只作用主站**。登录页（`idmsa.apple.com`）是传统滚动页面，全局 `overflow:hidden` 会让登录表单无法滚动。所以只在 `location.host === 'music.apple.com'` 时启用。

## 贡献

欢迎 issue 和 PR。改代码前建议先读上面「踩过的坑」，能省不少时间。

改完跑一下：

```powershell
cargo test
cargo build --release
```

## 文档

- [设计文档](docs/superpowers/specs/2026-12-11-apple-music-rs-design.md)：为什么是壳、为什么用 WebView2、Widevine 调研
- [顶部栏改造设计](docs/superpowers/specs/2026-12-13-titlebar-windows-style-design.md)：Windows 风格按钮与底部裁剪
- [资源占用实测](docs/reports/20261211-资源占用实测.md)：Electron vs WebView2 的完整数据
- [首次启动说明](docs/首次启动-SmartScreen说明.md)：SmartScreen 拦截处理

## 许可证

[MIT](LICENSE)

Apple、Apple Music 及相关商标归 Apple Inc. 所有。本项目与 Apple Inc. 无关联，未获其授权或认可。