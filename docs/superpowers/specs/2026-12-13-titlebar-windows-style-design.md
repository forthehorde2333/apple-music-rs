# 顶部栏改造与底部裁剪修复 — 设计文档

日期：2026-12-13
状态：待批准
前序文档：`2026-12-11-apple-music-rs-design.md`（已批准，v0.1.0 已交付）

---

## 意图与动机

v0.1.0 交付后用户提出三项改动：

1. **全屏后「下面任务栏会挡住一部分」**
2. **顶部栏改成 Windows 的样子，不要三个点**
3. **看看要不要加一些按钮**

第 2 项是审美与习惯的转向：v0.1.0 做的是 macOS 风格的红黄绿三个圆点（悬停淡入），用户现在要 Windows 风格。

第 1 项在实测中被**重新定性**——见下节，它不是任务栏遮挡。

第 3 项用户自己不确定，靠 grill 收敛出结论（见决策清单）。

---

## 实测：第 1 项的真实原因

### 用户的原判断不成立

`screen.height = 1440`，`screen.availHeight = 1392`（任务栏 48px），DPI 1.5。

最大化后实测：

| 指标 | 值 |
|---|---|
| 窗口矩形 | `-11,-11 - 3851,2099`（3862×2110）|
| 客户区 | 3840×2088 物理 = **2560×1392** 逻辑 |
| 页面 `innerHeight` | **1392** |
| 页面 `innerWidth` | 2560 |

`innerHeight = 1392 = availHeight`。**任务栏没有遮挡任何网页内容。** 窗口比屏幕大 11px 是 Windows 无边框最大化时的不可见边框，不影响客户区。

### 真正的原因：注入的 padding 造成 40px 溢出

DOM 探针（最大化状态下）：

```
html:   height 1432px,  padding-top 40px,  position static
body:   height 1392px,  top 40,  bottom 1432,  overflow hidden
body-container (Apple Music):  top 40,  bottom 1432,  height 1392px
scrollHeight 1432  >  clientHeight 1392   差 40px
```

链条是这样的：

1. v0.1.0 在 `html` 上注入 `padding-top: 40px !important`，给拖动区让位。
2. `body` 的 `min-height: 100%` 按 `html` 的**内容盒**计算，仍是 1392px，但被 padding 推到 `top: 40`。
3. 于是 `body` 的底边落在 `y = 1432`，比视口底（1392）多出 40px。
4. Apple Music 自己设了 `body { overflow: hidden }`，那 40px **既看不到也不能滚动**。

**用户看到的「底部内容被切掉」，就是这 40px。** 它与全屏无关——普通窗口同样存在，只是全屏时播放条更贴底，更容易被注意到（用户对 Q14 回答「不确定」，与此一致）。

---

## 目标

1. **消除底部 40px 裁剪**：任何窗口尺寸下 `scrollHeight === clientHeight`，Apple Music 底部播放条完整可见。
2. **顶部栏改为 Windows 风格**：右上角三个几何图标按钮（最小化 / 最大化 / 关闭），常显，尺寸与配色照 Windows 11。
3. **标题栏即拖动区**：32px 高，整条可拖，按钮区 `no-drag`。不再有独立的 40px 透明拖动层。
4. **托盘菜单加「刷新页面」**，用分隔线与窗口操作分开。
5. **最大化后图标切换**：`□` ↔ `❐`。
6. **任务栏与 exe 图标改为 Apple Music 红底图标**：任务栏、Alt+Tab、资源管理器、托盘四处一致。

## 非目标（明确不做）

