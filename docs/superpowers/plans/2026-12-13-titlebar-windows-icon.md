# Windows 风格顶部栏与任务栏图标 实现计划

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 把 macOS 风格红绿灯换成 Windows 风格右上角窗口按钮，修掉注入 padding 造成的 40px 底部裁剪，并给 exe / 窗口 / 托盘装上 Apple Music 红底图标。

**Architecture:** 三个独立关注点。(1) 注入层：`shell.css` / `shell.js` 重写为 32px 标题栏 + 46×32 按钮，`html` 的 padding 配 `box-sizing: border-box` 消除溢出。(2) 事件层：`app.rs` 加 `TrayCmd::Reload`，`main.rs` 在最大化切换和 `WindowEvent::Resized` 后同步图标。(3) 资源层：Node 脚本从 180×180 PNG 生成 5 档 ICO 与 32×32 RGBA，`build.rs` 用 `embed-resource` 嵌入 exe，`tao::window::Icon::from_rgba` 设窗口图标。

**Tech Stack:** Rust 1.100 / wry 0.58.2 / tao 0.38 / tray-icon 0.28 / muda 0.22 / embed-resource 3 / Node（仅构建期脚本，不引入运行时依赖）

**Spec:** `docs/superpowers/specs/2026-12-13-titlebar-windows-style-design.md`

## Global Constraints

- 标题栏高度 **32px**，按钮 **46×32px**，ICO 尺寸 **16/24/32/48/256**
- 图标源：`D:\Atlas\dsh\apple-music-desktop\resources\favicon-180.png`（180×180）
- `html` 必须同时有 `padding-top: 32px !important`、`box-sizing: border-box !important`、`height: 100% !important` —— 三个属性缺一即退回 40px 裁剪 bug
- 按钮图形用**内联 SVG**，不用 Unicode 字符，不引入图标库
- 按钮 `aria-label` 用中文：`最小化` / `最大化` / `还原` / `关闭`
- 关闭按钮语义不变：缩到托盘，不退出进程
- 所有面向用户的文案用中文
- 提交前 `cargo test` 全绿且 `cargo build` 零警告

## Review Focus

1. **`html` 的 box-sizing 与 height 是否同时生效** —— 少一个属性，`scrollHeight` 就会比 `clientHeight` 大 32px，底部内容再次被切。这是本次唯一的「一个属性写错就完全无效」的修复。
2. **`app-region: drag` 的 CSS 继承扩散** —— WebView2 152+ 会把 `app-region` 继承给子元素（`WebView2Feedback#5696`），可能导致 Apple Music 页面内部出现意外可拖区域。拖动区子元素必须显式 `no-drag`。
3. **最大化状态同步的两条路径** —— `ToggleMaximize` 命令和 `WindowEvent::Resized` 都能触发最大化，只挂一条会导致双击标题栏或 Win+↑ 之后图标不更新。
4. **exe 图标资源是否真的嵌入** —— `ExtractAssociatedIcon` 在没有图标资源时返回 Windows 兜底默认图标而不报错，必须比对像素内容才能确认，不能只看「有返回值」。
5. **托盘图标在 150% DPI 下是否偏小** —— 32×32 物理像素在 1.5 倍缩放下渲染为 21×21 逻辑像素，可能糊或偏小。

## File Structure

| 文件 | 动作 | 职责 |
|---|---|---|
| `src/shell.css` | 重写 | 注入的样式：`html` 修正、32px 标题栏、46×32 按钮、toast |
| `src/shell.js` | 重写 | 注入的脚本：SVG 按钮、右上角布局、`setMaximized` 全局函数 |
| `src/inject.rs` | 修改 | 常量改为标题栏相关；占位符替换逻辑更新；测试更新 |
| `src/app.rs` | 修改 | `TrayCmd` 加 `Reload` |
| `src/tray.rs` | 修改 | 菜单加分隔线与「刷新页面」；图标数据源换成 `app-32.rgba` |
| `src/main.rs` | 修改 | `Reload` 分支；最大化后同步图标；`Resized` 同步 |
| `src/webview.rs` | 修改 | 新增 `set_maximized_state` |
| `src/window.rs` | 修改 | `with_window_icon`（仅 `create()` 内，不动缩放逻辑）|
| `src/error.rs` | 修改 | 新增 `Icon(String)` 变体 |
| `Cargo.toml` | 修改 | 加 `[build-dependencies] embed-resource = "3"` |
| `build.rs` | 新建 | `embed_resource::compile("app.rc", NONE)` |
| `app.rc` | 新建 | `IDI_ICON1 ICON "assets/app.ico"` |
| `scripts/build-icon.cjs` | 新建 | 从 180×180 生成 `assets/app.ico` + `assets/app-32.rgba` |
| `assets/app.ico` | 新建（脚本产物）| 5 档 ICO |
| `assets/app-32.rgba` | 新建（脚本产物）| 32×32×4 裸 RGBA |

---

## Task 1: 修底部 40px 裁剪

**Files:**
- Modify: `src/shell.css:1`
- Modify: `src/inject.rs`（常量与测试）
- Test: `src/inject.rs` 的 `#[cfg(test)] mod tests`

