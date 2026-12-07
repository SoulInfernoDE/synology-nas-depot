//! The interface of the DSM app, run as CGI the way DSM runs it. Without DSM
//! nobody is signed in; the rest needs the stand-in of the feature
//! `dsm-stand-in`.
#![cfg(target_os = "linux")]
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]

mod common;

use std::io::Write;
use std::path::PathBuf;
use std::process::Stdio;

use common::*;
use serde_json::Value;

struct Place {
    dir: tempfile::TempDir,
}

impl Place {
    fn new(port: u16) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let place = Self { dir };
        std::fs::create_dir(place.path("SPK")).unwrap();
        let config = format!(
            "folder = \"{}\"\ndata = \"{}\"\nlisten = \"127.0.0.1:{port}\"\n",
            place.path("SPK").display(),
            place.path("data").display()
        );
        std::fs::write(place.path("nasdepot.toml"), config).unwrap();
        place
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    /// One request of the app; `stand_in` decides whether DSM's sign-in is skipped.
    fn ask(&self, action: &str, body: &[u8], query: &str, stand_in: bool) -> Value {
        let mut command = program(&["dsm-api", self.dir.path().to_str().unwrap()]);
        command
            .env("REQUEST_METHOD", "POST")
            .env("HTTP_X_NASDEPOT", "1")
            .env("QUERY_STRING", format!("action={action}&lang=ger{query}"))
            .env("CONTENT_LENGTH", body.len().to_string())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        if stand_in {
            command.env("NASDEPOT_DSM_STAND_IN", "1");
        }
        let mut child = command.spawn().unwrap();
        child.stdin.take().unwrap().write_all(body).unwrap();
        let output = child.wait_with_output().unwrap();
        let text = String::from_utf8(output.stdout).unwrap();
        let (head, body) = text.split_once("\r\n\r\n").unwrap();
        // DSM replaces every other answer; so there is no other.
        assert!(head.starts_with("Status: 200 OK"), "{head}");
        assert!(head.contains("Cache-Control: no-store"), "{head}");
        serde_json::from_str(body).unwrap()
    }

    #[cfg(feature = "dsm-stand-in")]
    fn call(&self, action: &str, body: &Value) -> Value {
        self.ask(action, body.to_string().as_bytes(), "", true)
    }
}

#[cfg(feature = "dsm-stand-in")]
fn ok(answer: &Value) -> bool {
    answer["ok"] == true
}

#[test]
fn without_dsm_nobody_is_signed_in() {
    let place = Place::new(1);
    for action in ["state", "texts", "settings-save", "approve"] {
        let answer = place.ask(action, b"{}", "", false);
        assert_eq!(answer["error"], "signed-out", "{action}: {answer}");
    }
}

/// What the package scripts prepare for the first start, and that an update or
/// a new installation never replaces what is there.
#[test]
fn the_package_keeps_its_settings_and_data() {
    let var = tempfile::tempdir().unwrap();
    let common = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../packaging/synology/scripts/common"
    );
    let prepare = || {
        let status = std::process::Command::new("/bin/sh")
            .args(["-c", &format!(". '{common}'; prepare_var")])
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("SYNOPKG_PKGNAME", "SmartNASDepot")
            .env("SYNOPKG_PKGVAR", var.path())
            .status()
            .unwrap();
        assert!(status.success());
    };
    prepare();
    let config = var.path().join("nasdepot.toml");
    let text = std::fs::read_to_string(&config).unwrap();
    // Without the shared folder of DSM, a folder of its own.
    let parsed: toml::Value = toml::from_str(&text).unwrap();
    assert_eq!(parsed["listen"].as_str(), Some("127.0.0.1:8086"));
    let folder = var.path().join("packages");
    assert_eq!(parsed["folder"].as_str(), folder.to_str());
    assert!(folder.is_dir() && var.path().join("data").is_dir());
    let mode =
        std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(&config).unwrap().permissions());
    assert_eq!(mode & 0o077, 0, "{mode:o}");
    // What the app or somebody wrote stays, and so does the data.
    std::fs::write(&config, "listen = \"0.0.0.0:9000\"\n").unwrap();
    std::fs::write(var.path().join("data/nasdepot.db"), "kept").unwrap();
    prepare();
    assert_eq!(
        std::fs::read_to_string(&config).unwrap(),
        "listen = \"0.0.0.0:9000\"\n"
    );
    assert_eq!(
        std::fs::read_to_string(var.path().join("data/nasdepot.db")).unwrap(),
        "kept"
    );
}

