//! The `rex` command line: how stet reaches the agent's pane.
use std::process::Command;

use crate::page::Device;

/// Runs `rex` with `args`: its exit code, what it printed and what it
/// complained of. The review takes one of these, so its tests need no Rex.
pub trait Rex: Send + Sync {
    fn run(&self, args: &[&str]) -> (i32, String, String);

    /// The commands run so far, where a test's fake counts them.
    #[cfg(test)]
    fn runs(&self) -> usize {
        0
    }
}

/// The `rex` on the path.
pub struct Cli;

impl Rex for Cli {
    fn run(&self, args: &[&str]) -> (i32, String, String) {
        match Command::new("rex").args(args).output() {
            Ok(out) => (
                out.status.code().unwrap_or(1),
                String::from_utf8_lossy(&out.stdout).into_owned(),
                String::from_utf8_lossy(&out.stderr).into_owned(),
            ),
            Err(e) => (1, String::new(), format!("rex: {e}")),
        }
    }
}

/// The client showing pane `block`, when Rex says (`ownerOf` in `device.ts`).
pub fn owner_of(rex: &dyn Rex, block: &str) -> Option<String> {
    let (_, out, _) = rex.run(&["block", "call", "-b", block, "size", "{}"]);
    let size: serde_json::Value = serde_json::from_str(&out).ok()?;
    size.get("owner")?.as_str().map(str::to_string)
}

/// The platform the iOS app gives in `rex client list --json`.
pub const PHONE: &str = "ios";

/// The device showing pane `block`: the phone while its owner is the iOS
/// app, by that client's `info.platform`, with that client's id; the Mac
/// otherwise, and whenever Rex does not say.
pub fn device_of(rex: &dyn Rex, block: &str) -> (Device, Option<String>) {
    let Some(owner) = owner_of(rex, block) else {
        return (Device::Mac, None);
    };
    let (_, out, _) = rex.run(&["client", "list", "--json"]);
    let list: serde_json::Value = serde_json::from_str(&out).unwrap_or_default();
    let platform = list["clients"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|c| c["client_id"].as_str() == Some(owner.as_str()))
        .and_then(|c| c["info"]["platform"].as_str());
    match platform {
        Some(p) if p.eq_ignore_ascii_case(PHONE) => (Device::Phone, Some(owner)),
        _ => (Device::Mac, None),
    }
}

/// The Rex action that shows the keyboard of a phone, or hides it.
pub fn keyboard_action(show: bool) -> &'static str {
    match show {
        true => "client.keyboard.show",
        false => "client.keyboard.hide",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Answers `block call` with `size` and `client list` with `clients`.
    struct Answers {
        size: (i32, &'static str),
        clients: (i32, &'static str),
    }

    impl Rex for Answers {
        fn run(&self, args: &[&str]) -> (i32, String, String) {
            let (code, out) = match args.first() {
                Some(&"block") => self.size,
                Some(&"client") => self.clients,
                _ => (1, ""),
            };
            (code, out.to_string(), String::new())
        }
    }

    const OWNED: &str = r#"{"columns":44,"owner":"client:B"}"#;

    fn device(size: (i32, &'static str), clients: (i32, &'static str)) -> Device {
        device_of(&Answers { size, clients }, "block:X").0
    }

    #[test]
    fn the_phone_comes_with_its_client() {
        let phone = r#"{"clients":[{"client_id":"client:B","info":{"platform":"ios"}}]}"#;
        let answers = Answers {
            size: (0, OWNED),
            clients: (0, phone),
        };
        assert_eq!(
            device_of(&answers, "block:X"),
            (Device::Phone, Some("client:B".to_string()))
        );
        let mac = r#"{"clients":[{"client_id":"client:B","info":{"platform":"macos"}}]}"#;
        let answers = Answers {
            size: (0, OWNED),
            clients: (0, mac),
        };
        assert_eq!(device_of(&answers, "block:X"), (Device::Mac, None));
    }

    #[test]
    fn the_owners_platform_says_which_device() {
        let list = |platform: &str| {
            format!(
                r#"{{"clients":[{{"client_id":"client:A","info":{{"platform":"ios"}}}},{{"client_id":"client:B","info":{{"kind":"app","platform":"{platform}"}}}}]}}"#
            )
        };
        let leak = |s: String| -> &'static str { Box::leak(s.into_boxed_str()) };
        assert_eq!(device((0, OWNED), (0, leak(list("ios")))), Device::Phone);
        assert_eq!(device((0, OWNED), (0, leak(list("iOS")))), Device::Phone);
        assert_eq!(device((0, OWNED), (0, leak(list("macos")))), Device::Mac);
        assert_eq!(device((0, OWNED), (0, leak(list("windows")))), Device::Mac);
    }

    #[test]
    fn the_mac_when_rex_does_not_say() {
        let phone = r#"{"clients":[{"client_id":"client:B","info":{"platform":"ios"}}]}"#;
        // no owner, an owner of no string, a failing or silent `rex`
        assert_eq!(device((0, r#"{"columns":44}"#), (0, phone)), Device::Mac);
        assert_eq!(device((0, r#"{"owner":7}"#), (0, phone)), Device::Mac);
        assert_eq!(device((1, ""), (0, phone)), Device::Mac);
        assert_eq!(device((0, "not json"), (0, phone)), Device::Mac);
        // the owner is not in the list, has no info, or the list is none
        let other = r#"{"clients":[{"client_id":"client:A","info":{"platform":"ios"}}]}"#;
        assert_eq!(device((0, OWNED), (0, other)), Device::Mac);
        let bare = r#"{"clients":[{"client_id":"client:B"}]}"#;
        assert_eq!(device((0, OWNED), (0, bare)), Device::Mac);
        assert_eq!(device((0, OWNED), (1, "")), Device::Mac);
        assert_eq!(device((0, OWNED), (0, "[]")), Device::Mac);
        assert_eq!(device((0, OWNED), (0, r#"{"clients":{}}"#)), Device::Mac);
    }
}
