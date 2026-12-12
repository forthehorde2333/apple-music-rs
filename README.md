# apple-music-rs

用 Rust + wry + WebView2 做的 Apple Music 桌面壳。界面 100% 是 music.apple.com 网页版，Rust 只负责窗口、托盘和系统集成。

## 它是什么

一个无边框窗口，里面是 Apple Music 网页版。左上角有三个 macOS 风格的红绿灯按钮（鼠标移过去才淡入），顶部 40px 可拖动，四边可缩放。关窗口缩到系统托盘，歌继续放。

**不做的事**：不重画 Apple 的界面，不驱动 Apple 的 DOM，不做播放器功能。Apple Music 网页版有什么就是什么。

## 构建

前置：

- Rust 1.100+（`x86_64-pc-windows-msvc` 工具链）
- Visual Studio Build Tools 2022，含「使用 C++ 的桌面开发」工作负载
- Windows SDK 10.0.26100 或更新

```powershell
.\build.ps1
```

产物在 `dist\apple-music-rs.exe`。

开发时：`cargo run`。

## 数据目录

登录态和缓存存在 **exe 同级的 `data\`** 目录。

```
apple-music-rs.exe
data\          ← WebView2 的用户数据（cookie、缓存、Local Storage）
```

**限制**：这个目录**不能跨机器搬**。Chromium 系（含 WebView2）的 cookie 用 Windows DPAPI 用户级密钥加密，换机器或换 Windows 用户就解不开，需要重新登录。同机换目录（D 盘搬 E 盘）没问题。

## 已知限制

1. **单实例**：第二次启动会直接退出，**不会**激活已有窗口。要做窗口激活需要 `FindWindowW` + `SetForegroundWindow`，当前没做。
2. **任务栏媒体浮层的应用名**显示成「Microsoft Edge WebView2」而不是「Apple Music」。这是 WebView2 的固定行为，改不了。
3. **Widevine 依赖系统 WebView2 运行时**。运行时更新可能影响 DRM，出问题先检查运行时版本。
4. **导航白名单**：只允许 Apple 域名。点开外部链接会被拦下（不跳浏览器）。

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
  inject.rs    注入的 CSS + JS（红绿灯、拖动区、提示条）
  ipc.rs       IPC 消息解析（JSON → IpcCommand）
  tray.rs      托盘图标与菜单
  paths.rs     exe 目录、data 目录、可写性检查
  error.rs     AppError 与中文文案
```

### 关键实现细节

**注入不用 `with_initialization_script`**。wry 0.58.2 里它对远程 URL 无效（内部是异步注册 `AddScriptToExecuteOnDocumentCreated`，同步 `Navigate` 先跑了）。改成事件循环定时器在 3s / 12s / 25s 主动 `evaluate_script`。

**缩放靠父窗口子类化**。tao 的 `WM_NCHITTEST` 处理被 WebView2 子窗口挡住，所以在父窗口 `SetWindowSubclass` 补一层，命中边缘时返回 `HTLEFT` 等。

**拖动靠 `app-region: drag`**。wry 默认开启 `IsNonClientRegionSupportEnabled`，注入的顶部拖动区加 `app-region: drag` 即可，不需要任何 Rust 代码。

## 文档

- 设计文档：`docs/superpowers/specs/2026-12-11-apple-music-rs-design.md`
- 实现计划：`docs/superpowers/plans/2026-12-11-apple-music-rs-implementation.md`
- 调研笔记：`docs/research/`
- 实测报告：`docs/reports/`