**Interfaces:**
- Consumes: 无
- Produces: `inject::TITLEBAR_HEIGHT: u32 = 32`（替代 `DRAG_REGION_HEIGHT: u32 = 40`）

这是独立可验证的一步：改完后 `scrollHeight === clientHeight`，与按钮样式无关。先做它，因为它是用户报告的实际 bug。

- [ ] **Step 1: 写失败测试**

在 `src/inject.rs` 的 tests 模块里，替换 `script_sets_padding_top` 为：

```rust
/// 回归：padding 必须配 box-sizing:border-box + height:100%，
/// 否则 body 会被推下 32px 而高度不变，底部溢出被 overflow:hidden 锁死。
#[test]
fn padding_does_not_overflow() {
    let s = initialization_script();
    assert!(s.contains("padding-top: 32px"), "标题栏高度必须是 32px");
    assert!(s.contains("box-sizing: border-box"), "必须让 padding 计入高度");
    assert!(s.contains("height: 100%"), "必须显式设高度，否则 body 仍溢出");
}
```

同时把 `no_placeholder_left` 里的 `"40"` 相关断言改掉，并新增：

```rust
#[test]
fn titlebar_height_is_32() {
    assert_eq!(TITLEBAR_HEIGHT, 32);
}
```

- [ ] **Step 2: 运行测试，确认失败**

```powershell
cd D:\Atlas\dsh\apple-music-rs
cargo test inject 2>&1 | Select-String "test result|error"
```

预期：编译错误 `cannot find value TITLEBAR_HEIGHT`，或断言失败（当前 CSS 是 `padding-top: 40px`）。

- [ ] **Step 3: 改 `src/shell.css` 第一行**

把第 1 行：

```css
      html { padding-top: __H__px !important; box-sizing: border-box; }
```

改为：

```css
      html {
        padding-top: __H__px !important;
        box-sizing: border-box !important;
        height: 100% !important;
      }
```

**注意 `!important` 的位置**：Apple Music 自己的样式表里有 `html { height: auto }` 之类的规则，不加 `!important` 会被覆盖。

- [ ] **Step 4: 改 `src/inject.rs` 的常量**

```rust
pub const TITLEBAR_HEIGHT: u32 = 32;
```

把所有 `DRAG_REGION_HEIGHT` 引用改成 `TITLEBAR_HEIGHT`。

- [ ] **Step 5: 运行测试，确认通过**

```powershell
cargo test inject 2>&1 | Select-String "test result"
```

预期：`test result: ok. N passed; 0 failed`。

- [ ] **Step 6: 实测验证 `scrollHeight === clientHeight`**

在 `src/main.rs` 的 `UserEvent::Inject` 分支里，`cfg!(debug_assertions)` 那段探针改成读：

```rust
"JSON.stringify({scrollH:document.documentElement.scrollHeight,clientH:document.documentElement.clientHeight,pad:getComputedStyle(document.documentElement).paddingTop,bodyBottom:Math.round(document.body.getBoundingClientRect().bottom),vh:innerHeight})"
```

启动并读日志：

```powershell
Get-Process -Name "apple-music-rs","msedgewebview2" -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Seconds 2
$env:PATH = "$env:USERPROFILE\.cargo\bin;" + $env:PATH
Set-Location "D:\Atlas\dsh\apple-music-rs"
cargo build 2>&1 | Select-Object -Last 1
$out = "D:\Atlas\dsh\apple-music-rs\docs\reports\task1-overflow.log"
Remove-Item $out -ErrorAction SilentlyContinue
$res = Invoke-CimMethod -ClassName Win32_Process -MethodName Create -Arguments @{ CommandLine = "cmd /c `"D:\Atlas\dsh\apple-music-rs\target\debug\apple-music-rs.exe 2>`"$out`"`""; CurrentDirectory = "D:\Atlas\dsh\apple-music-rs" }
Start-Sleep -Seconds 22
Get-Content $out | Select-String "amrs-dom"
Get-Process -Name "apple-music-rs","msedgewebview2" -ErrorAction SilentlyContinue | Stop-Process -Force
```

**判据：`scrollH` 必须等于 `clientH`。** 若 `scrollH` 仍比 `clientH` 大 32，说明 `height: 100%` 没生效，检查是否被 Apple 的样式覆盖。

- [ ] **Step 7: 提交**

```powershell
git add src/shell.css src/inject.rs src/main.rs
git commit -m "fix: eliminate 32px bottom clipping caused by injected padding"
```

---

## Task 2: 标题栏与 Windows 风格按钮

**Files:**
- Rewrite: `src/shell.css`（标题栏、按钮样式）
- Rewrite: `src/shell.js`（SVG 按钮、右上角布局、`setMaximized`）
- Modify: `src/inject.rs`（常量、占位符、测试）
- Test: `src/inject.rs` tests

**Interfaces:**
- Consumes: `inject::TITLEBAR_HEIGHT`（Task 1）
- Produces:
  - `inject::BUTTON_WIDTH: u32 = 46`
  - `inject::BUTTON_HEIGHT: u32 = 32`
  - 页面全局函数 `window.__shell_set_maximized(isMax: boolean)`
  - DOM 元素 `#__shell_titlebar`（拖动区）与 `#__shell_controls`（按钮容器，内含 3 个 `<button>`）
  - 按钮 class：`__shell-min` / `__shell-max` / `__shell-close`

