use crate::error::AppError;
use tao::{
    dpi::LogicalSize,
    event_loop::EventLoop,
    window::{Window, WindowBuilder},
};

/// 应用图标。32×32 裸 RGBA，由 `scripts/build-icon.cjs` 从红底源图生成。
/// 任务栏按钮读的是窗口图标（WM_SETICON），不是 exe 资源，所以必须单独设。
const APP_ICON_RGBA: &[u8] = include_bytes!("../assets/app-32.rgba");
const APP_ICON_SIZE: u32 = 32;

pub const DEFAULT_WIDTH: f64 = 1280.0;
pub const DEFAULT_HEIGHT: f64 = 800.0;
pub const MIN_WIDTH: f64 = 400.0;
pub const MIN_HEIGHT: f64 = 300.0;

/// 构造应用图标。`with_window_icon` 设的是 ICON_SMALL，
/// 任务栏用 ICON_BIG，需要另调 `set_taskbar_icon`（见 main.rs）。
pub fn app_icon() -> Result<tao::window::Icon, AppError> {
    tao::window::Icon::from_rgba(APP_ICON_RGBA.to_vec(), APP_ICON_SIZE, APP_ICON_SIZE)
        .map_err(|e| AppError::Icon(e.to_string()))
}

pub fn create(event_loop: &EventLoop<crate::app::UserEvent>) -> Result<Window, AppError> {
    let icon = app_icon()?;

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

pub const RESIZE_BORDER: i32 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResizeEdge {
    Left,
    Right,
    Top,
    Bottom,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

/// 判断窗口内坐标 (x, y) 落在哪条缩放边上。
/// 角优先于边（四个角先匹配），中心返回 None。
pub fn hit_test_edge(x: i32, y: i32, w: i32, h: i32, border: i32) -> Option<ResizeEdge> {
    // 隐式不变量：border > 0 且 w > 2*border 且 h > 2*border。
    // 违反时 l 与 r 会同时为真（或 t 与 b），中心点被误判成角。
    // 运行期有 MIN_WIDTH=400 / MIN_HEIGHT=300 兜底，但本函数是 pub 的，
    // 任何调用方都可能传任意 border，所以这里显式守卫。
    //
    // 用 i64 做比较而不是 `w <= 2 * border`：后者在 border 接近 i32::MAX 时
    // 会溢出（debug 下 panic，release 下回绕成负数让守卫静默失效）。
    // 转 i64 后乘法不会溢出，且与原始条件严格等价（不能改用 `w / 2 <= border`，
    // 那在 w 为奇数时会把健康区误判成退化区，例如 w=11,border=5）。
    let border2 = 2 * border as i64;
    if border <= 0 || (w as i64) <= border2 || (h as i64) <= border2 {
        return None;
    }
    let l = x < border;
    let r = x >= w - border;
    let t = y < border;
    let b = y >= h - border;
    match (l, r, t, b) {
        (true, _, true, _) => Some(ResizeEdge::TopLeft),
        (_, true, true, _) => Some(ResizeEdge::TopRight),
        (true, _, _, true) => Some(ResizeEdge::BottomLeft),
        (_, true, _, true) => Some(ResizeEdge::BottomRight),
        (true, _, _, _) => Some(ResizeEdge::Left),
        (_, true, _, _) => Some(ResizeEdge::Right),
        (_, _, true, _) => Some(ResizeEdge::Top),
        (_, _, _, true) => Some(ResizeEdge::Bottom),
        _ => None,
    }
}

/// 在父窗口上安装缩放边缘命中。
/// WebView2 子窗口占满客户区会拦掉 WM_NCHITTEST，
/// 所以在父窗口用 SetWindowSubclass 补一层（见 ledger Ruling 19）。
#[cfg(windows)]
pub fn install_resize_hittest(window: &Window) {
    use tao::platform::windows::WindowExtWindows;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetClientRect, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCLIENT, HTLEFT, HTRIGHT, HTTOP,
        HTTOPLEFT, HTTOPRIGHT, WM_NCHITTEST,
    };

    unsafe extern "system" fn subclass_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        _id: usize,
        _data: usize,
    ) -> LRESULT {
        if msg == WM_NCHITTEST {
            // 先让原始窗口过程决定，只在它给出 HTCLIENT（客户区）时才考虑改写成缩放边。
            // 无条件返回 HTCLIENT 会抹掉 WS_THICKFRAME 的原生命中，
            // 也会让系统默认的边框/标题栏行为失效。
            let base = DefSubclassProc(hwnd, msg, wparam, lparam);
            if base == HTCLIENT as LRESULT {
                let mut rect: windows_sys::Win32::Foundation::RECT = std::mem::zeroed();
                if GetClientRect(hwnd, &mut rect) != 0 {
                    let w = rect.right - rect.left;
                    let h = rect.bottom - rect.top;
                    // lParam 是屏幕坐标，转成客户区坐标
                    let sx = (lparam & 0xFFFF) as i16 as i32;
                    let sy = ((lparam >> 16) & 0xFFFF) as i16 as i32;
                    let mut pt = windows_sys::Win32::Foundation::POINT { x: sx, y: sy };
                    if windows_sys::Win32::Graphics::Gdi::ScreenToClient(hwnd, &mut pt) != 0 {
                        if let Some(edge) = hit_test_edge(pt.x, pt.y, w, h, RESIZE_BORDER) {
                            return match edge {
                                ResizeEdge::Left => HTLEFT,
                                ResizeEdge::Right => HTRIGHT,
                                ResizeEdge::Top => HTTOP,
                                ResizeEdge::Bottom => HTBOTTOM,
                                ResizeEdge::TopLeft => HTTOPLEFT,
                                ResizeEdge::TopRight => HTTOPRIGHT,
                                ResizeEdge::BottomLeft => HTBOTTOMLEFT,
                                ResizeEdge::BottomRight => HTBOTTOMRIGHT,
                            } as LRESULT;
                        }
                    }
                }
            }
            return base;
        }
        DefSubclassProc(hwnd, msg, wparam, lparam)
    }

    let hwnd = window.hwnd() as HWND;
    let ok = unsafe { SetWindowSubclass(hwnd, Some(subclass_proc), 0x414D_5253, 0) };
    if ok == 0 {
        eprintln!("[amrs] 警告：SetWindowSubclass 失败，窗口边缘将无法缩放");
    }
}

