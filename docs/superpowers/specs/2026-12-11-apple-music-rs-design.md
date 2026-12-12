# apple-music-rs 设计文档

日期：2026-12-11
状态：已批准（2026-12-11）

---

## 意图与动机

用 Rust 重写 `apple-music-desktop`（Electron 44 + React 19，2713 行 TS/TSX）。

用户的四项动机，按他自己的表述：重新开始 / 学 Rust、旧项目改不动了、视觉不达标、省资源。

但在讨论过程中，项目的形态发生了一次**根本性收缩**，这一点必须先说清楚：

> 最初设想是「用 Rust 重写一个 Apple Music 客户端」，包含自绘的侧栏、顶栏、播放条。
> 最终确定的是「一个 Rust 写的窗口壳，界面 100% 是 Apple Music 网页版，没有一行自绘业务界面」。

这个收缩不是妥协，是用户在看到事实之后主动做的选择。促成它的事实有三条：

1. **WebView2 自带 Widevine**。实测 `com.widevine.alpha` 在 `SW_SECURE_CRYPTO` 级别可用，微软自己完成了 VMP 签名。旧项目为此付出的是：367MB 的 castLabs 签名运行时、1400 天到期的证书、每次升级都要重签。这些成本全部消失。
2. **驱动 Apple DOM 是死路**。旧项目试过三次，Apple 一改版就静默失效，最后一次提交 `d215102`。任何「把 Apple 的数据抠出来自己画」的方案都继承这个风险。
3. **Apple Music 网页版本身已经很好**。侧栏、播放条、歌词、资料库都是 Apple 做的，跟着 Apple 升级，不用维护。

于是「视觉不达标」这个动机的处置方式是：**放弃自绘，视觉交给 Apple**。
用户明确选择了这一条（Q17 选 A）。这意味着旧项目里 `PlayerBar.tsx`、`Sidebar`、`TopBar` 这些自绘组件，在新项目里**没有对应物**，代码全部作废。

但**测量结果保留**（Q10）：`tokens.css` 的 5371 字节设计真值、`scripts/probe-site.cjs` 等探测脚本、`AGENTS.md` 里已证伪的结论（真毛玻璃 6 配置全灭、按内容哈希点 DOM 试过三次失败等），全部留下。新项目不写业务界面，但这些是判断依据 —— 尤其是「别再试 X」这类结论，能省下重复踩坑的时间。

### 为什么这件事值得做

收缩之后剩下的东西，恰好是旧项目里最难做对、也最不可替代的部分：

- 一个无边框、不像网页套壳的窗口
- 托盘常驻、关窗口不停歌
- 系统媒体键可用
- 任务栏媒体浮层显示歌名封面
- 绿色版、登录态跟着文件夹走
- 冷启动快、安装包几 MB

这些是 Electron 也能做、但做得笨重的事。用 Rust 做，包体积和启动速度是实打实的收益，而且代码量小到一个人能全部读懂。

---

## 目标

1. 双击 exe 后，在 1 秒内看到一个无边框窗口，里面是 `music.apple.com` 且已登录。
2. 能完整播放一首受 DRM 保护的歌（不是 30 秒试听）。
3. 关窗口缩到托盘，歌继续放；点托盘图标恢复窗口。（若实测隐藏会停播，改为「移出屏幕」保活，见「托盘隐藏的播放风险」）
4. 键盘媒体键（播放/暂停、上一首、下一首）生效。
5. 任务栏媒体浮层显示当前歌名与封面。
6. 整个应用目录（exe + data）可以整个文件夹拷走。**同机换目录（换盘、换路径）登录态保留；换机器或换 Windows 用户需重新登录**（见下方「登录态不能跨机」）。
7. **磁盘占用从 367 MB 降到 10 MB 以内**（实测 Electron 运行时 367 MB，WebView2 用系统自带，为 0）。

8. 代码总量控制在 1500 行 Rust 以内，一个人能通读。