- **不加前进/后退按钮**（Q6）。Apple Music 侧栏已覆盖导航；卡登录页时刷新更有效。
- **不显示应用标题文字或 logo**（Q2d）。Apple Music 页面左上角已有 `music` wordmark，重复显示很怪。
- **不加标题栏背景色**（Q8）。完全透明，按钮直接浮在 Apple Music 深色界面上。
- **不处理最大化时窗口超出屏幕 11px**（Q17）。不可见边框，客户区已正确。
- **不改关闭按钮语义**（Q10）。`✕` 仍缩到托盘，退出仍只在托盘菜单。
- **不动缩放实现**。`install_resize_hittest` 父窗口子类化保持现状（见「已知风险」）。
- **不引入系统标准标题栏**（Q2 已排除 A 方案）。

---

## 决策清单

| # | 决策 | 取值 |
|---|---|---|
| D1 | 底部裁剪修法 | `html { padding-top: 32px; box-sizing: border-box; height: 100% }`，让 padding 计入高度 |
| D2 | 标题栏高度 | **32px**（Windows 11 标准，与 46×32 按钮匹配）|
| D3 | 按钮图形 | **内联 SVG 几何图形**（不依赖字体，渲染一致）|
| D4 | 按钮尺寸 | **46×32px**，悬停 `rgba(255,255,255,.06)`，关闭悬停 `#c42b1c` |
| D5 | 按钮位置 | **右上角**（Windows 标准）|
| D6 | 按钮可见性 | **常显**（不淡入）|
| D7 | 标题栏背景 | **完全透明** |
| D8 | 拖动区 | 整条标题栏 32px，按钮容器 `app-region: no-drag` |
| D9 | 拖动实现 | 继续用 `app-region: drag`（wry 已默认开启 `SetIsNonClientRegionSupportEnabled`）|
| D10 | 刷新按钮位置 | **托盘菜单**，用 `PredefinedMenuItem::separator()` 与窗口操作分开 |
| D11 | 关闭按钮语义 | **缩到托盘**（不变）|
| D12 | 最大化图标 | **切换** `□` ↔ `❐` |
| D13 | 内容是否下移 | **是**，Apple Music 从 `y=32` 开始（标题栏真的占位）|
| D14 | 最大化 11px 边框 | 不处理 |
| D15 | 验证方式 | DOM 探针（数值）+ 用户肉眼（视觉）|
| D16 | 图标来源 | 旧项目 `resources/favicon-180.png`（红粉渐变圆角方块 + 白色双音符）|
| D17 | ICO 尺寸 | 16 / 24 / 32 / 48 / 256 全套 |
| D18 | exe 嵌入方式 | `embed-resource` crate + `build.rs` + `app.rc` |
| D19 | 窗口与 exe 图标 | 同一份源，`.ico` 给 exe，`.rgba` 给 `with_window_icon` |
| D20 | 托盘图标 | 也换成红底（替换现有深色圆图标）|
| D21 | 桌面快捷方式 | 不做（Windows 创建快捷方式时自动继承 exe 图标）|

---

## 技术方案

### 1. 注入的 CSS（`src/shell.css`）

核心修正：

```css
html {
  padding-top: 32px !important;
  box-sizing: border-box !important;
  height: 100% !important;
}
```

`box-sizing: border-box` + `height: 100%` 让 32px 的 padding **算在 100% 之内**，`body` 的 `min-height: 100%` 因此变成 `1392 - 32 = 1360px`，底边落在 `y = 1392`，与视口底对齐，不再溢出。

这是 D1，也是整个改动的关键——**一个属性写错就退回原 bug**。

标题栏与按钮：

```css
#__shell_titlebar {
  position: fixed; top: 0; left: 0; right: 0; height: 32px;
  app-region: drag; -webkit-app-region: drag;
  z-index: 2147483646;
  display: flex; justify-content: flex-end;
}
#__shell_controls {
  display: flex;
  app-region: no-drag; -webkit-app-region: no-drag;
  z-index: 2147483647;
}
#__shell_controls button {
  width: 46px; height: 32px; border: none; padding: 0;
  background: transparent; cursor: default;
  display: flex; align-items: center; justify-content: center;
  color: rgba(255,255,255,.9);
}
#__shell_controls button:hover { background: rgba(255,255,255,.06); }
#__shell_controls .__shell-close:hover { background: #c42b1c; color: #fff; }
#__shell_controls svg { width: 10px; height: 10px; }
```

