use std::path::PathBuf;

#[allow(dead_code)]
#[derive(Debug)]
pub enum AppError {
    DataDirNotWritable { path: PathBuf, source: std::io::Error },
    WebView2RuntimeMissing,
    WebView2Init(String),
    Window(tao::error::OsError),
    WebView(wry::Error),
    Tray(String),
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DataDirNotWritable { path, source } => write!(
                f,
                "无法在 {} 创建数据目录：{}\n请把程序放在可写的位置（例如桌面或 D 盘），不要放在 Program Files 下。",
                path.display(),
                source
            ),
            Self::WebView2RuntimeMissing => write!(
                f,
                "这台机器没有安装 WebView2 运行时。\n请从 https://developer.microsoft.com/microsoft-edge/webview2/ 下载安装后重试。"
            ),
            Self::WebView2Init(e) => write!(f, "WebView2 初始化失败：{e}"),
            Self::Window(e) => write!(f, "窗口创建失败：{e}"),
            Self::WebView(e) => write!(f, "WebView 创建失败：{e}"),
            Self::Tray(e) => write!(f, "托盘创建失败：{e}"),
        }
    }
}

impl std::error::Error for AppError {}