> **内存不是目标。** 实测拆解：Apple Music 页面本身占约 444 MB，Chromium 空壳固定开销约 147 MB（GPU 进程 76 MB），**外壳自身仅 37 MB 私有内存**。换任何 Chromium 内核都躲不掉前两项，第三项已无可压缩空间。详见 `docs/reports/20261211-资源占用实测.md`。

## 非目标

- **不做自绘业务界面**。没有侧栏、没有播放条、没有歌词面板。Apple 给什么就是什么。
- **不读 Apple 的 DOM 内容**。不查询 Apple 的元素、不依赖 Apple 的类名、不按文字点击、不读取页面数据、不从页面里抠歌名或进度。
- **允许注入自有元素与样式**（Q35 授权）：注入我们自己的 DOM（红绿灯按钮、错误提示条、顶部拖动区）和 CSS，并建立一条 IPC 通道。**边界是「只加自己的东西，不碰 Apple 的东西」** —— 不查询、不修改、不依赖 Apple 的任何节点。
  这条边界的历史依据：旧项目试过三次「按内容哈希类名和 label 文字点击 Apple 的 DOM」，Apple 一改版就静默失效（提交 `d215102`）。注入自有元素不继承这个风险，因为不依赖 Apple 的任何结构。
- **不做悬浮条**。旧项目那个悬浮条在新项目里砍掉（Q12）。
- **不做多账号 / 多区域切换**。一个登录态，一个区域。
- **不做离线缓存**。Widevine CDM 的 `x-cdm-persistent-license-support = false`，技术上不支持。
- **不做自动更新**。绿色版，手动替换。
- **不做开机自启**。

## 反目标（技术上能跑但算失败）

- 做出来一眼能看出是「网页套了个壳」。判定：系统标题栏、能看到地址栏痕迹、窗口边框是 Windows 默认的。
- 播放失败但没报错。判定：DRM 出问题时必须有人能看懂的提示，不能黑着窗口。
- 关窗口就退出。判定：这不是播放器，是浏览器。
- 代码量超过 3000 行。判定：说明又开始自绘了。

---

## 约束

### 环境

- 本机 Windows 11（NT 10.0.26300.0），AMD64。
- WebView2 Runtime 158.0.4370.61 已装（系统 Evergreen）。
- **Rust 工具链未安装**：`cargo` / `rustc` / `rustup` 全部 NOT FOUND。
- **C/C++ 编译工具链未安装**（已核实）：`vswhere.exe` 不存在、`link.exe` NOT FOUND、`C:\Program Files (x86)\Windows Kits\10\Lib` 不存在、`gcc` NOT FOUND。**装完 rustup 也编不了 wry**。
- C 盘可用 180 GB / 475 GB。
- GitHub 直连约 40KB/s，`static.rust-lang.org` 大概率超时。
- 已装：node v26.14.0、pnpm 12.5.1、dotnet SDK 7.0.306。

### 技术

- 必须走 **WebView2 Evergreen**，不能自带 Fixed Version（`WebView2Feedback#4632` 确证 Fixed 模式下 PlayReady 失效，Widevine 无记录，不冒这个险）。
- 必须走 **Widevine**，不是 FairPlay。Apple Music 前端是多 key-system 架构，Windows 分支选 `com.widevine.alpha`。
- 不能自建 CEF 或替换浏览器内核。WebView2 的 Widevine 可用，前提是它由微软签名；换内核这条路会直接断掉。

---

## 方案取舍

### 方案一：Rust 壳 + 自建 castLabs CEF（用户最初选的 B）

用 `tauri-apps/cef-rs` 绑定 CEF，把 castLabs 签名的 Widevine CDM 塞进去。

**否决。** castLabs EVS 原文只覆盖「official releases of Electron for Content Security」，自建 CEF 需要商业 3PL 认证，要签合同付费，周期以月计，个人开发者资格未知。而且 `cef-rs` 是 unsafe C++ 绑定，DRM 调试会极其痛苦。

### 方案二：Tauri 2.x + React（用户一度倾向）

