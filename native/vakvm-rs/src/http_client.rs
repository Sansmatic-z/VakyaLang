// HTTP/1.1 client over `std::net::TcpStream` — Rust port of the Python VM's
// `_http_get`/`_http_post`/`_http_put`/`_http_delete`/`_http_download`
// builtins (`runtime/src/vm.py`).
//
// Python semantics: the request succeeds → body as str; ANY failure → the
// string `f"HTTP Error: {e}"` (never an exception). Default User-Agent is
// `VakyaLang/3.0`; timeout 30s.
//
// TLS: the native VM is dependency-free (serde + thiserror only), so https://
// URLs cannot be served here; they return the same `"HTTP Error: ..."` string
// shape as an offline Python run would. Documented in docs/compiler-dialect.md.

use crate::vm::Value;

struct ParsedUrl {
    host: String,
    port: u16,
    path: String,
    https: bool,
}

fn parse_url(url: &str) -> Option<ParsedUrl> {
    let (scheme, rest) = url.split_once("://")?;
    let https = match scheme {
        "http" => false,
        "https" => true,
        _ => return None,
    };
    let (authority, path) = match rest.find('/') {
        Some(index) => (&rest[..index], rest[index..].to_string()),
        None => (rest, "/".to_string()),
    };
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port_text)) => {
            let port = port_text.parse::<u16>().ok()?;
            (host.to_string(), port)
        }
        None => (authority.to_string(), if https { 443 } else { 80 }),
    };
    if host.is_empty() {
        return None;
    }
    Some(ParsedUrl { host, port, path, https })
}

fn build_request(method: &str, url: &ParsedUrl, headers: &[(String, String)], body: Option<&str>) -> String {
    let mut request = format!("{method} {} HTTP/1.1\r\n", url.path);
    request.push_str(&format!("Host: {}\r\n", url.host));
    request.push_str("Connection: close\r\n");
    let has_user_agent = headers
        .iter()
        .any(|(key, _)| key.eq_ignore_ascii_case("user-agent"));
    if !has_user_agent {
        request.push_str("User-Agent: VakyaLang/3.0\r\n");
    }
    for (key, value) in headers {
        request.push_str(&format!("{key}: {value}\r\n"));
    }
    match body {
        Some(text) => {
            request.push_str(&format!("Content-Length: {}\r\n", text.len()));
            request.push_str("\r\n");
            request.push_str(text);
        }
        None => {
            request.push_str("\r\n");
        }
    }
    request
}

/// Python `str(OSError)` for network failures looks like
/// `<urlopen error [Errno 111] Connection refused>` — reproduce that shape
/// from the Rust io::Error (errno + stripped strerror).
fn os_error_string(error: &std::io::Error) -> String {
    let mut text = error.to_string();
    if let Some(errno) = error.raw_os_error() {
        // Rust appends " (os error N)"; Python's strerror does not.
        let suffix = format!(" (os error {errno})");
        if text.ends_with(&suffix) {
            text.truncate(text.len() - suffix.len());
        }
        return format!("<urlopen error [Errno {errno}] {text}>");
    }
    format!("<urlopen error {text}>")
}

fn send_request(host: &str, port: u16, request: &str) -> Result<Vec<u8>, String> {
    use std::io::{Read, Write};
    use std::net::TcpStream;
    use std::time::Duration;

    let mut stream = TcpStream::connect((host, port))
        .map_err(|error| os_error_string(&error))?;
    stream
        .set_read_timeout(Some(Duration::from_secs(30)))
        .map_err(|error| os_error_string(&error))?;
    stream
        .set_write_timeout(Some(Duration::from_secs(30)))
        .map_err(|error| os_error_string(&error))?;
    stream
        .write_all(request.as_bytes())
        .map_err(|error| os_error_string(&error))?;
    let mut response = Vec::new();
    stream
        .read_to_end(&mut response)
        .map_err(|error| os_error_string(&error))?;
    Ok(response)
}

fn decode_chunked(body: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    loop {
        let line_end = body[pos..].windows(2).position(|window| window == b"\r\n")? + pos;
        let size_text = String::from_utf8_lossy(&body[pos..line_end]);
        let size = usize::from_str_radix(size_text.trim().split(';').next()?.trim(), 16).ok()?;
        pos = line_end + 2;
        if size == 0 {
            break;
        }
        if pos + size > body.len() {
            return None;
        }
        out.extend_from_slice(&body[pos..pos + size]);
        pos += size + 2;
    }
    Some(out)
}

struct HttpResponse {
    status: u16,
    reason: String,
    body: String,
}

