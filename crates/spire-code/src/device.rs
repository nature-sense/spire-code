// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) 2026 NatureSense

//! Re-export shim — the board upload helper now lives in [`spire_core::device`].
//!
//! Extracted as part of consolidating shared app machinery into `spire-core`
//! (see `spire-core/docs/app-model-roadmap.md`, Phase 5). This module keeps every
//! existing `crate::device::*` path working unchanged; the tests below exercise
//! the shared code through the re-export.

pub use spire_core::device::*;

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::time::Duration;

    /// A one-shot HTTP server: records the request and answers with `status`.
    fn one_shot_server(
        status: &'static str,
        body: &'static str,
    ) -> (u16, std::sync::mpsc::Receiver<String>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = listener.local_addr().expect("addr").port();
        let (tx, rx) = std::sync::mpsc::channel();

        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buffer = [0u8; 4096];
                let read = stream.read(&mut buffer).unwrap_or(0);
                let _ = tx.send(String::from_utf8_lossy(&buffer[..read]).to_string());

                let response = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(response.as_bytes());
            }
        });

        (port, rx)
    }

    #[test]
    fn upload_endpoint_replaces_the_mcp_path() {
        assert_eq!(
            upload_endpoint("http://rpi5.local:8737/mcp").unwrap(),
            "http://rpi5.local:8737/upload"
        );
        assert_eq!(
            upload_endpoint("http://192.168.1.40:8737/").unwrap(),
            "http://192.168.1.40:8737/upload"
        );
        assert_eq!(
            upload_endpoint("http://192.168.1.40:8737").unwrap(),
            "http://192.168.1.40:8737/upload"
        );

        for bad in ["", "   ", "rpi5.local:8737/mcp", "http:///mcp"] {
            assert!(upload_endpoint(bad).is_err(), "{bad:?} must be rejected");
        }
    }

    #[test]
    fn upload_url_rejects_separators_in_the_name() {
        assert_eq!(
            upload_url("http://rpi5.local:8737/mcp", "ai-traps-tests-rpi5").unwrap(),
            "http://rpi5.local:8737/upload/ai-traps-tests-rpi5"
        );

        assert!(upload_url("http://rpi5.local:8737/mcp", "").is_err());
        assert!(upload_url("http://rpi5.local:8737/mcp", "a/b").is_err());
        assert!(upload_url("http://rpi5.local:8737/mcp", "a\\b").is_err());
    }

    #[tokio::test]
    async fn upload_sends_the_binary_with_the_bearer_token() {
        let (port, captured) = one_shot_server("200 OK", r#"{"stored":"/tmp/smoke.sh"}"#);
        let url = format!("http://127.0.0.1:{port}/upload/smoke.sh");

        let uploaded = upload_binary(&url, Some("board-secret"), "smoke.sh", b"abc")
            .await
            .expect("uploaded");
        assert_eq!(uploaded.name, "smoke.sh");
        assert_eq!(uploaded.bytes, 3);

        let request = captured
            .recv_timeout(Duration::from_secs(5))
            .expect("request captured");
        assert!(
            request.starts_with("PUT /upload/smoke.sh HTTP/1.1"),
            "{request}"
        );
        assert!(
            request
                .to_ascii_lowercase()
                .contains("authorization: bearer board-secret"),
            "{request}"
        );
    }

    #[tokio::test]
    async fn upload_reports_a_rejected_upload() {
        let (port, _captured) = one_shot_server(
            "401 Unauthorized",
            r#"{"error":"missing or invalid bearer token"}"#,
        );
        let url = format!("http://127.0.0.1:{port}/upload/x");

        let err = upload_binary(&url, None, "x", b"abc")
            .await
            .expect_err("must fail");
        assert!(err.contains("401"), "{err}");
        assert!(err.contains("bearer token"), "{err}");
    }
}
