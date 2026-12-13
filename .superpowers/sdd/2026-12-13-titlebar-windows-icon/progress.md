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