Tauri 主进程 Rust，前端 React，自绘界面。

**否决。** 在 Q17 定下「纯壳」之后，React 前端没有存在的理由 —— 没有自绘界面，就没有组件要写。留着 React 只是多一层构建链和一个 node_modules。

### 方案三：Rust + wry，纯壳（**采纳**）

直接用 `wry`（tauri-apps/wry）创建 WebView2 窗口，不用 Tauri 框架。

**采纳理由**：

- wry 是 Tauri 的底层 WebView 抽象，可以脱离 Tauri 单独用。
- 没有前端构建链，`cargo build` 一步到位。
- EME 完全在 WebView2 内部完成，Rust 侧不参与，所以 wry 不需要为 DRM 做任何事 —— 这是「没有 DRM issue」的正面原因，不是隐患。
- `tauri-apps/tauri#7400` 维护者原话：*"On windows it should work, and also use widevine."*

**代价**：Tauri 的插件生态（tray、hotkey、单实例、自启）要自己挑 crate 组装。但这些 crate 都是成熟的独立库，组装成本低于引入整个 Tauri。

### 方案四：Rust + WebView2 COM 裸绑定

直接用 `windows` crate 调 WebView2 的 COM 接口，跳过 wry。

**否决。** 控制力最强，但要自己处理 COM 生命周期、消息循环、DPI、DPI 变化、焦点、无边框拖拽区。这是几千行的活，而且每个坑都要自己踩。wry 已经把这一层封好了。

---

## 设计

### 应用形态

```
┌─────────────────────────────────────────┐
│ ●●●                                     │
│                                         │
│         music.apple.com 网页            │  WebView2 铺满整个窗口
│         （Apple 的侧栏、播放条、歌词）   │
│                                         │
│                                         │
└─────────────────────────────────────────┘
```

**没有标题栏。** WebView2 铺满整个客户区，内容顶到窗口边缘，和 macOS 原生 Apple Music 一致。

左上角浮三个红黄绿圆点（`● ● ●`，直径 12px，间距 8px），**平时完全隐形**，鼠标移入左上角热区才淡入。

**没有**：标题栏、地址栏、后退/前进按钮、刷新按钮、侧栏、播放条、状态栏。

### 红绿灯与 Apple logo 的冲突（调研发现）

Apple Music 网页左上角是 **wordmark logo，SVG 尺寸 144×27**（`data-testid="logo"` 内的 `<svg width="144" height="27">`）。

按 SVG path 坐标：苹果图形占 x≈0–16，`"Music"` 文字占 x≈54–113。
**浮一个 60×20 的红绿灯上去，会切掉整个苹果图标和 `Music` 的开头字母 M。**

**采用方案：注入 padding-top 把内容下移。**

注入 CSS 给页面顶部加 40px 高的拖动区，Apple 的 logo 整体下移，红绿灯放在这条区域里，不遮挡任何内容。

```css
/* 注入的样式 */
html { padding-top: 40px; box-sizing: border-box; }

/* 拖动区：铺在顶部 40px */
#__shell_drag_region {
  position: fixed; top: 0; left: 0; right: 0; height: 40px;
  app-region: drag;
  z-index: 2147483647;
}

/* 红绿灯按钮 */
#__shell_controls { app-region: no-drag; }
```

这条约束是**改样式不改内容**，与「不碰 DOM」的约束不冲突：不查询 Apple 的元素、不依赖 Apple 的类名、不点击任何东西，只是给 `<html>` 加一条内边距。

风险：Apple 改版可能让 `padding-top` 表现异常（比如某个全屏容器自己用 `100vh` 计算高度，多出 40px 导致滚动条）。真出问题时退回「浮动覆盖 + 淡入」。

### 技术方案：CSS `app-region: drag`（调研后确定，零 Rust 代码）

**wry 0.58.2 已默认开启 WebView2 的 non-client region 支持。** 源码 `src/webview2/mod.rs` 的 `set_webview_settings` 里无条件执行：

