#[derive(Debug, Clone, Copy)]
pub enum WindowCmd {
    Close,
    Minimize,
    ToggleMaximize,
    /// 备用拖动通道，当前**未接线**。
    ///
    /// 正常拖动由 CSS `app-region: drag` 交给 WebView2 原生处理，不经过 IPC。
    /// 这条链路是 app-region 失效时的兜底（设计文档 Q30 三级降级方案第三级）。
    /// `shell.js` 目前不发送 `{"cmd":"drag"}`，所以 `main.rs` 的 `drag_window()` 分支
    /// 在生产路径上不可达。保留是为了留住这个设计意图，不是遗漏。
    Drag,
}

#[derive(Debug, Clone, Copy)]
pub enum TrayCmd {
    Show,
    Hide,
    /// 左键点托盘：在显示与隐藏之间切换
    Toggle,
    /// 重新加载页面（登录态错乱、页面卡死时用）
    Reload,
    Quit,
}

#[derive(Debug)]
pub enum UserEvent {
    Window(WindowCmd),
    Tray(TrayCmd),
    /// 页面加载完成，请求注入自有 UI
    Inject,
}
#[cfg(windows)]
use tao::platform::windows::WindowExtWindows;

/// 隐藏方式。
///
/// - `Invisible`：`set_visible(false)`。Electron 下不停音频，但 WebView2 可能被 Chromium
///   强节流导致 play() 不 resolve（见设计文档「托盘隐藏的播放风险」）。
/// - `Offscreen`：保持 visible 但移到屏幕外，绕过节流。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum HideMode {
    Invisible,
    Offscreen,
}

/// 实测后选定。默认先用 Invisible，若停播改为 Offscreen（Q38）。
pub const HIDE_MODE: HideMode = HideMode::Invisible;

const OFFSCREEN_POS: (i32, i32) = (-32000, -32000);

// `Offscreen` 模式隐藏前的位置，供 `show()` 恢复。
//
// 事件循环是单线程的，且 `hide`/`show` 都在事件循环线程上调用，
// 所以用 thread_local 即可，不需要加锁。
thread_local! {
    static SAVED_POS: std::cell::Cell<Option<(i32, i32)>> = const { std::cell::Cell::new(None) };
}

pub fn hide(window: &tao::window::Window) {
    match HIDE_MODE {
        HideMode::Invisible => window.set_visible(false),
        HideMode::Offscreen => {
            // 先记住当前位置，再移走。若读位置失败就不覆盖旧值。
            if let Ok(p) = window.outer_position() {
                SAVED_POS.with(|c| c.set(Some((p.x, p.y))));
            }
            let _ = window.set_skip_taskbar(true);
            window.set_outer_position(tao::dpi::PhysicalPosition::new(
                OFFSCREEN_POS.0,
                OFFSCREEN_POS.1,
            ));
        }
    }
}

pub fn show(window: &tao::window::Window) {
    // 先取消最小化，否则 set_visible(true) 只是把最小化窗口显示出来
    window.set_minimized(false);
    match HIDE_MODE {
        HideMode::Invisible => window.set_visible(true),
        HideMode::Offscreen => {
            let _ = window.set_skip_taskbar(false);
            // 回到隐藏前的位置，而不是硬编码 (100,100)。
            //
            // 为什么必须记住位置：`is_hidden` 把「最小化」也判为隐藏（最小化窗口的
            // GetWindowRect 也是 (-32000,-32000)），所以托盘 Toggle 会先走 show()。
            // 若这里写死 (100,100)，用户每点一次托盘，窗口就被扔回左上角。
            let pos = SAVED_POS.with(|c| c.get()).unwrap_or((100, 100));
            window.set_outer_position(tao::dpi::PhysicalPosition::new(pos.0, pos.1));
        }
    }
    window.set_focus();
}

/// 判断窗口位置是否已被移到屏幕外。
///
/// 纯函数，便于测试：`Offscreen` 模式把窗口停到 `OFFSCREEN_POS`，
/// 任一轴越过阈值即视为隐藏。
fn is_offscreen(pos: (i32, i32)) -> bool {
    pos.0 <= OFFSCREEN_POS.0 || pos.1 <= OFFSCREEN_POS.1
}