### 2. 注入的 HTML（`src/shell.js`）

三个按钮用内联 SVG，图形照 Windows 11：

| 按钮 | 图形 | SVG 路径（viewBox 0 0 10 10）|
|---|---|---|
| 最小化 | `─` | `M0 5 H10`（stroke 1px）|
| 最大化 | `□` | `M0.5 0.5 H9.5 V9.5 H0.5 Z`（stroke 1px，无 fill）|
| 还原 | `❐` | 两个错位矩形 |
| 关闭 | `✕` | `M0 0 L10 10 M10 0 L0 10`（stroke 1px）|

按钮 `aria-label` 用中文：`最小化` / `最大化` / `还原` / `关闭`。

点击仍走 `window.ipc.postMessage(JSON.stringify({ cmd: ... }))`，与现有 `ipc.rs` 的 `IpcCommand` 对接。新增 `reload` 不在页面按钮里（走托盘），所以 `IpcCommand` 不变。

### 3. 最大化图标同步（`src/main.rs`）

`WindowCmd::ToggleMaximize` 执行后，调 `evaluate_script` 更新按钮图形：

```rust
app::WindowCmd::ToggleMaximize => {
    let now_max = !window.is_maximized();
    window.set_maximized(now_max);
    webview::set_maximized_state(&webview, now_max);
}
```

`webview::set_maximized_state` 注入一段 JS，把 `#__shell_max` 的 `innerHTML` 换成 `□` 或 `❐`，并更新 `aria-label`。

另外监听 `WindowEvent::Resized`：用户双击标题栏、或 Win+↑ 快捷键触发最大化时，也要同步（不能只靠 `ToggleMaximize` 这一条路径）。

### 4. 托盘菜单（`src/tray.rs`）

```
显示窗口
隐藏到托盘
──────────────
刷新页面
退出
```

新增 `TrayCmd::Reload` → `webview.reload()`。

---

## 与现有代码的接触面

| 文件 | 改动 |
|---|---|
| `src/shell.css` | 重写：`box-sizing`/`height` 修正、标题栏、46×32 按钮、悬停色 |
| `src/shell.js` | 重写：SVG 按钮、右上角布局、移除左上角热区淡入逻辑、新增 `setMaximized` 全局函数 |
| `src/inject.rs` | 常量改名（`CONTROLS_LEFT/TOP` → 标题栏相关），删热区宽度计算，新增按钮尺寸常量 |
| `src/app.rs` | `TrayCmd` 加 `Reload` |
| `src/tray.rs` | 菜单加分隔线 + 「刷新页面」项 |
| `src/main.rs` | `TrayCmd::Reload` 分支、`ToggleMaximize` 后同步图标、`WindowEvent::Resized` 同步 |
| `src/webview.rs` | 新增 `set_maximized_state` |
| `src/window.rs` | **新增** `with_window_icon` 调用（本次唯一改动点）|
| `src/tray.rs` | 托盘图标数据源换成 `app-32.rgba` |
| `src/error.rs` | 新增 `Icon(String)` 变体 |
| `build.rs` | **新建**，`embed_resource::compile("app.rc", NONE)` |
| `app.rc` | **新建**，`IDI_ICON1 ICON "assets/app.ico"` |
| `Cargo.toml` | 加 `[build-dependencies] embed-resource = "3"` |
| `scripts/build-icon.cjs` | **新建**，从 180×180 生成 `app.ico` + `app-32.rgba` |
| `assets/app.ico` | **新建**（脚本产物）|
| `assets/app-32.rgba` | **新建**（脚本产物）|

**不改缩放逻辑**：`src/window.rs` 的 `hit_test_edge` / `install_resize_hittest` 保持原样，只在 `create()` 里加 `with_window_icon`。`src/paths.rs`、`src/ipc.rs` 不动。