- [ ] **Step 1: 写失败测试**

在 `src/inject.rs` tests 里替换/新增：

```rust
#[test]
fn titlebar_uses_windows_sizes() {
    assert_eq!(BUTTON_WIDTH, 46);
    assert_eq!(BUTTON_HEIGHT, 32);
    let s = initialization_script();
    assert!(s.contains("width: 46px"), "按钮宽度必须是 Windows 标准的 46px");
    assert!(s.contains("height: 32px"), "按钮高度必须等于标题栏高度");
}

#[test]
fn buttons_are_svg_not_text() {
    let s = initialization_script();
    assert!(s.contains("<svg"), "按钮必须用内联 SVG");
    assert!(s.contains("currentColor"), "SVG 必须用 currentColor 以便悬停变色");
}

#[test]
fn titlebar_is_drag_region_with_nodrag_buttons() {
    let s = initialization_script();
    assert!(s.contains("#__shell_titlebar"), "必须有标题栏容器");
    assert!(s.contains("app-region: drag"), "标题栏必须可拖动");
    assert!(s.contains("app-region: no-drag"), "按钮容器必须 no-drag");
}

#[test]
fn close_button_hover_is_red() {
    let s = initialization_script();
    assert!(s.contains("#c42b1c"), "关闭按钮悬停必须是 Windows 标准红");
}

#[test]
fn exposes_set_maximized_hook() {
    let s = initialization_script();
    assert!(s.contains("__shell_set_maximized"), "必须暴露图标切换函数给 Rust 调用");
}

#[test]
fn buttons_are_always_visible() {
    let s = initialization_script();
    assert!(!s.contains("opacity: 0"), "按钮必须常显，不能有 opacity:0");
    assert!(!s.contains("visibility: hidden"), "按钮必须常显");
}
```

删除已失效的测试：`hidden_controls_do_not_catch_clicks`（按钮现在常显，不再需要）、`script_contains_all_three_buttons` 保留但改断言方式。

- [ ] **Step 2: 运行测试，确认失败**

```powershell
cargo test inject 2>&1 | Select-String "test result|error\["
```

预期：编译错误（`BUTTON_WIDTH` 未定义）或断言失败（当前是 12px 圆点、`opacity: 0`）。

- [ ] **Step 3: 重写 `src/shell.css`**

完整内容：

```css
      html {
        padding-top: __H__px !important;
        box-sizing: border-box !important;
        height: 100% !important;
      }

      /* 标题栏：32px 高，整条可拖动，按钮在右侧 */
      #__shell_titlebar {
        position: fixed; top: 0; left: 0; right: 0; height: __H__px;
        display: flex; justify-content: flex-end; align-items: stretch;
        app-region: drag; -webkit-app-region: drag;
        z-index: 2147483646;
        background: transparent;
      }

      /* 按钮容器：不吃拖动，避免点按钮变成拖窗口 */
      #__shell_controls {
        display: flex;
        app-region: no-drag; -webkit-app-region: no-drag;
      }

      /* Windows 11 标准窗口按钮 */
      #__shell_controls button {
        width: __BW__px; height: __BH__px;
        border: none; padding: 0; margin: 0;
        background: transparent;
        color: rgba(255,255,255,.9);
        display: flex; align-items: center; justify-content: center;
        cursor: default;
        app-region: no-drag; -webkit-app-region: no-drag;
      }
      #__shell_controls button:hover { background: rgba(255,255,255,.06); }
      #__shell_controls button:active { background: rgba(255,255,255,.10); }
      #__shell_controls .__shell-close:hover { background: #c42b1c; color: #fff; }
      #__shell_controls .__shell-close:active { background: #b02a1a; color: #fff; }
      #__shell_controls svg { width: 10px; height: 10px; display: block; }
      #__shell_controls svg path { stroke: currentColor; fill: none; stroke-width: 1; }
      /* 最大化图标的两个矩形需要填充 */
      #__shell_controls svg .__shell-fill { fill: currentColor; stroke: none; }

      /* 页面内所有子元素禁止继承拖动属性（WebView2 152+ 会继承） */
      #__shell_titlebar * {
        app-region: no-drag; -webkit-app-region: no-drag;
      }

      #__shell_toast {
        position: fixed; bottom: 24px; left: 50%; transform: translateX(-50%);
        background: rgba(30,30,30,.95); color: #fff; padding: 10px 16px;
        border-radius: 8px; font: 13px system-ui; display: none;
        z-index: 2147483647; max-width: 80vw;
      }
```

- [ ] **Step 4: 重写 `src/shell.js`**

完整内容（注意 SVG 用 `viewBox="0 0 10 10"`，路径按 Windows 11 比例）：

