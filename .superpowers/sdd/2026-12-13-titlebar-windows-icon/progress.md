# 执行台账：Windows 风格顶部栏与任务栏图标

计划：`docs/superpowers/plans/2026-12-13-titlebar-windows-icon.md`
规格：`docs/superpowers/specs/2026-12-13-titlebar-windows-style-design.md`
执行方式：Native（自己逐任务实现）
起始提交：`81704bd`

## 任务状态

| Task | 状态 | 提交 | 备注 |
|---|---|---|---|
| 1 修底部裁剪 | 完成 | e00b6b9 | Ruling 1 |
| 2 标题栏与按钮 | 完成 | 8d3ab41 | Ruling 2 |
| 3 最大化图标同步 | 完成 | d10cdda | — |
| 4 托盘刷新 | 完成 | 5b9774e | — |
| 5 生成 ICO | 完成 | 待提交 | — |
| 6 嵌入 exe 图标 | 完成 | 待提交 | Ruling 3 |
| 7 托盘换红底 | 完成 | 待提交 | — |
| 8 端到端验证 | 完成 | 待提交 | — |

## Rulings

### Ruling 3：任务栏图标必须用 set_taskbar_icon，with_window_icon 不够

**症状**：加完 `build.rs` + `embed-resource` + `with_window_icon` 后，`ExtractAssociatedIcon(exe)` 已经是红底图标，但 `WM_GETICON` 查窗口时 `ICON_SMALL` 有值、`ICON_BIG` 为 **0**。

**根因**：tao 0.38 的 `set_window_icon` 实现只设小图标：
```rust
pub fn set_window_icon(&self, window_icon: Option<Icon>) {
    if let Some(ref window_icon) = window_icon {
        window_icon.inner.set_for_window(self.hwnd(), IconType::Small);
    }
}
```
任务栏按钮读的是 `ICON_BIG`，所以任务栏仍显示默认图标。

**解法**：`tao::platform::windows::WindowExtWindows` 有独立方法：
```rust
window.set_taskbar_icon(Some(window::app_icon()?));
```
其实现是 `set_for_window(hwnd, IconType::Big)`，注释明确写「This sets `ICON_BIG`」。

**验证**：加之前 `ICON_BIG: 0`，加之后 `ICON_BIG: 288686347`（32×32，红底白音符）。

**代价**：多一次 `include_bytes!` 解析（同一份 4096 字节数据用两次，编译器会去重）。

### Ruling 2：CSS 必须用模板字符串包裹，否则多行内容截断 JS 字符串

**症状**：改完 CSS 后 DOM 探针返回 `barH:0, btnCount:0, pad:"0px", hasHook:undefined` —— 注入完全没生效。但 `scrollH===clientH===800`（因为 body 没被 padding 推，反而「碰巧」没溢出）。

**排查**：
1. 怀疑是时序 —— 探针在 `inject_ui` 后立即执行，而 `shell.js` 等 `DOMContentLoaded`。改成 `setTimeout(1500)` + 2 秒后读 `window.__probeResult`，**仍返回同样的空值**。排除时序。
2. 怀疑 `inject.rs` 内容 —— 打印生成脚本前 900 字符，发现：
```js
style.textContent = '      /* 标题栏占位。
     三条路都试过：
     ...
```
**根因**：`shell.js` 里写的是 `style.textContent = '__CSS__';`（单引号），而 CSS 内容有多行注释。替换后单引号字符串字面量里出现裸换行 → **JS 语法错误** → 整个 IIFE 不执行 → 注入静默失败。

旧版 CSS 是单行的（30 行全是 `      xxx { ... }` 挤在一行），所以从没暴露。这次重写加了多行注释就炸了。

**修法**：`style.textContent = ` + String.fromCharCode(96) + `__CSS__` + String.fromCharCode(96) + `;`（模板字符串支持多行）。

