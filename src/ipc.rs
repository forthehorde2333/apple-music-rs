// 不依赖 serde_json：整条协议只有 4 个固定命令，消息由本项目的 shell.js
// 用 JSON.stringify({cmd: spec[0]}) 生成，格式完全可控。
// 删掉 serde + serde_json 可减 22528 字节（实测 782336 → 759808）。

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IpcCommand {
    Close,
    Minimize,
    Maximize,
    /// 见 `app::WindowCmd::Drag` 的说明：解析层已就绪，但生产侧无发送者。
    Drag,
    Unknown,
}

/// 从 `{"cmd":"<value>"}` 形态的 JSON 里取出 cmd 的值，映射成枚举。
///
/// 只做最小扫描：找到 `"cmd"` 键，跳过冒号与空白，读出下一个字符串字面量。
/// 不处理嵌套、转义、重复键——这些形态本项目从不发送，按 Unknown 处理。
///
/// # 与 serde_json 的行为差异（实测，双向）
///
/// 本实现不是 serde_json 的严格子集，两侧都有差异。生产路径只有
/// `shell.js` 的 `JSON.stringify({cmd: spec[0]})`，不会命中任何一行；
/// 这里记录是为了让后来者知道边界在哪。
///
/// | 输入 | 本实现 | serde_json 版 |
/// |---|---|---|
/// | `{"cmd":"max"z}` | Maximize | Unknown（拒绝畸形） |
/// | `{"msg":"cmd","cmd":"close"}` | Unknown（命中第一个 `"cmd"` 后跟的不是冒号） | Close |
/// | `{"a":{"cmd":"close"}}` | Close（不识别嵌套） | Unknown |
/// | `{"cmd":"drag","cmd":"close"}` | Drag（取第一个） | Close（取最后一个） |
/// | `{"xcmd":"close"}` | Unknown | Unknown |
/// | `{"cmd":123}` / `{"cmd":""}` | Unknown | Unknown |
///
/// 无 panic 风险：`&body[pos + key.len()..]` 与 `&rest[..end]` 的索引都落在
/// UTF-8 字符边界上（`end` 取自 `"` 的字节位置，`key.len()` 是 ASCII 长度）。
pub fn parse(body: &str) -> IpcCommand {
    match extract_cmd(body) {
        Some("close") => IpcCommand::Close,
        Some("min") => IpcCommand::Minimize,
        Some("max") => IpcCommand::Maximize,
        Some("drag") => IpcCommand::Drag,
        _ => IpcCommand::Unknown,
    }
}

fn extract_cmd(body: &str) -> Option<&str> {
    let key = "\"cmd\"";
    let pos = body.find(key)?;
    // 跳过冒号与空白
    let rest = &body[pos + key.len()..];
    let rest = rest.trim_start();
    let rest = rest.strip_prefix(':')?;
    let rest = rest.trim_start();
    let rest = rest.strip_prefix('"')?;
    // 读到下一个引号
    let end = rest.find('"')?;
    let value = &rest[..end];
    // 含反斜杠视为转义序列，本项目不发送，按未知处理
    if value.contains('\\') {
        return None;
    }
    Some(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_close() {
        assert!(matches!(parse(r#"{"cmd":"close"}"#), IpcCommand::Close));
    }

    #[test]
    fn parses_minimize() {
        assert!(matches!(parse(r#"{"cmd":"min"}"#), IpcCommand::Minimize));
    }

    #[test]
    fn parses_maximize() {
        assert!(matches!(parse(r#"{"cmd":"max"}"#), IpcCommand::Maximize));
    }

    #[test]
    fn parses_drag() {
        assert!(matches!(parse(r#"{"cmd":"drag"}"#), IpcCommand::Drag));
    }

    #[test]
    fn unknown_cmd_is_not_panic() {
        assert!(matches!(
            parse(r#"{"cmd":"whatever"}"#),
            IpcCommand::Unknown
        ));
    }

    #[test]
    fn malformed_json_is_not_panic() {
        assert!(matches!(parse("not json at all"), IpcCommand::Unknown));
    }

    #[test]
    fn empty_body_is_not_panic() {
        assert!(matches!(parse(""), IpcCommand::Unknown));
    }

    #[test]
    fn tolerates_whitespace() {
        assert!(matches!(parse(r#"{ "cmd" : "close" }"#), IpcCommand::Close));
    }

    #[test]
    fn tolerates_extra_fields() {
        assert!(matches!(
            parse(r#"{"cmd":"close","x":1}"#),
            IpcCommand::Close
        ));
    }

    #[test]
    fn missing_cmd_is_unknown() {
        assert!(matches!(parse(r#"{"other":"close"}"#), IpcCommand::Unknown));
    }

    #[test]
    fn does_not_panic_on_huge_input() {
        let big = format!("{{\"cmd\":\"{}\"}}", "a".repeat(100_000));
        assert!(matches!(parse(&big), IpcCommand::Unknown));
    }
}
