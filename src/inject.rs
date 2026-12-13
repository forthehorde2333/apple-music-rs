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

    /// 回归：底部 32px 裁剪。
    ///
    /// 实测三次才找对：padding 加在 html 上、padding 加在 body 上加 box-sizing、
    /// border 占位，三种都失败，因为 Apple 的 .body-container 用 min-height:100%，
    /// 百分比高度解析成父元素 content box，任何「让父元素留空间」的做法都被忽略。
    /// 唯一有效的是直接压子容器：min-height:0 + height:100%。
    #[test]
    fn padding_does_not_overflow() {
        let s = initialization_script();
        assert!(s.contains("padding-top: 32px"), "标题栏高度必须是 32px");
        assert!(s.contains("box-sizing: border-box"), "必须让 padding 计入高度");
        assert!(s.contains("min-height: 0 !important"), "必须清掉 Apple 的 min-height:100%");
        assert!(s.contains(".body-container"), "必须直接约束 Apple 的根容器");
        assert!(s.contains(".app-container"), "必须直接约束 Apple 的根容器");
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

    #[test]
    fn titlebar_height_is_32() {
        assert_eq!(TITLEBAR_HEIGHT, 32);
    }

    #[test]
    fn drag_region_uses_app_region() {
        let s = initialization_script();
        assert!(s.contains("app-region: drag"), "拖动区必须用 app-region");
        assert!(s.contains("app-region: no-drag"), "按钮必须 no-drag");
    }

    /// 回归：脚本必须等 DOM 就绪。曾因 appendChild 到 null 导致注入静默失败。
    #[test]
    fn script_waits_for_dom_ready() {
        let s = initialization_script();
        assert!(s.contains("DOMContentLoaded"), "必须等 DOMContentLoaded");
        assert!(s.contains("if (!root) return;"), "必须防御 documentElement 为 null");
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