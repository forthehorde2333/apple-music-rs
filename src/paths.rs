use crate::error::AppError;
use std::path::{Path, PathBuf};

pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn data_dir() -> PathBuf {
    exe_dir().join("data")
}

pub fn ensure_writable(dir: &Path) -> Result<PathBuf, AppError> {
    std::fs::create_dir_all(dir).map_err(|source| AppError::DataDirNotWritable {
        path: dir.to_path_buf(),
        source,
    })?;
    Ok(dir.to_path_buf())
}

pub fn ensure_data_dir_writable() -> Result<PathBuf, AppError> {
    ensure_writable(&data_dir())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_dir_is_sibling_of_exe() {
        let exe = exe_dir();
        assert_eq!(data_dir(), exe.join("data"));
    }

    #[test]
    fn ensure_creates_dir_when_missing() {
        // 用 exe 同级的测试目录，而不是 %TEMP% —— DSH 沙箱对 %TEMP% 有写限制
        let tmp = exe_dir().join(".test-paths-tmp");
        let _ = std::fs::remove_dir_all(&tmp);
        let got = ensure_writable(&tmp).expect("should create");
        assert!(got.is_dir());
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn ensure_fails_when_parent_is_a_file() {
        // 回归：不得依赖特定盘符不存在。
        // 历史：原测试用 `Z:\nonexistent\data`，在任何映射了可写 Z: 盘的机器上会失败。
        // 现改为「在一个文件下面建目录」——这在任何文件系统上都必然失败。
        let dir = exe_dir().join(".test-paths-file-parent");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::write(&dir, b"x").expect("should create sentinel file");

        let bad = dir.join("data");
        let err = ensure_writable(&bad).unwrap_err();
        assert!(matches!(err, AppError::DataDirNotWritable { .. }));

        let _ = std::fs::remove_file(&dir);
    }
}
