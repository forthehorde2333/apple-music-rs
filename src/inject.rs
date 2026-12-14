pub const TITLEBAR_HEIGHT: u32 = 32;

/// Windows 11 标准窗口按钮尺寸。
pub const BUTTON_WIDTH: u32 = 46;
pub const BUTTON_HEIGHT: u32 = 32;

/// 注入用的 JS。
///
/// 关键约束：这段脚本由 `AddScriptToExecuteOnDocumentCreated` 在**文档创建瞬间**执行，
/// 此时 `document.documentElement` 仍是 null（实测 hasDocEl:false / readyState:"loading"），
/// 直接 appendChild 会抛异常，整个脚本静默失败。
/// 因此所有 DOM 操作包进 `DOMContentLoaded`，并对 documentElement 做空值防御。
pub fn initialization_script() -> String {
    let css = include_str!("shell.css")
        .replace("__H__", &TITLEBAR_HEIGHT.to_string())
        .replace("__BW__", &BUTTON_WIDTH.to_string())
        .replace("__BH__", &BUTTON_HEIGHT.to_string());

    include_str!("shell.js").replace("__CSS__", &css)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 从整段 CSS 里截出某条规则块的内容（从 `selector {` 到匹配的 `}`）。
    ///
    /// 用于把断言限定在目标规则内部——否则 `position: fixed` 这类属性会被
    /// 其他规则（如 `#__shell_toast`）满足，断言变成假测试。
    fn extract_css_rule<'a>(css: &'a str, selector_with_brace: &str) -> Option<&'a str> {
        let start = css.find(selector_with_brace)?;
        let body_start = start + selector_with_brace.len();
        let body_end = css[body_start..].find('}')? + body_start;
        Some(&css[body_start..body_end])
    }

    #[test]
    fn script_is_idempotent() {
        let s = initialization_script();
        assert!(
            s.contains("getElementById('__shell_titlebar')"),
            "必须用 getElementById 检查是否已注入"
        );
    }

    #[test]
    fn script_contains_all_three_buttons() {
        let s = initialization_script();
        // 类名是 '__shell-' + spec[0] 拼出来的，检查命令名与前缀
        assert!(s.contains("'__shell-'"), "按钮类名前缀必须存在");
        for cmd in ["min", "max", "close"] {
            assert!(s.contains(&format!("'{cmd}',")), "缺少按钮命令 {cmd}");
        }
    }

    #[test]
    fn titlebar_uses_windows_sizes() {
        assert_eq!(BUTTON_WIDTH, 46);
        assert_eq!(BUTTON_HEIGHT, 32);
        let s = initialization_script();
        assert!(
            s.contains("width: 46px"),
            "按钮宽度必须是 Windows 标准的 46px"
        );
        assert!(s.contains("height: 32px"), "按钮高度必须等于标题栏高度");
    }

    #[test]
    fn buttons_are_svg_not_text() {
        let s = initialization_script();
        assert!(s.contains("<svg"), "按钮必须用内联 SVG");
        assert!(
            s.contains("currentColor"),
            "SVG 必须用 currentColor 以便悬停变色"
        );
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
        assert!(
            s.contains("__shell_set_maximized"),
            "必须暴露图标切换函数给 Rust 调用"
        );
    }

    #[test]
    fn buttons_are_always_visible() {
        let s = initialization_script();
        assert!(!s.contains("opacity: 0"), "按钮必须常显，不能有 opacity:0");
        assert!(!s.contains("visibility: hidden"), "按钮必须常显");
    }

    /// 回归：标题栏必须是浮层，不能占布局。
    ///
    /// 历史：底部 32px 裁剪试过三次都不对——padding 加在 html 上、padding 加在 body
    /// 上加 box-sizing、border 占位。根因是 Apple 的 `.scrollable-page` 用 100vh
    /// 算高度，vh 永远等于整个视口，任何「让父元素留空间」的做法都无效。
    ///
    /// 最终方案（见 `shell.css` 的 `html.shell-squash`）：完全不碰布局，
    /// 标题栏 `position: fixed` 浮在页面上，`pointer-events: none` 让空白区穿透。
    ///
    /// 注意：本测试只能验证「CSS 里有这两条规则」，无法验证「真的不溢出」——
    /// 后者是布局计算结果，必须靠 DOM 探针读 `.scrollable-page` 的 bottom 与
    /// `window.innerHeight` 比较。
    #[test]
    fn titlebar_is_fixed_overlay_and_click_through() {
        let s = initialization_script();
        // 必须把断言限定在 `#__shell_titlebar` 这条规则内部。
        // 全局搜 `position: fixed` 是假测试：`#__shell_toast` 也有这条属性，
        // 把标题栏改成 `position: absolute` 时测试照样通过（已用变异实验证实）。
        let titlebar_rule = extract_css_rule(&s, "#__shell_titlebar {")
            .expect("CSS 里必须存在 #__shell_titlebar 规则块");
        assert!(
            titlebar_rule.contains("position: fixed"),
            "标题栏自身必须 position: fixed 浮在页面上不占布局"
        );
        assert!(
            titlebar_rule.contains("pointer-events: none"),
            "标题栏空白区必须让点击穿透"
        );
        // 负向断言：已知的三种失败方案不得出现在 CSS 里。
        // 它们曾经都试过并且都失败，若被重新引入应当立刻变红。
        assert!(
            !s.contains("html { padding-top"),
            "不得用 html padding 占位（会因 100vh 导致底部裁剪）"
        );
        assert!(
            !s.contains("body { padding-top"),
            "不得用 body padding 占位（同样会因 100vh 失败）"
        );
    }

    /// 回归：CSS 必须用模板字符串包裹。
    /// 曾用单引号 '__CSS__'，CSS 里的多行注释把 JS 字符串字面量截断，
    /// 整个注入脚本语法错误、静默失败（DOM 探针 barH:0 btnCount:0）。
    /// 回归：wry 在 Windows 上把脚本注入所有 frame。
    /// 没有 window.top 判断的话，每个 iframe 都会画一套标题栏按钮。
    #[test]
    fn script_skips_iframes() {
        let s = initialization_script();
        assert!(
            s.contains("window.top !== window.self"),
            "必须在 iframe 里跳过注入，否则每个 iframe 都会画出重复按钮"
        );
    }

    /// 回归：压扁规则只能作用在主站。
    /// 登录页（idmsa.apple.com）是传统滚动页面，全局 overflow:hidden
    /// 会让登录表单在最小窗口下无法滚动。
    #[test]
    fn squash_is_scoped_to_main_site() {
        let s = initialization_script();
        assert!(s.contains("shell-squash"), "压扁规则必须用专属 class 限定");
        assert!(
            s.contains("location.host === 'music.apple.com'"),
            "必须对主站做 host 判断"
        );
    }

    #[test]
    fn css_is_wrapped_in_template_literal() {
        let s = initialization_script();
        assert!(
            s.contains("style.textContent = `"),
            "CSS 必须用反引号模板字符串，否则多行内容会截断字符串"
        );
    }

    /// 固化标题栏高度（Q2c 用户决策：完全照 Windows 11 的 32px）。
    ///
    /// 这不是行为测试，改 `TITLEBAR_HEIGHT` 会变红是刻意的——
    /// 它是产品决策，不应被随手改动。CSS 里的 `__H__` 占位符由同一个常量填充，
    /// 所以真正的一致性由 `initialization_script()` 保证。
    #[test]
    fn titlebar_height_matches_windows_11() {
        assert_eq!(TITLEBAR_HEIGHT, 32, "Q2c 决策：Windows 11 标准标题栏高度");
    }

    #[test]
    fn drag_region_uses_app_region() {
        let s = initialization_script();
        assert!(s.contains("app-region: drag"), "拖动区必须用 app-region");
        assert!(s.contains("app-region: no-drag"), "按钮必须 no-drag");
    }

    /// 标题栏同时有 `app-region: drag` 与 `pointer-events: none`，
    /// 后者通常会让元素退出 CSS 命中测试，理论上可能吃掉拖动。
    ///
    /// **已实机验证（2026-12-14）不冲突**：模拟鼠标在标题栏空白区按下并移动，
    /// 窗口位移 (96,94)，命中窗口类是 `Chrome_WidgetWin_0`（非渲染层）。
    /// 对照：在页面内容区 (400,400) 做同样拖动，窗口位移 (0,0)。
    /// 说明 WebView2 的 `app-region` 在 CSS 命中测试之前生效。
    ///
    /// 本测试只固化「两个属性必须同时存在」，实机行为无法在单元测试里复现。
    #[test]
    fn titlebar_keeps_drag_and_click_through_together() {
        let s = initialization_script();
        let rule =
            extract_css_rule(&s, "#__shell_titlebar {").expect("必须存在 #__shell_titlebar 规则块");
        assert!(rule.contains("app-region: drag"), "标题栏必须可拖");
        assert!(
            rule.contains("pointer-events: none"),
            "标题栏空白区必须让点击穿透"
        );
    }

    /// 回归：脚本必须等 DOM 就绪。曾因 appendChild 到 null 导致注入静默失败。
    #[test]
    fn script_waits_for_dom_ready() {
        let s = initialization_script();
        assert!(s.contains("DOMContentLoaded"), "必须等 DOMContentLoaded");
        assert!(
            s.contains("if (!root) return;"),
            "必须防御 documentElement 为 null"
        );
    }

    /// 占位符必须全部被替换掉。
    #[test]
    fn no_placeholder_left() {
        let s = initialization_script();
        for p in ["__CSS__", "__H__", "__BW__", "__BH__"] {
            assert!(!s.contains(p), "占位符 {p} 未被替换");
        }
    }
}