```javascript
(function () {
  var ICONS = {
    min: '<svg viewBox="0 0 10 10"><path d="M0 5 H10"/></svg>',
    max: '<svg viewBox="0 0 10 10"><path d="M0.5 0.5 H9.5 V9.5 H0.5 Z"/></svg>',
    restore: '<svg viewBox="0 0 10 10"><path d="M2.5 2.5 H9.5 V9.5 H2.5 Z"/><path d="M0.5 0.5 H7.5 V1.5"/><path d="M0.5 0.5 V7.5 H1.5"/></svg>',
    close: '<svg viewBox="0 0 10 10"><path d="M0 0 L10 10 M10 0 L0 10"/></svg>'
  };

  function mount() {
    if (document.getElementById('__shell_titlebar')) return;
    var root = document.documentElement;
    if (!root) return;

    var style = document.createElement('style');
    style.id = '__shell_style';
    style.textContent = '__CSS__';
    root.appendChild(style);

    var bar = document.createElement('div');
    bar.id = '__shell_titlebar';

    var box = document.createElement('div');
    box.id = '__shell_controls';

    [ ['min', '最小化', ICONS.min],
      ['max', '最大化', ICONS.max],
      ['close', '关闭', ICONS.close]
    ].forEach(function (spec) {
      var b = document.createElement('button');
      b.className = '__shell-' + spec[0];
      b.setAttribute('aria-label', spec[1]);
      b.innerHTML = spec[2];
      b.addEventListener('click', function () {
        window.ipc.postMessage(JSON.stringify({ cmd: spec[0] }));
      });
      box.appendChild(b);
    });

    bar.appendChild(box);
    root.appendChild(bar);

    var toast = document.createElement('div');
    toast.id = '__shell_toast';
    root.appendChild(toast);

    // Rust 侧在最大化状态变化时调用，切换 □ / ❐
    window.__shell_set_maximized = function (isMax) {
      var btn = document.querySelector('.__shell-max');
      if (!btn) return;
      var want = isMax ? '还原' : '最大化';
      if (btn.getAttribute('aria-label') === want) return;  // 幂等
      btn.setAttribute('aria-label', want);
      btn.innerHTML = isMax ? ICONS.restore : ICONS.max;
    };

    window.__shell_toast = function (msg) {
      toast.textContent = msg;
      toast.style.display = 'block';
      setTimeout(function () { toast.style.display = 'none'; }, 6000);
    };
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', mount);
  } else {
    mount();
  }
})();
```

**注意 `cmd` 的取值**：`min` / `max` / `close` 必须与 `src/ipc.rs` 的 `IpcCommand` 解析一致。先读 `src/ipc.rs` 确认，若不一致以 `ipc.rs` 为准。

- [ ] **Step 5: 更新 `src/inject.rs`**

```rust
pub const TITLEBAR_HEIGHT: u32 = 32;
pub const BUTTON_WIDTH: u32 = 46;
pub const BUTTON_HEIGHT: u32 = 32;

pub fn initialization_script() -> String {
    let css = include_str!("shell.css")
        .replace("__H__", &TITLEBAR_HEIGHT.to_string())
        .replace("__BW__", &BUTTON_WIDTH.to_string())
        .replace("__BH__", &BUTTON_HEIGHT.to_string());

    include_str!("shell.js").replace("__CSS__", &css)
}
```

删除 `CONTROLS_LEFT` / `CONTROLS_TOP` / `BUTTON_SIZE` / `BUTTON_GAP`（红绿灯时代的常量，已无用）。

更新 `no_placeholder_left` 的占位符列表为 `["__CSS__", "__H__", "__BW__", "__BH__"]`。

- [ ] **Step 6: 运行测试，确认通过**

```powershell
cargo test 2>&1 | Select-String "test result"
cargo build 2>&1 | Select-String "warning:" | Measure-Object | Select -ExpandProperty Count
```

预期：测试全绿，警告数 0。

- [ ] **Step 7: 实测验证 DOM 结构**

把 `src/main.rs` 的探针改成：

```rust
"JSON.stringify({scrollH:document.documentElement.scrollHeight,clientH:document.documentElement.clientHeight,barH:document.getElementById('__shell_titlebar')?document.getElementById('__shell_titlebar').getBoundingClientRect().height:0,btnCount:document.querySelectorAll('#__shell_controls button').length,btnW:document.querySelector('#__shell_controls button')?document.querySelector('#__shell_controls button').getBoundingClientRect().width:0,maxLabel:document.querySelector('.'+String.fromCharCode(95,95,115,104,101,108,108,45,109,97,120)')?document.querySelector('.'+String.fromCharCode(95,95,115,104,101,108,108,45,109,97,120)').getAttribute('aria-label'):''})"
```

> 上面那串 `String.fromCharCode` 是为了避免 JS 字符串里出现会被 Rust `format!` 误解析的字符；实现时可以直接用普通字符串拼接，只要最终 JS 正确即可。

启动并读日志，判据：
- `scrollH === clientH`（Task 1 仍成立）
- `barH === 32`
- `btnCount === 3`
- `btnW === 46`
- `maxLabel === "最大化"`