```rust
if let Ok(settings9) = settings.cast::<ICoreWebView2Settings9>() {
    settings9.SetIsNonClientRegionSupportEnabled(true)?;
}
```

因此只需要注入 CSS：

```css
.drag-region { app-region: drag; }
.drag-region button { app-region: no-drag; }
```

系统行为由 WebView2 提供，**自动包含**：拖动整个窗口、双击最大化/还原、右键弹系统菜单。

微软官方语义（`ICoreWebView2Settings9`）：*"these regions will be treated like the window's title bar, supporting dragging of the entire WebView and its host app window; the system menu shows upon right click, and a double click will trigger maximizing/restoration of the window size."*

SDK 版本要求 `1.0.2420.47`（Runtime 123+），本机 158.0.4370.61 满足。

### 被否决的方案：子类化 WebView2 的 HWND

原计划用 `SetWindowSubclass` 拦 `WM_NCHITTEST` 返回 `HTCAPTION`。**调研后否决**：

1. **微软明确拒绝**。`WebView2Feedback#446`（标题即「Ability to handle WM_NCHITTEST and/or receive mouse messages in parent window」）被官方关闭并改成 question，方向定为 WCO（Window Controls Overlay），至今未实现。
2. **公开资料无成功案例**。WebView2 是独立进程架构，窗口层级为 `Chrome_WidgetWin_0` → `Chrome_WidgetWin_1` → 渲染子窗口多层嵌套，`WM_NCHITTEST` 只投递给最内层命中的窗口，只子类化 `ParentWindow()` 返回的那一层大概率拦不到。
3. Chromium 自己用 `SetWindowLongPtr` 管理窗口过程，导航/重建时会重建窗口，subclass 会丢失。

**这条路的调研成本已经付了，结论是不要走。**

### 已知风险：`app-region` 的性能前科

`grok-app#1336` 报告：WPR 采样显示 98% 的宿主栈命中 `UpdateDraggableRegions → ClientWindow::SetBounds → NtUserSetWindowPos`，私有内存从约 40 MiB 涨到 1342 MiB。

该项目的修法是关掉 `IsNonClientRegionSupportEnabled` 改用原生标题栏。

**处置（Q34 已定）**：先按 `app-region` 实现，**交付前必须实测内存**。如果出现同样的暴涨，退回「注入 JS 监听 mousedown → IPC → `window.drag_window()`」的兜底方案（wry 官方 `examples/custom_titlebar.rs` 有完整实现）。

验收时把「拖动窗口后内存不涨」列为一条独立检查项。

### 兜底方案：注入 JS 拖动

`tao` 的 `Window::drag_window()` 可直接调用，Windows 实现是 `PostMessageW(WM_NCLBUTTONDOWN, HTCAPTION, cursor_pos)`。

**已知坑 `tao#1470`（open）**：`dragging` 标志只在 `WM_EXITSIZEMOVE` 里清除。如果 `WM_NCLBUTTONDOWN` 在鼠标已抬起后才被处理，Windows 不进入 modal move loop，`WM_EXITSIZEMOVE` 永不到达，`dragging` 永久卡在 `true`，之后所有 `drag_window()` **静默失效且仍返回 `Ok(())`**。修 PR `tao#1472` 也仍 open。

所以兜底方案也不是无代价的，`app-region` 优先。

**兜底优先级（Q30 + Q35 后修订）**：

1. 首选：CSS `app-region: drag`（零 Rust 代码）
2. 次选：注入 JS 监听 mousedown → IPC → `window.drag_window()`（Q35 已授权注入 DOM 与 IPC，此路可行；需绕 `tao#1470`）
3. 最后：退回 28px 自绘标题条（视觉打折，但一定能交付）

原 Q30 时点「不走注入 JS」的理由是当时 DOM 注入未授权；Q35 授权后这条理由消失，次选方案重新可用。

### 窗口缩放（builder-check 补充）