#[cfg(feature = "dsm-stand-in")]
mod stand_in {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_app_gets_its_texts_in_its_language() {
        let place = Place::new(1);
        let answer = place.call("texts", &json!({}));
        assert_eq!(answer["language"], "de");
        assert_eq!(answer["texts"]["app-nav-packages"], "Pakete");
        assert_eq!(
            answer["texts"]["app-ring-label"],
            "{offered} angeboten, {waiting} wartend"
        );
    }

    /// Sends a file in pieces, as the app does.
    fn upload(place: &Place, bytes: &[u8], piece: usize) -> Value {
        let begun = place.call("upload-begin", &json!({ "size": bytes.len() }));
        assert!(ok(&begun), "{begun}");
        let id = begun["id"].as_str().unwrap().to_owned();
        let mut offset = 0;
        for part in bytes.chunks(piece) {
            let query = format!("&id={id}&offset={offset}");
            let answer = place.ask("upload-chunk", part, &query, true);
            assert!(ok(&answer), "{answer}");
            offset += part.len();
        }
        place.call("upload-end", &json!({ "id": id, "channel": "stable" }))
    }

    #[test]
    fn what_the_app_does_is_what_the_commands_do() {
        let place = Place::new(1);
        let state = place.call("state", &json!({}));
        assert!(ok(&state), "{state}");
        assert_eq!(state["released"], json!([]));
        assert_eq!(state["settings"]["reach"], "local");
        assert_eq!(state["running"], false);
        let file = spk(&place.path("SPK"), "x.spk", "demo", "1.0-1", "");
        let bytes = std::fs::read(&file).unwrap();
        std::fs::remove_file(file).unwrap();
        let added = upload(&place, &bytes, 1000);
        assert_eq!(added["added"], true, "{added}");
        assert!(
            added["message"].as_str().unwrap().contains("demo"),
            "{added}"
        );
        let state = place.call("state", &json!({}));
        assert_eq!(state["released"][0]["package"], "demo");
        // Nothing is left of the upload.
        let left: Vec<_> = std::fs::read_dir(place.path("incoming")).unwrap().collect();
        assert!(left.is_empty(), "{left:?}");

        let release = json!({ "package": "demo", "version": "1.0-1" });
        let yanked = place.call(
            "yank",
            &json!({ "package": "demo", "version": "1.0-1", "reason": "broken" }),
        );
        assert!(ok(&yanked), "{yanked}");
        let state = place.call("state", &json!({}));
        assert_eq!(state["released"][0]["withdrawn"], true);
        assert!(ok(&place.call("unyank", &release)));
        let moved = place.call(
            "move",
            &json!({ "package": "demo", "version": "1.0-1", "channel": "beta" }),
        );
        assert!(ok(&moved), "{moved}");

        assert!(ok(&place.call("feed-create", &json!({ "feed": "family" }))));
        assert!(ok(&place.call(
            "feed-add",
            &json!({ "feed": "family", "packages": ["demo"] })
        )));
        let key = place.call(
            "key-create",
            &json!({ "feed": "family", "key": "annas-nas", "days": 30 }),
        );
        assert!(
            key["path"]
                .as_str()
                .unwrap()
                .starts_with("/f/nasdepotfeed_"),
            "{key}"
        );
        let state = place.call("state", &json!({}));
        assert_eq!(state["feeds"][0]["feed"], "family");
        assert_eq!(state["feeds"][0]["keys"][0]["name"], "annas-nas");
        assert!(ok(&place.call(
            "key-revoke",
            &json!({ "feed": "family", "key": "annas-nas" })
        )));

        // What the commands refuse, the app is told in its language.
        let refused = place.call("feed-create", &json!({ "feed": "family" }));
        assert_eq!(refused["error"], "refused", "{refused}");
        assert_ne!(refused["detail"], "");
    }

    /// On DSM 7.2 the kernel offers neither Landlock nor seccomp; the app says so
    /// instead of promising protection that is not there.
    #[test]
    fn the_app_says_which_safeguards_the_kernel_offers() {
        let place = Place::new(1);
        let state = place.call("state", &json!({}));
        assert!(
            state["landlock"].is_boolean() && state["seccomp"].is_boolean(),
            "{state}"
        );
        let required = std::env::var("NASDEPOT_REQUIRE").unwrap_or_default();
        for layer in ["landlock", "seccomp"] {
            if required.split(',').any(|r| r == layer) {
                assert_eq!(state[layer], true, "{layer}");
            }
        }
    }