```powershell
Get-Process -Name "apple-music-rs","msedgewebview2" -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Seconds 2
$env:PATH = "$env:USERPROFILE\.cargo\bin;" + $env:PATH
Set-Location "D:\Atlas\dsh\apple-music-rs"
cargo build 2>&1 | Select-Object -Last 1
$out = "D:\Atlas\dsh\apple-music-rs\docs\reports\task2-dom.log"
Remove-Item $out -ErrorAction SilentlyContinue
$res = Invoke-CimMethod -ClassName Win32_Process -MethodName Create -Arguments @{ CommandLine = "cmd /c `"D:\Atlas\dsh\apple-music-rs\target\debug\apple-music-rs.exe 2>`"$out`"`""; CurrentDirectory = "D:\Atlas\dsh\apple-music-rs" }
Start-Sleep -Seconds 22
Get-Content $out | Select-String "amrs-dom"
Get-Process -Name "apple-music-rs","msedgewebview2" -ErrorAction SilentlyContinue | Stop-Process -Force
```

- [ ] **Step 8: 提交**

```powershell
git add src/shell.css src/shell.js src/inject.rs src/main.rs
git commit -m "feat: replace macOS traffic lights with Windows-style titlebar buttons"
```

---

## Task 3: 最大化图标同步

**Files:**
- Modify: `src/webview.rs`（新增 `set_maximized_state`）
- Modify: `src/main.rs`（`ToggleMaximize` 分支 + `WindowEvent::Resized`）
- Test: `src/webview.rs` tests

**Interfaces:**
- Consumes: `window.__shell_set_maximized`（Task 2）
- Produces: `webview::set_maximized_state(webview: &WebView, is_max: bool)`

- [ ] **Step 1: 写失败测试**

在 `src/webview.rs` tests 里新增：

```rust
#[test]
fn maximized_state_script_calls_hook() {
    let js = maximized_state_script(true);
    assert!(js.contains("__shell_set_maximized"), "必须调用页面里的钩子");
    assert!(js.contains("true"), "true 时必须传 true");
}

#[test]
fn restored_state_script_passes_false() {
    let js = maximized_state_script(false);
    assert!(js.contains("false"), "false 时必须传 false");
}
```

- [ ] **Step 2: 运行测试，确认失败**

```powershell
cargo test webview 2>&1 | Select-String "test result|error\["
```

预期：`cannot find function maximized_state_script`。

- [ ] **Step 3: 实现**

在 `src/webview.rs` 加：

```rust
/// 生成调用页面钩子的 JS。抽成纯函数便于测试。
pub fn maximized_state_script(is_max: bool) -> String {
    format!(
        "window.__shell_set_maximized && window.__shell_set_maximized({is_max});"
    )
}

/// 通知页面切换最大化图标（□ ↔ ❐）。
pub fn set_maximized_state(webview: &WebView, is_max: bool) {
    let _ = webview.evaluate_script(&maximized_state_script(is_max));
}
```

- [ ] **Step 4: 运行测试，确认通过**

```powershell
cargo test webview 2>&1 | Select-String "test result"
```

- [ ] **Step 5: 接到 `main.rs` 的两条路径**

把 `ToggleMaximize` 分支改成：

```rust
app::WindowCmd::ToggleMaximize => {
    let now_max = !window.is_maximized();
    window.set_maximized(now_max);
    webview::set_maximized_state(&webview, now_max);
}
```

在 `match event` 里新增分支（放在 `WindowEvent::CloseRequested` 之后）：

```rust
Event::WindowEvent {
    event: WindowEvent::Resized(_),
    ..
} => {
    // 双击标题栏、Win+↑、拖到屏幕顶边都可能改变最大化状态，
    // 这些路径不经过 ToggleMaximize，必须单独同步。
    let now = window.is_maximized();
    if now != last_maximized {
        last_maximized = now;
        webview::set_maximized_state(&webview, now);
    }
}
```

并在 `event_loop.run` 之前加 `let mut last_maximized = window.is_maximized();`。

- [ ] **Step 6: 运行全量测试与构建**

```powershell
cargo test 2>&1 | Select-String "test result"
cargo build 2>&1 | Select-String "warning:" | Measure-Object | Select -ExpandProperty Count
```

预期：全绿，0 警告。

- [ ] **Step 7: 实测验证图标切换**

探针读 `aria-label`：

```rust
"JSON.stringify({max:window.is_maximized?1:0,label:document.querySelector('.__shell-max').getAttribute('aria-label')})"
```

手动最大化后读日志，判据：`label === "还原"`；还原后 `label === "最大化"`。

- [ ] **Step 8: 提交**

```powershell
git add src/webview.rs src/main.rs
git commit -m "feat: sync maximize/restore icon on both command and resize paths"
```

---

## Task 4: 托盘菜单加「刷新页面」

**Files:**
- Modify: `src/app.rs`（`TrayCmd::Reload`）
- Modify: `src/tray.rs`（菜单项 + 分隔线）
- Modify: `src/main.rs`（`Reload` 分支）

**Interfaces:**
- Consumes: 无
- Produces: `TrayCmd::Reload`；`webview.reload()` 调用

- [ ] **Step 1: 加枚举变体**

`src/app.rs`：

```rust
pub enum TrayCmd {
    Show,
    Hide,
    Toggle,
    /// 重新加载页面（登录态错乱、页面卡死时用）
    Reload,
    Quit,
}
```

- [ ] **Step 2: 改 `src/tray.rs` 的菜单**

```rust
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};