CSS `app-region` 只提供拖动，**不提供边缘缩放**。`tao` 的 `decorations(false)` 窗口在 Windows 上默认边缘不可拖拽缩放。

固定尺寸的桌面应用不可接受（用户第一次拉边就会觉得坏了），所以必须实现缩放。

**做法**：在**我们自己的父窗口**上做边缘命中测试，不涉及子类化 WebView2。

- 窗口留 5px 的不可见边缘（WebView2 尺寸比客户区小 5px，或者用 `WM_NCHITTEST` 在父窗口过程里拦）
- 命中边缘时返回 `HTLEFT` / `HTRIGHT` / `HTTOP` / `HTBOTTOM` / 四角对应的值
- 父窗口是我们自己创建的，`SetWindowSubclass` 在它身上是安全且常规的做法

**与「子类化 WebView2 被否决」不是同一件事**：被否决的是子类化 WebView2 的渲染子窗口（`Chrome_WidgetWin_*`），那是别人的窗口、多层嵌套、会重建；父窗口是我们的，稳定且只有一层。

代码量约 80 行。

---
### 关键交互

| 操作 | 行为 |
|---|---|
| 鼠标移入左上角热区 | 红绿灯淡入 |
| 拖拽窗口顶部区域 | 移动窗口（子类化 WebView2 拦 WM_NCHITTEST）|
| 双击窗口顶部区域 | 最大化 / 还原 |
| 点红点 | 隐藏到托盘，进程不退，歌继续放 |
| 点黄点 | 最小化 |
| 点绿点 | 最大化 / 还原 |
| 点托盘图标 | 显示 / 隐藏窗口 |
| 托盘右键 | 菜单：显示窗口 / 退出 |
| 媒体键 播放暂停 | 传给网页 |
| 媒体键 上一首/下一首 | 传给网页 |
| 关掉托盘菜单的「退出」 | 真正退出进程 |

### 数据与登录态

WebView2 的 user data folder 指向 **exe 同级的 `./data`**。

```
apple-music-rs/
  apple-music-rs.exe
  data/                 ← WebView2 user data（cookie、localStorage、缓存）
    EBWebView/
  resources/
    icon.ico
```

整个文件夹拷走即迁移，登录态跟着走。

### 错误处理

纯壳最容易失败的两个点，必须有明确反馈：

1. **WebView2 运行时缺失**。启动时检查，缺了就弹一个系统对话框，写明「需要安装 Microsoft Edge WebView2 Runtime」并给下载链接。不能静默失败。
2. **Widevine 不可用**。如果 EME 探测失败（CDM 被系统策略禁用等），在窗口内显示一个提示条，说明「DRM 不可用，无法播放受保护内容」，而不是让用户对着一个播放不了歌的页面发呆。

这两条都用最小的代价实现：检查 + 一行提示，不做复杂 UI。

---

## 环境准备（第一天，会阻塞一切）

本机没有任何 C/C++ 编译工具链，Rust 编不了 wry。顺序：

### 1. 装 VS Build Tools（Q37）

下载 `vs_BuildTools.exe`，安装时勾选 **「使用 C++ 的桌面开发」** 工作负载。

- 体积约 3–6 GB
- 微软源实测可达（HTTP 200）
- 装完验证：`link.exe` 能被找到，`C:\Program Files (x86)\Windows Kits\10\Lib` 存在

**为什么不用 MinGW**：`tray-icon` / `muda` 依赖的 `windows-sys` 在 `x86_64-pc-windows-gnu` 目标下有已知链接问题，风险高。MSVC 是 Windows 上唯一稳妥选择。

### 2. 装 rustup（Q22，走 rsproxy.cn 镜像）

GitHub 与 `static.rust-lang.org` 直连约 40KB/s，大概率超时。用中科大或字节的镜像：

```powershell
$env:RUSTUP_DIST_SERVER = "https://rsproxy.cn"
$env:RUSTUP_UPDATE_ROOT = "https://rsproxy.cn/rustup"
# 下载并运行 rustup-init.exe
```