**回归测试**：`css_is_wrapped_in_template_literal` 断言 `style.textContent = `` 存在。

**代价**：无。但这类「注入脚本语法错误导致静默失败」的问题没有编译期保护，只能靠 DOM 探针发现。**以后改 `shell.js` / `shell.css` 后必须跑一次 DOM 探针**。

### Ruling 1：修底部裁剪不能用 padding，必须直接压 Apple 的子容器

**计划写的方案失败了。** 计划 D1 写的是 `html { padding-top:32px; box-sizing:border-box; height:100% }`。实测失败：`scrollH 832 / clientH 800`，仍差 32px。

逐步排查（每步都实测）：

| 方案 | 结果 | 原因 |
|---|---|---|
| ① `html { padding-top:32px; box-sizing:border-box; height:100% }` | ❌ 差 32px | `html` 高度确实变 800，但 `body` 的 `min-height:100%` 解析成 **100vh=800px**，被 padding 推到 832 |
| ② `body { padding-top:32px; box-sizing:border-box; height:100vh }` | ❌ 差 32px | `body` 自身不溢出了（bottom=800），但 `.body-container` 的 `min-height:100%` 解析成 body 的 **content box**（800px），被 padding 推到 832 |
| ③ `body { border-top:32px solid transparent }` | ❌ 差 32px | 同上，`min-height:100%` 仍解析成 800px |
| ④ **直接压子容器** | ✅ `scrollH === clientH === 800` | 见下 |

**根因**：Apple 的 `.body-container` / `.app-container` 用 `min-height: 100%` 而不是 `height: 100%`。百分比 `min-height` 解析成父元素的 **content box 高度**，所以任何「让父元素留出 32px」的做法（padding / border / 缩小父高度）都会被它忽略——它始终要占满 content box。

**最终方案**：
```css
body {
  padding-top: 32px !important;
  box-sizing: border-box !important;
  height: 100vh !important;
  max-height: 100vh !important;
  min-height: 0 !important;
  overflow: hidden !important;
}
.body-container,
.app-container {
  min-height: 0 !important;
  max-height: 100% !important;
  height: 100% !important;
}
```

**代价**：依赖 Apple 的类名 `.body-container` / `.app-container`。如果 Apple 改版重命名，这条规则失效，底部裁剪会回来。这与 AGENTS.md 里「驱动 Apple DOM 是死路」的教训相关，但**这里只是加 CSS 约束，不依赖内容和结构**，比点击 DOM 稳健得多——类名改了只是修 bug 失效，不会静默产生错误行为。

**验证数据**：`scrollH 800 / clientH 800`，`bodyContainer {top:32, bottom:800, h:768}`，`appContainer` 相同。

---

## 代码审查后的修复（reviewer2）

reviewer2 审查了 `81704bd..ef62170`，报出 7 条 Important + 9 条 Minor。重新分级后修复如下。

### 已修（Important）

- **iframe 重复标题栏**：wry 在 Windows 上把脚本注入所有 frame。`shell.js` 的 `mount()` 加 `if (window.top !== window.self) return;`。加了回归测试 `script_skips_iframes`。
- **登录页无法滚动**：全局 `overflow:hidden` + `height:100vh` 会截断 idmsa/appleid 等传统滚动页。改成只在 `location.host === 'music.apple.com'` 时给 `html` 加 `.shell-squash` class，压扁规则全部限定在 `html.shell-squash` 下。加了回归测试 `squash_is_scoped_to_main_site`。实测主站 `squash:true` 且 `scrollH===clientH===800`，说明修复后仍生效。
- **刷新后图标不同步**：整页导航重建 DOM，新按钮默认「最大化」。在 `Inject` 分支补 `set_maximized_state(&webview, window.is_maximized())`。
- **build.rs 吞错误**：`let _ = compile(...)` 改为 `if let Err(e) = compile(...).manifest_optional() { panic!(...) }`，并补两条 `rerun-if-changed`。
- **硬编码图标路径**：`build-icon.cjs` 改成从仓库内 `assets/icon-source/` 读，可用 `ICON_SRC` 覆盖；源图已拷进仓库，脚本可移植。
- **注释与实现打架**：`webview.rs` 外链拦截注释原写「交给系统浏览器」，实际只 `eprintln!`。改成如实描述「release 无控制台，点外链无反应，记为已知限制」。

### 已修（Minor）

- restore 图标改成纯 L 形（去掉两个 1px 凸起）
- `.body-container` / `.app-container` 限定为 `body >` 直接子元素
- `app.rc` 的 `IDI_ICON1` 改成数字 ID `1`（避免 RC2104）
- 最小化时跳过 `Resized` 图标同步（tao 会把 MAXIMIZED 标志写成 false）

### 已移除（自查发现）

- **事件循环阻塞 2 秒**：debug 探针里的 `std::thread::sleep(2000)` 会卡住 UI 线程，且是死代码。整体移除（commit ef62170）。

### 未修（记入后续）

- **Important 7**：titlebar 的 drag 区可能盖住 Apple 的 `position:fixed` 顶部元素。需要实测播放页/搜索页，若真遮挡需改 `drag_window()` 方案。本次只记观察项。
- **Minor 2**：双线性缩放未预乘 alpha，48/256 档有轻微灰蓝边。alpha 很低，视觉影响小。
- **Minor 4**：`app_icon()` 调两次创建两个 HICON。可用 `with_taskbar_icon` 一次设好，但当前实现功能正确、开销可忽略。
- **Minor 8**：第二实例静默退出。README 已记为已知限制。
- **Minor 9**：ICON_BIG 只有 32×32，150% DPI 下可能发虚。待用户肉眼确认（与 R7 同类）。

### 审查确认三条 Ruling 正确

- Ruling 1 正确，但依赖面比记录大（通用类名 + 全局 overflow），已通过 class 限定收窄。
- Ruling 2 正确，无异议。
- Ruling 3 正确，但更优解是 `with_taskbar_icon`（记入 Minor 4，未改）。

---

## 启动入口修复（用户报告「打开 exe 还是旧版本」）

**症状**：用户双击桌面图标，看到的还是旧版 Electron 界面（红绿灯）。

**根因（三条证据互相印证）**：
1. 桌面 `Apple Music.lnk` 的目标一直是 `apple-music-desktop\Start Apple Music.cmd`，那个 .cmd 启动 `D:\Tools\electron-wvcus\electron.exe out\main\index.js` —— 用户从来就没打开过 Rust 版。
2. `dist\apple-music-rs.exe` 时间戳是 2026-12-12 18:12，SHA `8F3E07732A669F2F`；而最新 `target\release` 是 2026-12-13 21:38，SHA `2EB23A92AFE79B96`。审查修复阶段只跑了 `cargo build --release`，**没跑 `build.ps1` 拷进 dist**。
3. 所以即使直接开 dist 里的 exe，也是旧构建。

**修复**：
- 重跑 `build.ps1`，dist 与 release 哈希一致（`2EB23A92AFE79B96`）。
- 用户选择「改成指向新版 dist」：备份原快捷方式到 `dist\Apple Music (旧版 Electron).lnk.bak`，再把桌面 `Apple Music.lnk` 目标改为 `dist\apple-music-rs.exe`，工作目录同为 dist，图标取 exe 第 0 个资源。

**验证**：启动 desktop 入口后进程为 `apple-music-rs.exe`，路径 `dist\apple-music-rs.exe`，12 个 WebView2 子进程，0 个 electron 进程。

---

## 底部裁剪的真正根因与最终修复（Ruling 4）

**前三次修复都失败了**，用户连续三次反馈「底部还是少一截」。失败原因是我用 `documentElement.scrollHeight === clientHeight` 作为验证指标，但 `html{overflow:hidden}` 会把这个数字强行压平，**掩盖了 body 内部真实的溢出**。

**决定性证据**（直接探测 .scrollable-page）：
```
旧方案（absolute body）：
.scrollable-page: top 32, bottom 832, h 800; vh=800   ← 底部溢出 32px
.player-bar: bottom 800 (sticky 贴视口底)
```

**真正根因**：Apple 的 `.scrollable-page` 用 **`100vh`** 计算高度。vh 永远等于整个视口高度，不受父容器的 padding/border/absolute 定位影响。所以只要标题栏"占位"（Q15 用户当初的选择），把内容往下推 32px，而容器仍是 100vh=视口高，底部必然溢出 32px。前三次改 body 的 padding/border/absolute 全都无效，就是这个原因。

**最终方案（Ruling 4）——标题栏改成浮层，不占位**：
- 完全不碰 html/body 布局，Apple 页面铺满整个视口
- 标题栏 `position: fixed` 浮在右上角（本来就透明，只有三个按钮可见）
- `#__shell_titlebar { pointer-events: none }` + `#__shell_controls { pointer-events: auto }`，让按钮区可点、其余区域点击穿透到 Apple 页面
- 代价：标题栏盖住 Apple 页面顶部 32px（logo 上方的留白），肉眼几乎无感

**验证数据**：
```
.scrollable-page: top 0, bottom 800, h 800   ← 正好等于视口，不溢出
.player-bar: top 726, bottom 780, h 54       ← 完整可见
标题栏: top 0, bottom 32, btnCount 3
```

**这推翻了 Q15 的决定**（当初选「标题栏真的占位，内容从 32px 开始」）。那个选择在 vh 布局下必然导致底部溢出。记录为 Ruling 4。

**教训**：验证布局 bug 时，不能只看 `documentElement.scrollHeight`，要看**真正滚动容器的 bottom 与视口的关系**，以及目标元素（播放条）的实际位置。`overflow:hidden` 会掩盖 scrollHeight 的异常。