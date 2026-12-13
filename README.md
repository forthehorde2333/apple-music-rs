# apple-music-rs

用 Rust + wry + WebView2 做的 Apple Music 桌面壳。界面 100% 是 music.apple.com 网页版，Rust 只负责窗口、托盘和系统集成。

## 它是什么

一个无边框窗口，里面是 Apple Music 网页版。右上角有三个 Windows 11 风格的窗口按钮（最小化 / 最大化 / 关闭，46×32px 常显），顶部 32px 是标题栏兼拖动区，四边可缩放。关窗口缩到系统托盘，歌继续放。

**不做的事**：不重画 Apple 的界面，不驱动 Apple 的 DOM，不做播放器功能。Apple Music 网页版有什么就是什么。

## 构建

前置：

- Rust 1.100+（`x86_64-pc-windows-msvc` 工具链）
- Visual Studio Build Tools 2022，含「使用 C++ 的桌面开发」工作负载
- Windows SDK 10.0.26100 或更新

```powershell
.\build.ps1
```

产物在 `dist\apple-music-rs.exe`。桌面快捷方式也指向这个文件。

**注意**：`cargo build --release` 只更新 `target\release`，不会更新 `dist`。要更新桌面启动的版本，必须跑 `build.ps1`（它会构建并拷贝到 `dist`）。

## 首次启动被 SmartScreen 拦截

这个 exe 没有数字签名，Windows 第一次可能会弹「Windows 已保护你的电脑」。点 **仍要运行** 即可，之后不会再提示。详见 [首次启动说明](docs/首次启动-SmartScreen说明.md)。

开发时：`cargo run`。

## 数据目录

登录态和缓存存在 **exe 同级的 `data\`** 目录。

```
apple-music-rs.exe
data\          ← WebView2 的用户数据（cookie、缓存、Local Storage）
```

**限制**：这个目录**不能跨机器搬**。Chromium 系（含 WebView2）的 cookie 用 Windows DPAPI 用户级密钥加密，换机器或换 Windows 用户就解不开，需要重新登录。同机换目录（D 盘搬 E 盘）没问题。

## 已知限制

1. **单实例**：第二次启动会静默退出，**不会**激活已有窗口。要做窗口激活需要 `FindWindowW` + `SetForegroundWindow`，当前没做。
2. **任务栏媒体浮层的应用名**显示成「Microsoft Edge WebView2」而不是「Apple Music」。这是 WebView2 的固定行为，改不了。
3. **Widevine 依赖系统 WebView2 运行时**。运行时更新可能影响 DRM，出问题先检查运行时版本。
4. **导航白名单**：只允许 Apple 域名（`music.apple.com` / `idmsa.apple.com` / `authorize.music.apple.com` / `account.apple.com` / `appleid.apple.com`），按解析后的 host **精确匹配**，防 `music.apple.com.evil.com` 这类前缀绕过。点开外部链接会被拦下（不跳浏览器）。
5. **IPC 来源校验**：wry 在 Windows 上把注入脚本作用于所有 subframe，所以 IPC 消息会校验来源 host 是否属于 Apple 主域。
6. **右键标题栏会弹 Windows 系统菜单**（还原/移动/大小/最小化/最大化/关闭）。这是 WebView2 `app-region` 的固定行为，微软至今未提供关闭开关（`WebView2Feedback#3565`）。

## Widevine 排查顺序

如果放歌没声音或报 DRM 错误：

1. **确认 WebView2 运行时版本**
   ```powershell
   (Get-Item "C:\Program Files (x86)\Microsoft\EdgeWebView\Application\*\msedgewebview2.exe").VersionInfo.FileVersion
   ```
2. **确认 Widevine CDM 还在**
   ```powershell
   Test-Path "C:\Program Files (x86)\Microsoft\EdgeWebView\Application\<版本>\WidevineCdm\_platform_specific\win_x64\widevinecdm.dll"
   ```
