# 顶部栏改造与任务栏图标 — 验证报告

日期：2026-12-13
规格：`docs/superpowers/specs/2026-12-13-titlebar-windows-style-design.md`
计划：`docs/superpowers/plans/2026-12-13-titlebar-windows-icon.md`

---

## 最终数据

| 指标 | 值 |
|---|---|
| 测试 | **43 passed** |
| 警告 | **0** |
| release exe | **0.75 MB** |
| 代码行数 | 1144（含 shell.js / shell.css / build-icon.cjs）|
| ICO 尺寸 | 16 / 24 / 32 / 48 / 256 |

---

## A. 数值验证（DOM 探针，已通过）

探针读数：
```json
{"scrollH":800,"clientH":800,"pad":"32px","barH":32,
 "btnCount":3,"btnW":46,"btnH":32,"controlsRight":0,
 "maxLabel":"最大化","hasHook":"function"}
```

| # | 条件 | 实测 | 结果 |
|---|---|---|---|
| A1 | 普通窗口 `scrollHeight === clientHeight` | 800 = 800 | ✅ |
| A2 | 最大化窗口同上 | 1392 = 1392 | ✅ |
| A3 | `paddingTop === "32px"` | `32px` | ✅ |
| A4 | `body.bottom <= innerHeight` | 800 <= 800 | ✅ |
| A5 | 标题栏高度 32 | 32 | ✅ |
| A6 | 3 个按钮，贴右边缘 | 3 / 0 | ✅ |
| A7 | 最大化后 `aria-label === "还原"` | 还原 | ✅ |

A2 和 A7 在最大化状态下单独测过一次（`AMRS_PROBE_MAX=1` 临时探针）：
```
[amrs-max] {"maxLabel":"还原","innerH":1392,"scrollH":1392,"clientH":1392}
```

---

## B. 图标验证

| # | 条件 | 实测 | 结果 |
|---|---|---|---|
| I1 | `ExtractAssociatedIcon(exe)` 不是默认图标 | 导出 PNG 确认是红底白音符 | ✅ |
| I2 | `app.ico` 含 5 个尺寸 | 16/24/32/48/256 | ✅ |
| I3 | 任务栏显示红底图标 | 待用户确认 | ⏳ |
| I4 | Alt+Tab 显示红底图标 | 待用户确认 | ⏳ |
| I5 | 资源管理器 exe 显示红底图标 | 待用户确认 | ⏳ |
| I6 | 托盘显示红底图标 | 待用户确认 | ⏳ |
| I7 | 256 档在超大图标视图正常 | 导出 PNG 确认清晰 | ✅ |

窗口图标（`WM_GETICON`）：
- `ICON_SMALL` = 非零，32×32，红底白音符
- `ICON_BIG` = 非零，32×32，红底白音符

**关键发现**：tao 的 `with_window_icon` **只设 `ICON_SMALL`**，任务栏用 `ICON_BIG`。必须额外调 `WindowExtWindows::set_taskbar_icon(Some(icon))` 才生效。第一次只设了 `with_window_icon`，实测 `ICON_BIG = 0`。

---

## C. 待用户肉眼确认

| # | 条件 |
|---|---|
| V1 | 底部播放条完整可见，没有被切掉 |
| V2 | 右上角三个按钮常显，图形清晰 |
| V3 | 鼠标悬停有背景，关闭按钮悬停变红 |
| V4 | 拖动顶部 32px 能移动窗口 |
| V5 | Apple Music 页面内部没有意外可拖区域 |
| F1 | 三个按钮功能正确 |
| F2 | 托盘菜单「刷新页面」可用，分隔线正常 |
| F4 | 双击标题栏能最大化/还原 |
| F5 | 最大化后图标变成还原样式 |
| F6 | 任务栏 / Alt+Tab / 资源管理器 / 托盘四处都是红底图标 |

---

## D. 执行中发现的三个问题（已修）

### 1. 底部裁剪的修法与计划不同

计划写的 `html { padding-top; box-sizing; height }` 失败。根因是 Apple 的 `.body-container` 用 `min-height:100%` 而非 `height:100%`，百分比 `min-height` 解析成父元素 content box，任何「让父元素留空间」的做法都被忽略。最终直接压子容器（`min-height:0 + height:100%`）。

### 2. CSS 必须用模板字符串包裹

`shell.js` 原本写 `style.textContent = '__CSS__';`（单引号）。旧 CSS 是单行的所以没问题，重写后加了多行注释，替换后单引号字符串里出现裸换行 → JS 语法错误 → 整个注入静默失败。改成反引号模板字符串。

加了回归测试 `css_is_wrapped_in_template_literal`。

### 3. 任务栏图标需要 `set_taskbar_icon`

`with_window_icon` 只设 `ICON_SMALL`。任务栏用 `ICON_BIG`，必须额外调 `set_taskbar_icon`。

---

## E. 代码审查后的补充（reviewer2）

整分支审查（commit `81704bd..42cc584`）又发现并修复了 6 条 Important：

1. **iframe 重复标题栏**：wry 把脚本注入所有 frame，加 `window.top !== window.self` 判断。
2. **登录页无法滚动**：全局 `overflow:hidden` 会截断 idmsa/appleid 等滚动页。改成只在主站（`location.host === 'music.apple.com'`）加 `.shell-squash` class，压扁规则全部限定在该 class 下。实测主站仍 `scrollH===clientH===800`。
3. **刷新后图标不同步**：整页导航重建 DOM，在 `Inject` 分支补一次状态同步。
4. **build.rs 吞错误**：`manifest_optional()` + `panic!`，图标资源编译失败会让构建失败，不再静默产出无图标 exe。
5. **图标脚本硬编码路径**：源图拷进仓库 `assets/icon-source/`，`ICON_SRC` 可覆盖。
6. **注释与实现打架**：外链拦截注释改为如实描述。

另修 4 条 Minor（restore 图标、类名限定、rc ID、最小化 flag）。自己还发现并移除了事件循环里阻塞 2 秒的 debug 探针（`ef62170`）。

## F. 遗留风险

| # | 风险 | 处置 |
|---|---|---|
| R1 | 右键拖动区必弹系统菜单，无法关闭 | 接受（Windows 标准行为）|
| R2 | Aero Snap 无官方说明 | 待实测；不生效则记为已知限制 |
| R3 | 边缘缩放依赖父窗口子类化 | 本次未动，若退化单独排查 |
| R4 | `app-region` 在 WebView2 152+ 强制继承 | 已加 `#__shell_titlebar * { no-drag }` |
| R5 | `embed-resource` 需 `rc.exe` | 本机正常，无报错 |
| R6 | 180→256 放大 1.42 倍 | 导出确认清晰，可接受 |
| R7 | 托盘 32×32 在 150% DPI 可能偏小 | 待用户确认 |
| R8 | titlebar 的 drag 区可能盖住 Apple 的 `position:fixed` 顶部元素 | 待实测播放页/搜索页；若遮挡需改方案 |
| R9 | 48/256 档图标缩放未预乘 alpha，有轻微灰蓝边 | alpha 很低，视觉影响小 |
| R10 | ICON_BIG 只有 32×32，150% DPI 任务栏可能发虚 | 待用户确认（同 R7）|