/// 统一的「窗口是否处于隐藏态」判据。
///
/// 必须同时考虑两种隐藏形态：
/// - `Invisible`：`set_visible(false)` 后 `is_visible()` 为 false
/// - `Offscreen`：窗口仍 visible（WS_VISIBLE 未变），只是被移到屏幕外
///
/// 只用 `is_visible()` 判断会在 Offscreen 模式下恒为 true，导致托盘左键
/// 永远走 hide 分支、用户点不回来。
///
/// 已知边界：`-32000` 是 Windows 上「移出屏幕」的经典取值，落在虚拟屏坐标
/// 范围（约 ±32767）内，但与极端多显示器配置余量很薄——8 块 4K 屏横排时最左
/// 可达 -26880，只剩约 5000px 余量。若将来支持任意多显示器，应改为判断窗口
/// 是否与任一显示器相交（`MonitorFromWindow`），而不是硬编码阈值。
pub fn is_hidden(window: &tao::window::Window) -> bool {
    if !window.is_visible() {
        return true;
    }
    match window.outer_position() {
        Ok(p) => is_offscreen((p.x, p.y)),
        // 在 Windows 上这条分支不可达：tao 的 `outer_position()` 实现是
        // `get_window_rect(...).map(...).expect("Unexpected GetWindowRect failure")`，
        // 失败时直接 panic 而不是返回 Err。保留它只为非 Windows 目标能编译。
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 不变量：`OFFSCREEN_POS` 必须远离可视区。
    ///
    /// 这不是行为测试——它无法因实现变更而失败。它固化的是「移出屏幕」的取值
    /// 必须足够远（Windows 虚拟屏约 ±32767，-32000 在内侧但远在可视区外），
    /// 防止有人把它改成一个「看起来像屏幕外」但实际可见的小负数。
    #[test]
    fn offscreen_position_is_far_outside_virtual_screen() {
        assert!(OFFSCREEN_POS.0 < -10000, "x 必须远离可视区");
        assert!(OFFSCREEN_POS.1 < -10000, "y 必须远离可视区");
    }

    /// 固化当前隐藏模式的选择（Q38：先 Invisible，实测停播才切 Offscreen）。
    ///
    /// 注意：这条断言**不**守护「Invisible 模式不调 set_outer_position」——
    /// 那由 `hide()` 的 match 分支结构保证，单元测试无法在不创建真实窗口的情况下验证。
    /// 切换 HIDE_MODE 时这条会变红，提醒你同步更新 Q38 的实测结论。
    #[test]
    fn current_hide_mode_is_invisible() {
        assert_eq!(HIDE_MODE, HideMode::Invisible);
    }

    #[test]
    fn is_offscreen_detects_classic_park_position() {
        assert!(is_offscreen(OFFSCREEN_POS));
    }

    #[test]
    fn is_offscreen_rejects_normal_position() {
        assert!(!is_offscreen((100, 100)));
        assert!(!is_offscreen((0, 0)));
    }

    #[test]
    fn saved_pos_defaults_to_none_before_any_hide() {
        // show() 在从未 hide 过时会回退到 (100,100)；这里只验证初值是 None，
        // 证明「没有保存过位置」与「保存了 (0,0)」是可区分的。
        let v = SAVED_POS.with(|c| c.get());
        assert_eq!(v, None);
    }

    #[test]
    fn saved_pos_roundtrips() {
        // 模拟 hide() 保存、show() 读取的往返。
        SAVED_POS.with(|c| c.set(Some((640, 480))));
        assert_eq!(SAVED_POS.with(|c| c.get()), Some((640, 480)));
        // 复位，避免影响同一进程内的其他测试
        SAVED_POS.with(|c| c.set(None));
    }

    #[test]
    fn is_offscreen_triggers_on_single_axis() {
        // 任一轴越过阈值即视为隐藏（show() 会把窗口放回 (100,100)）
        assert!(is_offscreen((-32000, 100)));
        assert!(is_offscreen((100, -32000)));
    }
}