    #[test]
    fn nothing_from_the_app_becomes_an_option_or_a_path() {
        let place = Place::new(1);
        for (action, body) in [
            ("feed-create", json!({ "feed": "--config=/etc/passwd" })),
            ("feed-create", json!({ "feed": "../x" })),
            (
                "approve",
                json!({ "package": "demo", "version": "1", "sha256": "../../x" }),
            ),
            ("yank", json!({ "package": "-x", "version": "1" })),
            (
                "move",
                json!({ "package": "demo", "version": "1", "channel": "nightly" }),
            ),
            (
                "token-create",
                json!({ "name": "ci", "rights": ["root"], "packages": ["*"] }),
            ),
            ("upload-end", json!({ "id": "../../etc/passwd" })),
        ] {
            let answer = place.call(action, &body);
            assert_eq!(answer["error"], "invalid", "{action} {body}: {answer}");
        }
        let unknown = place.call("shell", &json!({}));
        assert_eq!(unknown["error"], "unknown-action");
    }

    #[test]
    fn uploads_arrive_whole_and_in_order_or_not_at_all() {
        let place = Place::new(1);
        let begun = place.call("upload-begin", &json!({ "size": 10 }));
        let id = begun["id"].as_str().unwrap();
        let late = place.ask("upload-chunk", b"abc", &format!("&id={id}&offset=3"), true);
        assert_eq!(late["error"], "out-of-order");
        let first = place.ask(
            "upload-chunk",
            b"abcdef",
            &format!("&id={id}&offset=0"),
            true,
        );
        assert!(ok(&first));
        let too_much = place.ask(
            "upload-chunk",
            b"ghijkl",
            &format!("&id={id}&offset=6"),
            true,
        );
        assert_eq!(too_much["error"], "out-of-order");
        let early = place.call("upload-end", &json!({ "id": id }));
        assert_eq!(early["error"], "incomplete");
        assert!(ok(&place.ask(
            "upload-chunk",
            b"ghij",
            &format!("&id={id}&offset=6"),
            true
        )));
        // Ten bytes are no package: refused, and the file is gone.
        let refused = place.call("upload-end", &json!({ "id": id }));
        assert_eq!(refused["added"], false, "{refused}");
        assert!(
            std::fs::read_dir(place.path("incoming"))
                .unwrap()
                .next()
                .is_none()
        );
        let gone = place.call("upload-end", &json!({ "id": id }));
        assert_eq!(gone["error"], "gone");
        let large = place.call("upload-begin", &json!({ "size": 1_u64 << 40 }));
        assert_eq!(large["error"], "too-large");
    }

    #[test]
    fn settings_that_would_not_work_are_not_written() {
        let place = Place::new(1);
        let before = std::fs::read_to_string(place.path("nasdepot.toml")).unwrap();
        for body in [
            json!({ "reach": "home", "port": 8086 }),
            json!({ "reach": "internet", "port": 8086, "public_url": "nonsense" }),
            json!({ "reach": "local", "port": 22 }),
        ] {
            let answer = place.call("settings-save", &body);
            assert!(!ok(&answer), "{body}: {answer}");
        }
        assert_eq!(
            std::fs::read_to_string(place.path("nasdepot.toml")).unwrap(),
            before
        );
        assert!(!place.path("nasdepot.toml.new").exists());
    }

    /// The server sees the new settings and stops with 75, so that the package
    /// starts it again.
    #[test]
    fn saved_settings_start_the_server_again() {
        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let place = Place::new(port);
        let config = place.path("nasdepot.toml");
        let mut server = program(&[
            "serve",
            "--config",
            config.to_str().unwrap(),
            "--exit-on-config-change",
        ])
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
        let started = std::time::Instant::now();
        while place.call("state", &json!({}))["running"] != true {
            assert!(started.elapsed().as_secs() < 30, "the server did not start");
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let saved = place.call(
            "settings-save",
            &json!({ "reach": "internet", "port": port, "public_url": "https://spk.example.com", "beta": "never" }),
        );
        assert!(ok(&saved), "{saved}");
        let code = wait(&mut server, 20);
        assert_eq!(code, Some(75));
        let state = place.call("state", &json!({}));
        assert_eq!(state["settings"]["reach"], "internet");
        assert_eq!(state["settings"]["beta"], "never");
        assert_eq!(state["settings"]["public_url"], "https://spk.example.com");
    }

    fn wait(child: &mut std::process::Child, seconds: u64) -> Option<i32> {
        let started = std::time::Instant::now();
        loop {
            if let Some(status) = child.try_wait().unwrap() {
                return status.code();
            }
            if started.elapsed().as_secs() > seconds {
                let _ = child.kill();
                return None;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }
}
