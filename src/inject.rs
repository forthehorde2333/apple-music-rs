pub const TITLEBAR_HEIGHT: u32 = 32;

/// 红绿灯按钮的尺寸与位置，与注入的 CSS 保持同步。
pub const CONTROLS_LEFT: u32 = 16;
pub const CONTROLS_TOP: u32 = 14;
pub const BUTTON_SIZE: u32 = 12;
pub const BUTTON_GAP: u32 = 8;

/// 注入用的 JS。
///
/// 关键约束：这段脚本由 `AddScriptToExecuteOnDocumentCreated` 在**文档创建瞬间**执行，
/// 此时 `document.documentElement` 仍是 null（实测 hasDocEl:false / readyState:"loading"），
/// 直接 appendChild 会抛异常，整个脚本静默失败。
/// 因此所有 DOM 操作包进 `DOMContentLoaded`，并对 documentElement 做空值防御。
pub fn initialization_script() -> String {
    let css = include_str!("shell.css")
        .replace("__H__", &TITLEBAR_HEIGHT.to_string())
        .replace("__CTOP__", &CONTROLS_TOP.to_string())
        .replace("__CLEFT__", &CONTROLS_LEFT.to_string())
        .replace("__GAP__", &BUTTON_GAP.to_string())
        .replace("__SIZE__", &BUTTON_SIZE.to_string());

    let hot_w = CONTROLS_LEFT + 3 * BUTTON_SIZE + 2 * BUTTON_GAP + 8;
    include_str!("shell.js")
        .replace("__CSS__", &css)
        .replace("__HOTW__", &hot_w.to_string())
        .replace("__H__", &TITLEBAR_HEIGHT.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_is_idempotent() {
        let s = initialization_script();
        assert!(
            s.contains("getElementById('__shell_controls')"),
            "必须用 getElementById 检查是否已注入"
        );
    }

    #[test]
    fn script_contains_all_three_buttons() {
        let s = initialization_script();
        for cls in ["__shell-close", "__shell-min", "__shell-max"] {
            assert!(s.contains(cls), "缺少按钮 {cls}");
        }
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

    /// 回归：不可见的红绿灯不能吃点击，否则想拖窗口会误触。
    #[test]
    fn hidden_controls_do_not_catch_clicks() {
        let s = initialization_script();
        assert!(s.contains("pointer-events: none"), "隐藏时必须 pointer-events:none");
        assert!(s.contains("visibility: hidden"), "隐藏时用 visibility");
    }

    /// 占位符必须全部被替换掉。
    #[test]
    fn no_placeholder_left() {
        let s = initialization_script();
        for p in ["__CSS__", "__HOTW__", "__CTOP__", "__CLEFT__", "__GAP__", "__SIZE__"] {
            assert!(!s.contains(p), "占位符 {p} 未被替换");
        }
    }
}