---

## 已知风险

### R1. 右键拖动区必弹系统菜单，无法关闭

WebView2 文档承诺「the system menu shows upon right click」，`WebView2Feedback#3565`（open，2023-06）开发者抱怨无法改，微软至今未提供开关。

**影响**：用户在顶部 32px 右键会看到「还原/移动/大小/最小化/最大化/关闭」。这是 Windows 标题栏的标准行为，可接受。

### R2. Aero Snap 无法确证

WebView2 官方文档只承诺三件事：拖动、右键系统菜单、双击最大化/还原。**Aero Snap（拖到屏幕顶边最大化、拖到左右边缘半屏）一个字都没提。**

机制上大概率生效（`COREWEBVIEW2_NON_CLIENT_REGION_KIND` 注释说「align with WM_NCHITTEST return values」，`CAPTION` 对应 `HTCAPTION`，若真的以 `HTCAPTION` 参与拖动模态循环，Snap 是 `DefWindowProc` 自带行为）。但**没有确证**。

**处置**：实现后实测一次（拖到顶边看是否最大化）。若不生效，记录为已知限制，不修——修它需要放弃 `app-region` 改用 `drag_window()`，那会踩 `tao#1470` 的坑。

### R3. 窗口边缘缩放依赖父窗口子类化，可能本来就不可靠

调研发现：`WM_NCHITTEST` 只投递给鼠标正下方的窗口。WebView2 的渲染子窗口铺满客户区，父窗口在客户区内**可能收不到**该消息。Tauri 的做法是在边缘创建覆盖子窗口（`TAURI_DRAG_RESIZE_BORDERS`）而不是父窗口子类化。

**但**：v0.1.0 曾实测「缩放 1295×809 → 1145×809（右边框拖 -150px）」成功，说明当前实现**在窗口最外几像素是有效的**（那里 WebView2 子窗口可能没覆盖到）。

**处置**：本次不动缩放代码。如果改完标题栏后发现边缘缩放退化，单独排查，不在本次范围内。

### R4. `app-region` 在 WebView2 152+ 强制 CSS 继承

`WebView2Feedback#5696`（closed）：WebView2 v152+ 对 `app-region: drag` 强制 CSS 继承，可能产生意外拖动区。本机运行时 **158**，在此版本之后。

**影响**：如果 `app-region: drag` 继承到子元素，Apple Music 页面内部可能出现意外可拖区域。

**处置**：注入时在拖动区内所有子元素上显式写 `app-region: no-drag`，避免继承扩散。实现后验证 Apple Music 页面内部没有意外拖动。

---

## 验收标准

### 数值（DOM 探针，我来验证）

| # | 条件 |
|---|---|
| A1 | 普通窗口：`document.documentElement.scrollHeight === clientHeight` |
| A2 | 最大化窗口：同上 |
| A3 | `getComputedStyle(document.documentElement).paddingTop === "32px"` |
| A4 | `body.getBoundingClientRect().bottom <= innerHeight` |
| A5 | `#__shell_titlebar` 存在且 `getBoundingClientRect().height === 32` |
| A6 | `#__shell_controls` 有 3 个 button，总宽 138px，位于视口右侧 |
| A7 | 最大化后 `#__shell_max` 的 `aria-label === "还原"`；还原后 `=== "最大化"` |

### 视觉（用户确认）

| # | 条件 |
|---|---|
| V1 | 底部播放条（进度条、播放按钮）完整可见，没有被切掉 |
| V2 | 顶部右上角三个按钮常显，图形清晰 |
| V3 | 鼠标移到按钮上有悬停背景，关闭按钮悬停变红 |
| V4 | 拖动顶部 32px 能移动窗口 |
| V5 | Apple Music 页面内部没有意外的可拖区域 |

### 功能（用户确认）

