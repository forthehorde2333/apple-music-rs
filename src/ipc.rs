use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IpcCommand {
    Close,
    Minimize,
    Maximize,
    Drag,
    Unknown,
}

#[derive(Deserialize)]
struct Raw {
    cmd: String,
}

pub fn parse(body: &str) -> IpcCommand {
    match serde_json::from_str::<Raw>(body) {
        Ok(raw) => match raw.cmd.as_str() {
            "close" => IpcCommand::Close,
            "min" => IpcCommand::Minimize,
            "max" => IpcCommand::Maximize,
            "drag" => IpcCommand::Drag,
            _ => IpcCommand::Unknown,
        },
        Err(_) => IpcCommand::Unknown,
    }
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
}