#[cfg(not(windows))]
pub fn install_resize_hittest(_window: &Window) {}
#[cfg(test)]
mod tests {
    use super::*;

    fn hit(x: i32, y: i32, w: i32, h: i32) -> Option<ResizeEdge> {
        hit_test_edge(x, y, w, h, RESIZE_BORDER)
    }

    #[test]
    fn left_edge_hits() {
        assert_eq!(hit(2, 400, 1280, 800), Some(ResizeEdge::Left));
    }

    #[test]
    fn right_edge_hits() {
        assert_eq!(hit(1278, 400, 1280, 800), Some(ResizeEdge::Right));
    }

    #[test]
    fn top_edge_hits() {
        assert_eq!(hit(600, 2, 1280, 800), Some(ResizeEdge::Top));
    }

    #[test]
    fn bottom_edge_hits() {
        assert_eq!(hit(600, 798, 1280, 800), Some(ResizeEdge::Bottom));
    }

    #[test]
    fn top_left_corner_hits() {
        assert_eq!(hit(2, 2, 1280, 800), Some(ResizeEdge::TopLeft));
    }

    #[test]
    fn center_hits_nothing() {
        assert_eq!(hit(640, 400, 1280, 800), None);
    }

    /// 回归：w <= 2*border 时中心点不得被判成角。
    /// 历史：l 与 r 独立判断，w=8,h=8,border=5 时 (4,4) 返回 TopLeft。
    #[test]
    fn degenerate_size_returns_none() {
        assert_eq!(hit(4, 4, 8, 8), None, "w<=2b 时中心必须是 None");
        assert_eq!(hit(3, 3, 8, 8), None);
        assert_eq!(hit(0, 0, 8, 8), None);
        assert_eq!(hit(5, 5, 10, 10), None, "w==2b 时也必须 None");
    }