装完验证：`rustc --version`、`cargo --version`、`rustup target list --installed` 含 `x86_64-pc-windows-msvc`。

### 3. 验证能编译

```powershell
cargo new hello-wry
cd hello-wry
# Cargo.toml 加 wry = "0.58.2"
cargo build
```

**这一步跑通之前，不要开始写业务代码。** 编译环境不通，后面全是空转。

---
## 依赖与版本（调研已确认）

| crate | 版本 | 说明 |
|---|---|---|
| `wry` | 0.58.2（2026-11-26）| WebView2 抽象，可直接加载远程 URL，无 CSP 限制 |
| `tao` | 0.37.x | 窗口与事件循环，wry 的配套 |
| `tray-icon` | 0.28.0（2026-12-03）| 托盘图标；Windows 下只需 `muda` + `windows-sys` |
| `muda` | 0.22.x | 托盘菜单（`tray-icon` 自动拉入）|
| ~~`global-hotkey`~~ | ~~0.11.0~~ | **不需要**（Q39）：媒体键由 WebView2 自动桥接 SMTC 提供 |

### 线程约束（重要）

`tray-icon` 要求：**必须在跑 win32 事件循环的那个线程上创建**。
用 `tao` 时，事件处理器要把事件转发回主循环（`TrayIconEvent::set_event_handler` / `MenuEvent::set_event_handler` → `EventLoopProxy`）。
这决定了 `main.rs` 的结构：托盘必须在 `EventLoop::run` 的闭包里初始化，不能提前。

### 必须显式开启的开关

**`with_autoplay(true)`** —— wry 的自动播放默认关闭。不开启的话，Apple Music 的自动播放路径会失败。这是硬性要求，不是优化。

### wry 注入的 WebView2 参数

wry 会注入 `--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection`，开启 autoplay 时追加 `--autoplay-policy=no-user-gesture-required`。
**不含任何影响 EME/Widevine 的 feature 开关**，与 DRM 无冲突。

### user data folder

`WebContext::new(Some(path))` 指定，配合 `WebViewBuilder::new_with_web_context(&mut ctx)`。
wry 文档明确：Windows 上打包应用不能把 webview 数据放在 Program Files。我们用 exe 同级 `./data`，不受此限。

---

## 已知缺陷：任务栏媒体浮层的应用名

### 现象

WebView2 会自动把网页的 `navigator.mediaSession` 桥接到 Windows SMTC，**媒体浮层和键盘媒体键无需额外开发即可使用**。
但媒体卡片上的应用名会显示成 **"Microsoft Edge WebView2"** 或 **"Unknown app"**，而不是 "Apple Music"。

### 证据

- `WebView2Feedback#2236`（open，2022-03 至今，label `feature request, tracked`）：WebView2 媒体在音量合成器里显示为 `msedgewebview2.exe`。
- 微软 2024-09-30 官方回复：**"There is no update or work currently happening here."**
- Tauri 用户侧同类报告：`tauri#14955`、`tauri#13352`。

### 处置

**接受这个缺陷。** 理由：

1. 自己实现 SMTC（WinRT `Windows.Media`）会和 Chromium 的 session 抢控制权，是已知的冲突源。
2. 社区 workaround 是 `IAudioSessionControl::SetGroupingParam`，只对音量合成器生效，不保证改媒体卡片。
3. 功能本身是完整的（歌名、封面、进度、控制都在），只是归属名不对。

这一项在验收时按「媒体卡片出现且能控制播放」判定，**不按应用名判定**。

---

## 风险：Widevine 是「未文档化的可用」

微软官方只承诺 WebView2 支持 **PlayReady**，Widevine 从未写进支持清单：

- `WebView2Feedback#4828 [Feature]: Support widevine DRM in webview2` 至今 **open**。
- `WebView2Feedback#2021` 报告 Widevine 间歇性失败（同机 Edge 从不失败），微软未给结论。

我们实测 `com.widevine.alpha` + `SW_SECURE_CRYPTO` 通过，但这是**运行时里带了、官方不保证**的状态。

