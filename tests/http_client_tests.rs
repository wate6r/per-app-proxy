use per_app_proxy::http_client::HttpClient;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread;

/// Starts a mock HTTP server handling `count` requests.
fn mock_server(status_line: &str, body: &str, count: usize) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let url = format!("http://127.0.0.1:{}", port);

    let status_line = status_line.to_string();
    let body = body.to_string();
    let response = if body.is_empty() {
        format!("{}\r\n\r\n", status_line)
    } else {
        format!(
            "{}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
            status_line,
            body.len(),
            body
        )
    };

    thread::spawn(move || {
        for _ in 0..count {
            if let Ok((mut stream, _)) = listener.accept() {
                let _ = stream.read(&mut [0u8; 8192]);
                let _ = stream.write_all(response.as_bytes());
                let _ = stream.flush();
            }
        }
    });

    url
}

/// Mock server that handles 2 requests with different bodies.
fn mock_server_two(body1: &str, body2: &str) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let url = format!("http://127.0.0.1:{}", port);

    let resp1 = build_response("HTTP/1.1 204 No Content", body1);
    let resp2 = build_response("HTTP/1.1 200 OK", body2);

    thread::spawn(move || {
        if let Ok((mut s, _)) = listener.accept() {
            let _ = s.read(&mut [0u8; 8192]);
            let _ = s.write_all(resp1.as_bytes());
            let _ = s.flush();
            drop(s);
        }
        if let Ok((mut s, _)) = listener.accept() {
            let _ = s.read(&mut [0u8; 8192]);
            let _ = s.write_all(resp2.as_bytes());
            let _ = s.flush();
            drop(s);
        }
    });

    url
}

fn build_response(status_line: &str, body: &str) -> String {
    if body.is_empty() {
        format!("{}\r\n\r\n", status_line)
    } else {
        format!(
            "{}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
            status_line,
            body.len(),
            body
        )
    }
}

// ================ fetch_config tests ================

#[test]
fn fetch_config_success() {
    let body = r#"{"port":7890,"mode":"rule"}"#;
    let url = mock_server("HTTP/1.1 200 OK", body, 1);
    let client = HttpClient::new(&url, None);
    thread::sleep(std::time::Duration::from_millis(30));
    assert_eq!(client.fetch_config().unwrap(), body);
}

#[test]
fn fetch_config_401() {
    let url = mock_server("HTTP/1.1 401 Unauthorized", r#"{}"#, 1);
    let client = HttpClient::new(&url, None);
    thread::sleep(std::time::Duration::from_millis(30));
    assert!(client.fetch_config().is_err());
}

#[test]
fn fetch_config_500() {
    let url = mock_server("HTTP/1.1 500 Internal Server Error", r#"{}"#, 1);
    let client = HttpClient::new(&url, None);
    thread::sleep(std::time::Duration::from_millis(30));
    assert!(client.fetch_config().is_err());
}

#[test]
fn fetch_config_connection_refused() {
    let client = HttpClient::new("http://127.0.0.1:19999", None);
    assert!(client.fetch_config().is_err());
}

// ================ apply_config tests ================

#[test]
fn apply_config_success() {
    let body = r#"{"port":7890}"#;
    let url = mock_server_two("", body);
    let client = HttpClient::new(&url, None);
    thread::sleep(std::time::Duration::from_millis(50));
    assert!(client.apply_config(body).is_ok());
}

#[test]
fn apply_config_invalid_json() {
    let url = mock_server("HTTP/1.1 200 OK", "{}", 1);
    let client = HttpClient::new(&url, None);
    thread::sleep(std::time::Duration::from_millis(30));
    assert!(client.apply_config("not-json").is_err());
}

#[test]
fn apply_config_connection_refused() {
    let client = HttpClient::new("http://127.0.0.1:19999", None);
    assert!(client.apply_config(r#"{"test":true}"#).is_err());
}

#[test]
fn json_comparison_tolerates_reformatting() {
    let sent = r#"{"port":7890,"mode":"rule"}"#;
    let returned = "{\n  \"mode\": \"rule\",\n  \"port\": 7890\n}";
    let url = mock_server_two("", returned);
    let client = HttpClient::new(&url, None);
    thread::sleep(std::time::Duration::from_millis(50));
    assert!(client.apply_config(sent).is_ok());
}