let show = MenuItem::new("显示窗口", true, None);
let hide = MenuItem::new("隐藏到托盘", true, None);
let reload = MenuItem::new("刷新页面", true, None);
let quit = MenuItem::new("退出", true, None);

let show_id = show.id().clone();
let hide_id = hide.id().clone();
let reload_id = reload.id().clone();
let quit_id = quit.id().clone();

let menu = Menu::new();
menu.append(&show).map_err(|e| AppError::Tray(e.to_string()))?;
menu.append(&hide).map_err(|e| AppError::Tray(e.to_string()))?;
menu.append(&PredefinedMenuItem::separator()).map_err(|e| AppError::Tray(e.to_string()))?;
menu.append(&reload).map_err(|e| AppError::Tray(e.to_string()))?;
menu.append(&quit).map_err(|e| AppError::Tray(e.to_string()))?;
```

事件处理加一条：

```rust
let cmd = if event.id == show_id {
    TrayCmd::Show
} else if event.id == hide_id {
    TrayCmd::Hide
} else if event.id == reload_id {
    TrayCmd::Reload
} else if event.id == quit_id {
    TrayCmd::Quit
} else {
    return;
};
```

- [ ] **Step 3: 加 `main.rs` 分支**

```rust
app::TrayCmd::Reload => {
    let _ = webview.reload();
}
```

若 `WebView::reload()` 签名不匹配，改用 `webview.evaluate_script("location.reload()")`。先查 wry 0.58.2 的 `WebView` 方法确认。

- [ ] **Step 4: 编译并验证**

```powershell
cargo build 2>&1 | Select-String "warning:" | Measure-Object | Select -ExpandProperty Count
cargo test 2>&1 | Select-String "test result"
```

- [ ] **Step 5: 提交**

```powershell
git add src/app.rs src/tray.rs src/main.rs
git commit -m "feat: add reload page to tray menu with separator"
```

---

## Task 5: 生成 ICO 与 RGBA 资源

**Files:**
- Create: `scripts/build-icon.cjs`
- Create: `assets/app.ico`（脚本产物）
- Create: `assets/app-32.rgba`（脚本产物）

**Interfaces:**
- Consumes: `D:\Atlas\dsh\apple-music-desktop\resources\favicon-180.png`、`favicon-32.png`
- Produces: `assets/app.ico`（5 档）、`assets/app-32.rgba`（4096 字节）

这是纯脚本任务，无 Rust 代码，可在 Task 6 之前独立完成并验证。

- [ ] **Step 1: 写脚本**

`scripts/build-icon.cjs` 的职责：

1. 读 `favicon-180.png`，解码为 180×180 RGBA
2. 读 `favicon-32.png`，解码为 32×32 RGBA
3. 对 16/24/48/256 从 180 做双线性缩放；32 用原图
4. 把 5 个尺寸打包成 ICO（每项用 PNG 压缩存储）
5. 输出 `assets/app.ico`
6. 输出 `assets/app-32.rgba`（32×32×4 裸字节）

PNG 解码与编码不引第三方依赖的话，用 Node 内置 `zlib` 手写 PNG 编解码（IHDR/IDAT/IEND）。若嫌复杂，允许 `npm i --no-save pngjs` 仅构建期使用，**但不写进 `package.json`**。

ICO 格式：

```
ICONDIR:  reserved(2)=0, type(2)=1, count(2)=5
ICONDIRENTRY × 5:
  width(1), height(1), colorCount(1)=0, reserved(1)=0,
  planes(2)=1, bitCount(2)=32, bytesInRes(4), imageOffset(4)
  // width/height 为 0 表示 256