| # | 条件 |
|---|---|
| F1 | 三个按钮功能正确（最小化 / 最大化切换 / 缩托盘）|
| F2 | 托盘菜单有「刷新页面」，点击后页面重新加载 |
| F3 | 托盘菜单分隔线显示正常 |
| F4 | 双击标题栏能最大化/还原 |
| F5 | 最大化后图标变成「还原」样式 |
| F6 | 任务栏、Alt+Tab、资源管理器、托盘四处都显示红底 Apple Music 图标 |

---

## 留给实现者的决定

1. **SVG 的 stroke 用 `currentColor` 还是硬编码白色**。推荐 `currentColor`，配合 `color: rgba(255,255,255,.9)`，悬停时关闭按钮能自然变白。
2. **`WindowEvent::Resized` 里怎么判断最大化状态**。`window.is_maximized()` 可用，但 Resized 触发频繁，需要缓存上一次的值避免每帧注入 JS。
3. **`set_maximized_state` 的幂等性**。重复注入同一状态不应产生视觉闪烁，可以在 JS 侧比较当前 `aria-label` 再决定是否改。
4. **`shell.js` 里是否保留 `window.__shell_toast`**。现有 `show_toast` 用于提示 WebView2 版本过旧，应保留。
---

## 任务栏与 exe 图标

### 现状（v0.1.0 的问题）

用户截图显示任务栏是 Windows 默认白色窗口图标。原因有两层，都要修：

1. **exe 没有嵌入图标资源**。项目没有 `build.rs`，`Cargo.toml` 里也没有 `winres` / `embed-resource`。
   `[System.Drawing.Icon]::ExtractAssociatedIcon(exe)` 返回的是 Windows 兜底的 32×32 默认图标，不是我们自己的。
2. **窗口没设图标**。`src/window.rs` 的 `WindowBuilder` 链里没有 `with_window_icon`，`Window` 也没有 `set_window_icon`。
   即使 exe 有图标，任务栏按钮读的是窗口图标（`WM_SETICON`），不是 exe 资源。

现有 `assets/` 只有一个 32×32 的深色圆托盘图标（`tray-icon.png` / `tray-icon.rgba`），与任务栏无关。

### 图标选择

用旧项目 `apple-music-desktop` 的红底图标：

| 文件 | 尺寸 | 用途 |
|---|---|---|
| `D:\Atlas\dsh\apple-music-desktop\resources\favicon-180.png` | 180×180 | **主源**，红粉渐变圆角方块 + 白色双音符 |
| `D:\Atlas\dsh\apple-music-desktop\resources\favicon-32.png` | 32×32 | 16/32 档的原始像素 |

选它而不是 `music.apple.com` 的官方 favicon（白底黑音符），因为：

- 红底是 Apple Music 的品牌形象，深色任务栏上辨识度远高于白方块
- 白方块在深色任务栏上就是一块亮斑，第一眼不像是音乐应用
- 用户明确选了红底（Q27b）

官方白底图标已下载留档在 `assets/apple-official/`（`favicon.ico` 含 16/32/48 三档，`apple-touch-icon.png` 180×180），备用但不采用。

### 尺寸清单

| 尺寸 | 来源 | 用途 |
|---|---|---|
| 16×16 | 从 180 缩放 | 小图标视图、Alt+Tab 小图 |
| 24×24 | 从 180 缩放 | 任务栏（小任务栏 / 125% DPI）|
| 32×32 | `favicon-32.png` 原图 | 任务栏（标准）、Alt+Tab |
| 48×48 | 从 180 缩放 | 大图标、开始菜单 |
| 256×256 | 从 180 双线性放大 1.42 倍 | 资源管理器「超大图标」|

256 那一档是 180 放大来的，会略糊，但只在资源管理器超大图标视图可见，日常任务栏用 24/32，都清晰。

### 实现方式

#### 1. 生成 ICO（一次性脚本）

用 Node 写一个 `scripts/build-icon.cjs`（放仓库里，可复现）：