fn parse_response(raw: &[u8]) -> Option<HttpResponse> {
    let split = raw.windows(4).position(|window| window == b"\r\n\r\n")?;
    let head = String::from_utf8_lossy(&raw[..split]).to_string();
    let mut body = raw[split + 4..].to_vec();
    let mut lines = head.split("\r\n");
    let status_line = lines.next()?;
    let mut parts = status_line.split_whitespace();
    let _version = parts.next()?;
    let status: u16 = parts.next()?.parse().ok()?;
    // Reason phrase may contain spaces ("Not Found"); take the rest of the line.
    let reason = parts.collect::<Vec<&str>>().join(" ");
    let mut headers = Vec::new();
    for line in lines {
        if let Some((key, value)) = line.split_once(':') {
            headers.push((key.trim().to_string(), value.trim().to_string()));
        }
    }
    let chunked = headers.iter().any(|(key, value)| {
        key.eq_ignore_ascii_case("transfer-encoding") && value.to_lowercase().contains("chunked")
    });
    if chunked {
        body = decode_chunked(&body)?;
    }
    Some(HttpResponse { status, reason, body: String::from_utf8_lossy(&body).into_owned() })
}

/// Standard HTTP reason phrases (used when the server omits one).
fn default_reason(status: u16) -> String {
    match status {
        200 => "OK".to_string(),
        201 => "Created".to_string(),
        204 => "No Content".to_string(),
        301 => "Moved Permanently".to_string(),
        302 => "Found".to_string(),
        304 => "Not Modified".to_string(),
        400 => "Bad Request".to_string(),
        401 => "Unauthorized".to_string(),
        403 => "Forbidden".to_string(),
        404 => "Not Found".to_string(),
        405 => "Method Not Allowed".to_string(),
        408 => "Request Timeout".to_string(),
        418 => "I'm a teapot".to_string(),
        500 => "Internal Server Error".to_string(),
        502 => "Bad Gateway".to_string(),
        503 => "Service Unavailable".to_string(),
        other => format!("HTTP {other}"),
    }
}

/// The one entry point used by the जाल_* builtins.
pub fn request(method: &str, url: &str, header_dict: &Value, body: Option<String>) -> Value {
    let mut headers: Vec<(String, String)> = Vec::new();
    if let Value::Dict(items) = header_dict {
        for (key, value) in items.borrow().iter() {
            headers.push((key.stringify(), value.stringify()));
        }
    }
    let parsed = match parse_url(url) {
        Some(parsed) => parsed,
        None => return Value::Str(format!("HTTP Error: unsupported URL: {url}")),
    };
    if parsed.https {
        return Value::Str(format!(
            "HTTP Error: native VM serves http:// URLs only (no TLS): {url}"
        ));
    }
    let request = build_request(method, &parsed, &headers, body.as_deref());
    let raw = match send_request(&parsed.host, parsed.port, &request) {
        Ok(raw) => raw,
        Err(error) => return Value::Str(format!("HTTP Error: {error}")),
    };
    match parse_response(&raw) {
        Some(response) => {
            if (200..300).contains(&response.status) {
                Value::Str(response.body)
            } else {
                // Python urllib raises HTTPError whose str is
                // "HTTP Error {code}: {reason}" — the builtin prefixes
                // "HTTP Error: " on top of it.
                let reason = if response.reason.is_empty() {
                    default_reason(response.status)
                } else {
                    response.reason.clone()
                };
                Value::Str(format!("HTTP Error: HTTP Error {}: {}", response.status, reason))
            }
        }
        None => Value::Str("HTTP Error: <urlopen error malformed HTTP response>".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_parsing() {
        let parsed = parse_url("http://example.com/path?q=1").expect("parses");
        assert_eq!(parsed.host, "example.com");
        assert_eq!(parsed.port, 80);
        assert_eq!(parsed.path, "/path?q=1");
        assert!(!parsed.https);

        let parsed = parse_url("https://example.com").expect("parses");
        assert_eq!(parsed.port, 443);
        assert!(parsed.https);

        assert!(parse_url("ftp://example.com").is_none());
    }

    #[test]
    fn request_building_matches_http_shape() {
        let parsed = ParsedUrl { host: "h".into(), port: 80, path: "/x".into(), https: false };
        let request = build_request("POST", &parsed, &[], Some("abc"));
        assert!(request.starts_with("POST /x HTTP/1.1\r\n"));
        assert!(request.contains("Host: h\r\n"));
        assert!(request.contains("User-Agent: VakyaLang/3.0\r\n"));
        assert!(request.contains("Content-Length: 3\r\n"));
        assert!(request.ends_with("\r\n\r\nabc"));
    }

    #[test]
    fn chunked_decoding() {
        let decoded = decode_chunked(b"4\r\nWiki\r\n5\r\npedia\r\n0\r\n\r\n").expect("decodes");
        assert_eq!(decoded, b"Wikipedia");
    }

    #[test]
    fn response_parsing() {
        let raw = b"HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\n\r\nhello";
        let response = parse_response(raw).expect("parses");
        assert_eq!(response.status, 200);
        assert_eq!(response.body, "hello");
    }
}