然后依次是各图像的 PNG 数据
```

- [ ] **Step 2: 运行脚本**

```powershell
cd D:\Atlas\dsh\apple-music-rs
node scripts/build-icon.cjs
```

- [ ] **Step 3: 验证产物**

```powershell
$ico = [System.IO.File]::ReadAllBytes("D:\Atlas\dsh\apple-music-rs\assets\app.ico")
$count = [BitConverter]::ToUInt16($ico, 4)
"图像数量: $count"
for ($i = 0; $i -lt $count; $i++) {
  $off = 6 + $i * 16
  $w = if ($ico[$off] -eq 0) { 256 } else { $ico[$off] }
  $h = if ($ico[$off+1] -eq 0) { 256 } else { $ico[$off+1] }
  Write-Output "  ${w}x${h}"
}
"rgba 大小: " + (Get-Item "D:\Atlas\dsh\apple-music-rs\assets\app-32.rgba").Length
```

**判据**：图像数量 5，尺寸依次含 16/24/32/48/256，rgba 大小 4096。

- [ ] **Step 4: 视觉确认**

用 `read_image` 看 `assets/app.ico` 或用 PowerShell 提取其中一档存成 PNG 再看，确认是红底图标。

- [ ] **Step 5: 提交**

```powershell
git add scripts/build-icon.cjs assets/app.ico assets/app-32.rgba
git commit -m "feat: generate multi-size ICO and RGBA from red Apple Music icon"
```

---

## Task 6: 嵌入 exe 图标并设置窗口图标

**Files:**
- Create: `build.rs`
- Create: `app.rc`
- Modify: `Cargo.toml`
- Modify: `src/window.rs`（`create()` 加 `with_window_icon`）
- Modify: `src/error.rs`（`Icon` 变体）

**Interfaces:**
- Consumes: `assets/app.ico`、`assets/app-32.rgba`（Task 5）
- Produces: `window::create()` 返回带图标的 `Window`

- [ ] **Step 1: 加依赖**

`Cargo.toml`：

```toml
[build-dependencies]
embed-resource = "3"
```

- [ ] **Step 2: 写 `app.rc`**

```rc
IDI_ICON1 ICON "assets/app.ico"
```

- [ ] **Step 3: 写 `build.rs`**

```rust
fn main() {
    #[cfg(windows)]
    {
        embed_resource::compile("app.rc", embed_resource::NONE);
    }
}
```

- [ ] **Step 4: 编译，确认图标嵌入**

```powershell
cargo build --release 2>&1 | Select-Object -Last 3
```

若报找不到 `rc.exe`，先查：

```powershell
Get-ChildItem "C:\Program Files (x86)\Windows Kits\10\bin" -Recurse -Filter "rc.exe" -ErrorAction SilentlyContinue | Select-Object -First 3 FullName
```

找到后设环境变量 `$env:RC_PATH` 或按 `embed-resource` 文档指定。

验证嵌入：

```powershell
Add-Type -AssemblyName System.Drawing
$ico = [System.Drawing.Icon]::ExtractAssociatedIcon("D:\Atlas\dsh\apple-music-rs\target\release\apple-music-rs.exe")
"尺寸: " + $ico.Width + "x" + $ico.Height
$bmp = $ico.ToBitmap()
$bmp.Save("D:\Atlas\dsh\apple-music-rs\docs\reports\exe-icon.png", [System.Drawing.Imaging.ImageFormat]::Png)
```

用 `read_image` 看 `docs/reports/exe-icon.png`，**必须是红底图标，不能是默认白色窗口图标**。

- [ ] **Step 5: 加 `AppError::Icon`**

`src/error.rs`：

```rust
Icon(String),
```

Display：

```rust
Self::Icon(e) => write!(f, "图标加载失败：{e}"),
```

- [ ] **Step 6: 改 `src/window.rs`**

```rust
const APP_ICON_RGBA: &[u8] = include_bytes!("../assets/app-32.rgba");
const APP_ICON_SIZE: u32 = 32;