- 读 `favicon-180.png` 与 `favicon-32.png`
- 用纯 JS 解码 PNG（或直接读 RGBA 数组），对每个目标尺寸做双线性缩放
- 按 ICO 格式打包（ICONDIR + ICONDIRENTRY × 5 + PNG 数据段）
- 输出 `assets/app.ico`

ICO 的每一项用 PNG 压缩存储（Vista 起支持），256×256 尤其需要，否则未压缩的 256 会占 256KB。

同时输出 `assets/app-32.rgba`（32×32×4 的裸 RGBA），供 `Icon::from_rgba` 用。

#### 2. 嵌入 exe（`build.rs`）

```toml
[build-dependencies]
embed-resource = "3"
```

```rust
// build.rs
fn main() {
    #[cfg(windows)]
    {
        embed_resource::compile("app.rc", embed_resource::NONE);
    }
}
```

`embed_resource::NONE` 表示不生成额外的 manifest 资源，只编译我们给的 `.rc`。

`app.rc` 内容只有一行：

```rc
IDI_ICON1 ICON "assets/app.ico"
```

**注意**：`app.rc` 里的路径相对于 `app.rc` 所在目录（项目根），不是 `build.rs` 的工作目录。

#### 3. 设置窗口图标（`src/window.rs`）

```rust
const APP_ICON_RGBA: &[u8] = include_bytes!("../assets/app-32.rgba");
const APP_ICON_SIZE: u32 = 32;

let icon = tao::window::Icon::from_rgba(APP_ICON_RGBA.to_vec(), APP_ICON_SIZE, APP_ICON_SIZE)
    .map_err(|e| AppError::Icon(e.to_string()))?;

WindowBuilder::new()
    .with_window_icon(Some(icon))
    // ...
```

`AppError` 需要加一个 `Icon(String)` 变体。

#### 4. 托盘图标（`src/tray.rs`）

把 `TRAY_ICON_RGBA` 从现有深色圆图标换成 `app-32.rgba` 同一份数据。
托盘图标用 32×32 就够（Windows 通知区域最大显示 24×24 逻辑像素，高 DPI 时用 32）。

### 验证标准

| # | 条件 | 验证方式 |
|---|---|---|
| I1 | `ExtractAssociatedIcon(exe)` 返回的不是默认图标，且像素内容与红底图标一致 | 脚本比对 |
| I2 | `app.ico` 含 5 个尺寸（16/24/32/48/256）| 解析 ICONDIR |
| I3 | 任务栏按钮显示红底图标 | 用户肉眼 |
| I4 | Alt+Tab 切换器显示红底图标 | 用户肉眼 |
| I5 | 资源管理器里 exe 显示红底图标 | 用户肉眼 |
| I6 | 托盘通知区显示红底图标 | 用户肉眼 |
| I7 | 256×256 档在资源管理器「超大图标」视图不崩、能显示 | 用户肉眼 |

### 风险

#### R5. `embed-resource` 需要 `rc.exe`

`embed-resource` 在 Windows 上调用 Windows SDK 的 `rc.exe` 编译 `.rc`。本机已装 VS Build Tools 2022（含 Windows SDK 10.0.26100.0），`rc.exe` 在：

```
C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\rc.exe
```

`embed-resource` 会自动找 SDK 路径，但如果没有 `vcvarsall.bat` 环境，可能需要手动指定。**第一次编译失败时先检查这个。**

#### R6. 180→256 放大的质量

双线性放大 1.42 倍，边缘会有轻微模糊。可接受，因为 256 只在超大图标视图用。如果用户觉得糊，后续可以用 SVG 重画（不在本次范围）。

#### R7. 托盘图标 32×32 在 200% DPI 下可能偏小

Windows 通知区域在高 DPI 下用 32×32 逻辑像素渲染。本机 DPI 1.5，托盘显示 32×32 物理像素 = 21×21 逻辑，可能略小。

如果实测偏小，改用 `app-48.rgba`。**这个先按 32 做，实测后再定。**