**影响**：如果哪天突然放不出歌，第一嫌疑是 WebView2 升级，不是自己的代码。排查顺序：先跑 EME 探测脚本确认 CDM 还在，再看 Apple 侧。

---

## 登录态不能跨机（目标 6 的边界）

### 事实

Chromium 系（含 WebView2）的 cookie 用 **DPAPI 用户级密钥**加密，密钥存在 UDF 的 `Local State` 文件里 `os_crypt.encrypted_key` 字段。

实测（spike 的 UDF `D:\Atlas\dsh\webview2-spike\bin\Release\net7.0-windows\webview2-spike.exe.WebView2\EBWebView\Local State`）：`os_crypt.encrypted_key` 解码后前 5 字节是 `44 50 41 50 49`（即 `DPAPI`），且无 `app_bound_encrypted_key`。

该密钥由当前 Windows 用户的凭据派生，**换机器或换 Windows 用户就解不开**，cookie 全部作废。

### 结论

| 场景 | 登录态 |
|---|---|
| 同机换目录（D 盘搬 E 盘、改文件夹名）| **保留** |
| 同机换 Windows 用户 | 丢失，需重登 |
| 换机器 | 丢失，需重登 |

### 为什么不绕过

要让它跨机成立，只能自己导出/导入 cookie 并绕开 DPAPI，或者把密钥硬编码。前者代码量和风险都超出 1500 行目标，后者是把用户凭据写进明文，不做。

### 对验收的影响

目标 6 的验收方式是：**把整个文件夹从 `D:\Atlas\dsh\apple-music-rs` 拷到 `D:\tmp\amrs-test`，双击 exe，登录态还在**。
不验「拷到另一台机器」。

---

## 托盘隐藏的播放风险

### 事实

Chromium 会把**不可见窗口**当作后台并强节流，`IsVisible(FALSE)` 会让 `play()` 永不 resolve（调研笔记 `docs/research/20261211-rust重写可行性.md` 已记）。

Electron 的 `hide()` 不停音频，WebView2 **不一定**一样。这是两者行为差异的关键点，不能假设一致。

### 处置（Q38）

**先实测，停播就改成「移出屏幕」。**

1. 实现托盘隐藏时，先用 `window.set_visible(false)`。
2. 实测：播一首歌，点关闭缩托盘，等 30 秒，看音频是否继续（听 + 看任务栏媒体浮层的进度条）。
3. 若停播：改用「保持 visible，但把窗口移到屏幕外」（`set_outer_position` 到虚拟屏幕之外，或移到负坐标）。这样窗口仍是 visible，不触发节流。

**「移出屏幕」的代价**：任务栏可能仍显示窗口图标（因为窗口没隐藏）。真出现的话，再叠加 `set_skip_taskbar(true)`。

### 不做的事

不做「关窗口弹确认框让用户选」。那是把技术缺陷转嫁给用户，每关一次烦一次。

---

## 红绿灯必须注入 DOM

### 为什么纯 CSS 不够

三个圆点浮在网页上，**要能点击就必须是真实的 DOM 元素**，并有一条 IPC 通道把点击事件送回 Rust。纯 CSS 只能画，不能响应。

错误处理里「EME 探测失败时显示提示条」同理，也需要注入 UI。

### 授权边界（Q35）

允许：

- 注入我们自己的 DOM 元素（红绿灯容器、三个按钮、提示条、顶部拖动区）
- 注入 CSS（`padding-top`、按钮样式、`app-region`）
- 建立一条 IPC 通道（`with_ipc_handler`）

禁止：

- 查询 Apple 的元素（`querySelector` 找 Apple 的类名）
- 依赖 Apple 的类名或 DOM 结构
- 修改 Apple 的节点内容
- 从页面读取歌名、进度、播放状态

**判据一句话：只加自己的东西，不碰 Apple 的东西。**

### 注入的元素清单