pub fn create(event_loop: &EventLoop<crate::app::UserEvent>) -> Result<Window, AppError> {
    let icon = tao::window::Icon::from_rgba(
        APP_ICON_RGBA.to_vec(),
        APP_ICON_SIZE,
        APP_ICON_SIZE,
    )
    .map_err(|e| AppError::Icon(e.to_string()))?;

    WindowBuilder::new()
        .with_title("Apple Music")
        .with_decorations(false)
        .with_window_icon(Some(icon))
        .with_inner_size(LogicalSize::new(DEFAULT_WIDTH, DEFAULT_HEIGHT))
        .with_min_inner_size(LogicalSize::new(MIN_WIDTH, MIN_HEIGHT))
        .with_resizable(true)
        .build(event_loop)
        .map_err(AppError::Window)
}
```

- [ ] **Step 7: 编译并验证任务栏图标**

```powershell
cargo build --release 2>&1 | Select-String "warning:" | Measure-Object | Select -ExpandProperty Count
Get-Process -Name "apple-music-rs","msedgewebview2" -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Seconds 2
$res = Invoke-CimMethod -ClassName Win32_Process -MethodName Create -Arguments @{ CommandLine = "D:\Atlas\dsh\apple-music-rs\target\release\apple-music-rs.exe"; CurrentDirectory = "D:\Atlas\dsh\apple-music-rs" }
Start-Sleep -Seconds 18
"进程存活: " + [bool](Get-CimInstance Win32_Process -Filter "Name='apple-music-rs.exe'" -ErrorAction SilentlyContinue)
```

**判据**：进程存活，任务栏按钮显示红底图标（需用户肉眼确认）。

- [ ] **Step 8: 提交**

```powershell
git add Cargo.toml build.rs app.rc src/window.rs src/error.rs
git commit -m "feat: embed app icon into exe and set window icon"
```

---

## Task 7: 托盘图标换成红底

**Files:**
- Modify: `src/tray.rs`（数据源换成 `app-32.rgba`）
- Delete: `assets/tray-icon.rgba`、`assets/tray-icon.png`（可选，若确认无其他引用）

**Interfaces:**
- Consumes: `assets/app-32.rgba`（Task 5）
- Produces: 托盘显示红底图标

- [ ] **Step 1: 改数据源**

`src/tray.rs`：

```rust
const TRAY_ICON_RGBA: &[u8] = include_bytes!("../assets/app-32.rgba");
const TRAY_ICON_SIZE: u32 = 32;
```

`load_icon()` 不变。

- [ ] **Step 2: 编译并验证**

```powershell
cargo build --release 2>&1 | Select-String "warning:" | Measure-Object | Select -ExpandProperty Count
```

启动后截图托盘区确认（用户肉眼）。

- [ ] **Step 3: 删除旧图标资源**

先确认无引用：

```powershell
Set-Location "D:\Atlas\dsh\apple-music-rs"
Get-ChildItem src -Recurse -Include *.rs | Select-String "tray-icon"
```

无输出才删：

```powershell
Remove-Item assets\tray-icon.png, assets\tray-icon.rgba
```

- [ ] **Step 4: 提交**

```powershell
git add -A
git commit -m "feat: use red Apple Music icon for tray"
```

---

## Task 8: 端到端验证与文档

**Files:**
- Modify: `README.md`
- Create: `docs/reports/20261213-titlebar-verification.md`

**Interfaces:**
- Consumes: Task 1–7 全部
- Produces: 验证报告与更新后的 README

- [ ] **Step 1: 跑全量验证**

```powershell
cd D:\Atlas\dsh\apple-music-rs
cargo test 2>&1 | Select-String "test result"
cargo build --release 2>&1 | Select-String "warning:" | Measure-Object | Select -ExpandProperty Count
"{0:N2} MB" -f ((Get-Item "target\release\apple-music-rs.exe").Length/1MB)
(Get-ChildItem src -Recurse -Include *.rs,*.js,*.css | Get-Content | Measure-Object -Line).Lines
```

记录：测试数、警告数、exe 体积、代码行数。

- [ ] **Step 2: DOM 探针验证 A1–A7**

探针读：

```javascript
JSON.stringify({
  scrollH: document.documentElement.scrollHeight,
  clientH: document.documentElement.clientHeight,
  pad: getComputedStyle(document.documentElement).paddingTop,
  bodyBottom: Math.round(document.body.getBoundingClientRect().bottom),
  vh: innerHeight,
  barH: document.getElementById("__shell_titlebar") ? document.getElementById("__shell_titlebar").getBoundingClientRect().height : 0,
  btnCount: document.querySelectorAll("#__shell_controls button").length,
  controlsRight: document.getElementById("__shell_controls") ? Math.round(innerWidth - document.getElementById("__shell_controls").getBoundingClientRect().right) : -1,
  maxLabel: document.querySelector(".__shell-max") ? document.querySelector(".__shell-max").getAttribute("aria-label") : ""
})
```

判据：
- A1/A2：`scrollH === clientH`（普通窗口与最大化各测一次）
- A3：`pad === "32px"`
- A4：`bodyBottom <= vh`
- A5：`barH === 32`
- A6：`btnCount === 3`，`controlsRight === 0`
- A7：最大化后 `maxLabel === "还原"`，还原后 `=== "最大化"`

- [ ] **Step 3: 图标验证 I1–I7**

```powershell
$ico = [System.IO.File]::ReadAllBytes("D:\Atlas\dsh\apple-music-rs\assets\app.ico")
"ICO 图像数: " + [BitConverter]::ToUInt16($ico, 4)
```

判据：图像数 5。其余 I3–I7 需用户肉眼确认。

- [ ] **Step 4: 写验证报告**

`docs/reports/20261213-titlebar-verification.md` 记录：
- 每项验收标准的实测值
- 哪些通过自动验证，哪些待用户确认
- 截图路径（若有）

- [ ] **Step 5: 更新 README**

改动点：
- 「它是什么」段落：红绿灯 → 右上角 Windows 风格按钮
- 架构表：`shell.css` / `shell.js` 职责描述更新
- 「关键实现细节」：加一条 `html` 的 box-sizing 修正说明
- 已知限制：若 Aero Snap 实测不生效，加一条

- [ ] **Step 6: 提交**

```powershell
git add README.md docs/reports/20261213-titlebar-verification.md
git commit -m "docs: update readme and add titlebar verification report"
```

---

## 依赖关系

```
Task 1 (修裁剪) ──┐
                  ├──> Task 2 (标题栏) ──> Task 3 (图标同步)
Task 5 (生成 ICO) ┤
                  └──> Task 6 (嵌入 exe) ──> Task 7 (托盘)

Task 4 (刷新按钮) 独立，可在任意时刻做
Task 8 (验证) 必须最后
```

Task 5 与 Task 1 无依赖，可并行。Task 2 依赖 Task 1（共用 `TITLEBAR_HEIGHT`）。Task 3 依赖 Task 2（需要 `__shell_set_maximized`）。

---

## 执行方式

计划共 8 个任务。Task 1 与 Task 5 相互独立，Task 2 依赖 Task 1，Task 3 依赖 Task 2，Task 6/7 依赖 Task 5，Task 4 独立。接口耦合主要在 `inject.rs` 的常量与 `shell.js` 的全局钩子，属于同一文件内的连续修改，不适合拆分给不同执行者并行。

**推荐 Native 执行**：任务之间接口耦合紧（`TITLEBAR_HEIGHT`、`__shell_set_maximized`、`app-32.rgba`），且每个任务都有明确的 DOM 探针判据，我自己按顺序做能在上下文里保持这些接口一致。派 subagent 反而要反复交代接口细节。

不过按照 writing-plans 的默认推荐，这个规模（8 个任务、改动集中在 6 个文件）也可以走 Subagent-driven——每个任务一个实现者加一个 reviewer，最彻底但成本高。

**这份计划是否覆盖了你想要的东西？走哪种执行方式？**