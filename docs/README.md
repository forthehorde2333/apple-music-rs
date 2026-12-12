# apple-music-rs 文档

一个极简的 Apple Music 桌面客户端：Rust + wry + WebView2，界面 100% 是 Apple Music 网页版。

## 这是什么

不是播放器实现，是一个**壳**。应用启动后打开 `music.apple.com`，音频解码、DRM、界面全部由 Apple 的网页负责。
本仓库只负责窗口、托盘，以及让 WebView2 的 Widevine 正常工作。

## 为什么不用 Electron

前身 `apple-music-desktop` 用 Electron 44 + castLabs 签名版运行时（367MB）才拿到 Widevine。
WebView2 运行时自带微软签名的 Widevine CDM，实测 `SW_SECURE_CRYPTO` 可用，不需要 VMP 签名，也不需要自建 CEF。
详见 `research/20261211-rust重写可行性.md`。

## 现状（2026-12-12）

10 个任务全部完成，tag `v0.1.0`。

| 指标 | 目标 | 实测 |
|---|---|---|
| exe 体积 | < 10 MB | **0.55 MB** |
| 代码行数 | < 1500 | **667 行** |
| 单元测试 | 全过 | **23 passed** |
| 编译警告 | 0 | **0** |

## 文档结构

| 目录 | 内容 |
|---|---|
| `superpowers/specs/` | 设计文档（552 行，含 29 条锁定决策）|
| `superpowers/plans/` | 实现计划（10 个任务，74 个 checkbox 步骤）|
| `research/` | 调研笔记（WebView2 DRM 可行性、wry 生态）|
| `reports/` | 实测报告（资源占用、各任务验证截图）|
| `adr/` | 架构决策记录（骨架，未填）|

## 关键实测数据

- **Widevine**：WebView2 自带微软签名 CDM，`SW_SECURE_CRYPTO` 可用，`HW_SECURE_CRYPTO` 不支持
- **内存**：Apple Music 页面本身占 444 MB，Chromium 空壳 147 MB，**外壳自身仅 37 MB**
- **磁盘**：367 MB（Electron 运行时）→ 0（用系统 WebView2）
- **exe**：0.55 MB

## 踩过的坑（详见实现计划与 ledger）

1. `with_initialization_script` 对远程 URL 无效（异步注册 vs 同步导航的竞态），改用定时器注入
2. tao 内置缩放被 WebView2 子窗口挡住，改用父窗口 `SetWindowSubclass`
3. 拖动区不能加 `pointer-events: none`，会破坏 `app-region: drag`
4. Windows 上 `tray-icon` 的 `from_path` 不认 PNG，必须用 `from_rgba`
5. 截图必须 DPI 感知（本机 1.5 倍缩放）
6. VS Build Tools 的 `--quiet` 必须一开始就以管理员权限运行
