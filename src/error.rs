use std::path::PathBuf;

#[derive(Debug)]
pub enum AppError {
    DataDirNotWritable { path: PathBuf, source: std::io::Error },
    WebView2RuntimeMissing,
    SingleInstanceCreate(String),
    Window(tao::error::OsError),
    WebView(wry::Error),
    Tray(String),
    Icon(String),
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DataDirNotWritable { path, source } => write!(
                f,
                "无法在 {} 创建数据目录：{}\n\n请把程序放在可写的位置（例如桌面或 D 盘），\n不要放在 Program Files 下。",
                path.display(),
                source
            ),
            Self::WebView2RuntimeMissing => write!(
                f,
                "这台机器没有安装 WebView2 运行时。\n\n请从以下地址下载并安装后重试：\nhttps://developer.microsoft.com/microsoft-edge/webview2/",
            ),
            Self::SingleInstanceCreate(e) => write!(f, "无法创建单实例锁：{e}"),
            Self::Window(e) => write!(f, "窗口创建失败：{e}"),
            Self::WebView(e) => write!(f, "WebView 创建失败：{e}"),
            Self::Tray(e) => write!(f, "托盘创建失败：{e}"),
            Self::Icon(e) => write!(f, "图标加载失败：{e}"),
        }
    }
}

impl std::error::Error for AppError {}

/// 弹出系统对话框显示错误。
///
/// 双击 exe 启动时没有控制台，`eprintln!` 的文案用户看不到，
/// 所以致命错误必须走 MessageBox。
#[cfg(windows)]
pub fn show_error_dialog(msg: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
    let text: Vec<u16> = msg.encode_utf16().chain(std::iter::once(0)).collect();
    let title: Vec<u16> = "Apple Music"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}

#[cfg(not(windows))]
pub fn show_error_dialog(msg: &str) {
    eprintln!("{msg}");
}

/// 检查 WebView2 运行时是否已安装。
///
/// 查注册表里 Evergreen Runtime 的版本号。缺失时调用方应报 `WebView2RuntimeMissing`，
/// 而不是让 wry 抛出裸 HRESULT。
#[cfg(windows)]
pub fn webview2_runtime_version() -> Option<String> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ,
        REG_SZ,
    };

    let subkey: Vec<u16> = OsStr::new(
        "SOFTWARE\\WOW6432Node\\Microsoft\\EdgeUpdate\\Clients\\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
    )
    .encode_wide()
    .chain(std::iter::once(0))
    .collect();

    unsafe {
        let mut hkey: HKEY = std::ptr::null_mut();
        if RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            subkey.as_ptr(),
            0,
            KEY_READ,
            &mut hkey,
        ) != 0
        {
            return None;
        }

        let name: Vec<u16> = OsStr::new("pv")
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let mut buf = [0u16; 128];
        let mut len: u32 = (buf.len() * 2) as u32;
        let mut ty: u32 = 0;
        let rc = RegQueryValueExW(
            hkey,
            name.as_ptr(),
            std::ptr::null_mut(),
            &mut ty,
            buf.as_mut_ptr() as *mut u8,
            &mut len,
        );
        RegCloseKey(hkey);

        if rc != 0 || ty != REG_SZ {
            return None;
        }
        let s = String::from_utf16_lossy(&buf[..(len as usize / 2).saturating_sub(1)]);
        if s.trim().is_empty() {
            None
        } else {
            Some(s)
        }
    }
}

#[cfg(not(windows))]
pub fn webview2_runtime_version() -> Option<String> {
    Some("unknown".to_string())
}