| 元素 | 作用 |
|---|---|
| `#__shell_drag_region` | 顶部 40px 拖动区，`app-region: drag` |
| `#__shell_controls` | 红绿灯容器，`app-region: no-drag`，平时 `opacity: 0` |
| `#__shell_controls .close / .min / .max` | 三个圆点按钮 |
| `#__shell_toast` | 错误提示条（默认隐藏）|

全部用 `__shell_` 前缀，避免与 Apple 的类名冲突。

---## 另一条隐性代价：wry 无法锁定 WebView2 版本

wry 在 `CreateCoreWebView2EnvironmentWithOptions` 里写死传 `PCWSTR::null()`（即「用系统 Evergreen」），**没有** `with_browser_executable_folder` 之类的 API。

这和我们选的 Evergreen 一致，是好事。但意味着：**如果哪天 Widevine 在某个新版本 WebView2 里失效，wry 这条路没法回退到旧运行时**，只能降级到直接用 `webview2-com` crate 自己起 environment（像 `slavcp/glorp` 那样）。

先不预防。真撞上再改，改动范围局限在窗口初始化那一处。

---

## 留给实现者的决定

- 顶部 40px 拖动区的背景色（透明 / 与 Apple 页面顶部同色 / 纯黑）。建议先做透明，实测观感再定
- 红绿灯三个圆点的精确尺寸、间距、动画时长与缓动曲线
- 窗口默认尺寸与位置（建议 1280×800 居中）
- 托盘图标的图形
- `Cargo.toml` 的模块划分
- 注入 CSS 的具体选择器与作用域（`<html>` 还是某个容器）
- 拖动后内存的量化阈值（多少算暴涨，触发退回兜底）
- 单实例行为（第二次启动时激活已有窗口）

---

## 已锁定的决策清单

| 项 | 决定 | 出处 |
|---|---|---|
| DRM 方案 | WebView2 Evergreen + 系统 Widevine | 实测 + recon |
| 界面层 | 纯壳，100% Apple 网页 | Q17 选 A |
| 壳厚度 | 裸壳，无工具条无侧栏 | Q20 |
| 窗口 | 无边框，内容顶到窗口边缘 | Q18 / Q27 |
| 窗口按钮 | 左上角红黄绿圆点，鼠标移入淡入 | Q28 / Q29 |
| 红绿灯与 logo 冲突 | 注入 padding-top，顶部 40px 拖动区 | Q33 |
| 拖动实现 | CSS `app-region`，交付前实测内存 | Q34 |
| 拖动兜底 | 依次降级：app-region → 注入 JS → 28px 标题条 | Q30 / Q35 |
| 资源实测 | 已用 spike 量完（磁盘大胜、内存打平）| Q31 |
| 端到端验证 | 用户暂缓，等 Rust 壳能跑再做 | Q32 |
| DOM 注入 | 授权注入自有元素 + CSS + IPC，不碰 Apple 节点 | Q35 |
| 登录态跨机 | 不支持，换机需重登 | Q36 |
| 编译工具链 | VS Build Tools（MSVC）| Q37 |
| 托盘隐藏 | 先实测，停播则改「移出屏幕」| Q38 |
| 媒体键 | 走 SMTC，删 `global-hotkey` | Q39 |
| 窗口缩放 | 父窗口边缘命中测试，约 80 行 | builder-check |
| 系统集成 | 媒体键 + 托盘 + 任务栏浮层 | Q19 |
| 登录态 | 绿色版 `./data` | Q21 |
| 工具链 | rsproxy.cn 镜像装 rustup | Q22 |
| 旧项目 | 归档改名为 `apple-music-desktop-archived` | Q23 |
| 位置 | `D:\Atlas\dsh\apple-music-rs` | Q24 |
| 启动 | 双击 exe + 桌面快捷方式，不开机自启 | Q25 |
| 关闭 | 缩到托盘，歌继续放 | Q26 |
| 悬浮条 | 砍掉 | Q12 |
| Apple DOM | 不碰 | 旧项目 `d215102` 教训 |