    /// 单轴退化：宽度够但高度不够
    #[test]
    fn degenerate_height_returns_none() {
        assert_eq!(hit(640, 4, 1280, 8), None);
    }

    /// border <= 0 时恒 None。
    ///
    /// 注意：`(2,2,1280,800,-1)` 这类输入**测不到** `border <= 0` 这半条守卫——
    /// x=2 不小于 border=-1，8 个臂全不匹配，碰巧落到 `_ => None`。
    /// 必须用 x < border 的坐标（如 x=-5, border=-1）才能让「左边缘」为真，
    /// 从而暴露缺少守卫时的误判。
    #[test]
    fn non_positive_border_returns_none() {
        // 真正覆盖 `border <= 0` 分支：无守卫时 x=-5 < border=-1 会返回 Some(Left)
        assert_eq!(
            hit_test_edge(-5, 400, 1280, 800, -1),
            None,
            "负 border 时 x<border 会误判 Left"
        );
        assert_eq!(hit_test_edge(2, 2, 1280, 800, 0), None);
        assert_eq!(hit_test_edge(2, 2, 1280, 800, -1), None);
    }

    /// 回归：border 接近 i32::MAX 时守卫不得溢出。
    ///
    /// 历史：守卫原写 `w <= 2 * border`，border = i32::MAX 时 debug 下 panic
    /// （attempt to multiply with overflow），release 下回绕成 -2 让守卫静默失效。
    #[test]
    fn huge_border_does_not_overflow() {
        assert_eq!(hit_test_edge(0, 0, 1280, 800, i32::MAX), None);
        assert_eq!(hit_test_edge(0, 0, 1280, 800, i32::MAX / 2), None);
        // 奇数宽度仍是健康区，不能被 `/2` 式的等价改写误伤
        assert_eq!(hit_test_edge(0, 5, 11, 11, 5), Some(ResizeEdge::Left));
    }

    /// 属性：健康区（w>2b 且 h>2b）内四条不变量——
    /// 中心必空、最左列必 Left、最右列必 Right、左右镜像对称；
    /// 外加上下镜像对称（上边缘与下边缘成对出现）。
    /// 实测这五条在健康区违反数为 0。
    #[test]
    fn healthy_region_symmetry_properties() {
        for w in 11..=80 {
            for h in 11..=80 {
                // 中心必空
                assert_eq!(hit(w / 2, h / 2, w, h), None, "w={w} h={h} 中心应为 None");
                // 最左列必 Left，最右列必 Right
                assert_eq!(hit(0, h / 2, w, h), Some(ResizeEdge::Left), "w={w} h={h}");
                assert_eq!(
                    hit(w - 1, h / 2, w, h),
                    Some(ResizeEdge::Right),
                    "w={w} h={h}"
                );
                // 左右镜像：左边缘与右边缘对称
                for y in [0, h / 2, h - 1] {
                    let left = hit(0, y, w, h);
                    let right = hit(w - 1, y, w, h);
                    assert!(
                        matches!(
                            (left, right),
                            (Some(ResizeEdge::Left), Some(ResizeEdge::Right))
                                | (Some(ResizeEdge::TopLeft), Some(ResizeEdge::TopRight))
                                | (Some(ResizeEdge::BottomLeft), Some(ResizeEdge::BottomRight))
                        ),
                        "w={w} h={h} y={y}: left={left:?} right={right:?}"
                    );
                }
                // 上下镜像：上边缘与下边缘对称（与左右镜像独立，防止某个角臂写错）
                for x in [0, w / 2, w - 1] {
                    let top = hit(x, 0, w, h);
                    let bottom = hit(x, h - 1, w, h);
                    assert!(
                        matches!(
                            (top, bottom),
                            (Some(ResizeEdge::Top), Some(ResizeEdge::Bottom))
                                | (Some(ResizeEdge::TopLeft), Some(ResizeEdge::BottomLeft))
                                | (Some(ResizeEdge::TopRight), Some(ResizeEdge::BottomRight))
                        ),
                        "w={w} h={h} x={x}: top={top:?} bottom={bottom:?}"
                    );
                }
            }
        }
    }
}