3. **确认是 SW_SECURE_CRYPTO 而不是 HW**。本机实测 `HW_SECURE_CRYPTO` 不支持，`SW_SECURE_CRYPTO` 支持。
4. **确认账号区域**。国内 IP 会被重定向到 `/cn`，美区订阅在 cn 页只给 30 秒试听——这是区域问题不是 DRM 问题。

## 架构

```
src/
  main.rs      入口、事件循环、单实例锁、注入调度
  app.rs       UserEvent / WindowCmd / TrayCmd / HideMode / hide / show
  window.rs    无边框窗口创建、缩放边缘命中（父窗口子类化）
  webview.rs   WebView2 创建、IPC 注册、导航白名单、toast、DOM 探针
  inject.rs    注入脚本组装（读 shell.js / shell.css，替换占位符）
  shell.js     注入的 JS（标题栏、SVG 按钮、toast、最大化图标钩子）
  shell.css    注入的 CSS（标题栏、按钮、底部裁剪修正）
  ipc.rs       IPC 消息解析（JSON → IpcCommand）
  tray.rs      托盘图标与菜单
  paths.rs     exe 目录、data 目录、可写性检查
  error.rs     AppError 与中文文案
```

### 关键实现细节

**注入脚本必须等 DOM 就绪**。`AddScriptToExecuteOnDocumentCreated` 在**文档创建瞬间**执行，此时 `document.documentElement` 还是 `null`（实测 `hasDocEl:false`、`readyState:"loading"`），直接 `appendChild` 会抛异常、整个脚本静默失败。所以 `shell.js` 的全部 DOM 操作包在 `DOMContentLoaded` 里，并对 `documentElement` 做空值防御。

注入时机由 `with_on_page_load_handler(PageLoadEvent::Finished)` 驱动：每次导航加载完成发一个 `UserEvent::Inject` 回事件循环，主线程再 `evaluate_script`。脚本幂等，重复注入无副作用。这样登录跳转、Apple 改版跳转后的整页导航也能覆盖到。

**缩放靠父窗口子类化**。tao 的 `WM_NCHITTEST` 处理被 WebView2 子窗口挡住，所以在父窗口 `SetWindowSubclass` 补一层，命中边缘时返回 `HTLEFT` 等。

**拖动靠 `app-region: drag`**。wry 默认开启 `IsNonClientRegionSupportEnabled`，注入的顶部拖动区加 `app-region: drag` 即可，不需要任何 Rust 代码。注意 WebView2 152+ 会把该属性继承给子元素，所以标题栏内所有子元素要显式 `app-region: no-drag`。

**底部 32px 裁剪的修法**。`html` 上加 padding 不管用——Apple 的 `.body-container` / `.app-container` 用 `min-height: 100%` 而不是 `height: 100%`，百分比 `min-height` 解析成父元素的 content box 高度，任何「让父元素留出空间」的做法都被忽略。必须直接压子容器：`min-height: 0 !important; height: 100% !important`。

**CSS 必须用模板字符串包裹**。`shell.js` 里 `style.textContent = `__CSS__``（反引号，不是单引号）。用单引号时，CSS 里的多行注释会让字符串字面量出现裸换行，JS 语法错误、整个注入静默失败，而且没有任何编译期报错。

**任务栏图标要单独设**。tao 的 `with_window_icon` 只设 `ICON_SMALL`，任务栏用 `ICON_BIG`，必须额外调 `WindowExtWindows::set_taskbar_icon`。exe 图标由 `build.rs` + `embed-resource` 从 `assets/app.ico` 嵌入。

## 文档

- 设计文档：`docs/superpowers/specs/2026-12-11-apple-music-rs-design.md`
- 实现计划：`docs/superpowers/plans/2026-12-11-apple-music-rs-implementation.md`
- 调研笔记：`docs/research/`
- 实测报告：`docs/reports/`