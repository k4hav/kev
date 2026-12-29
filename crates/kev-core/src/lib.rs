//! Logic shared by every platform. No OS-specific code here.

use std::net::Ipv4Addr;

pub const HOME_PAGE: &str = "https://duckduckgo.com";

pub const SEARCH_URL: &str = "https://duckduckgo.com/?q=";

/// Turns user input into a URL: a web address is opened, anything else is searched.
pub fn normalize_url(input: Option<&str>) -> String {
    let text = input.map(str::trim).unwrap_or_default();
    if text.is_empty() {
        return HOME_PAGE.to_string();
    }
    if text.contains(' ') {
        return search_url(text);
    }
    if text.contains("://") || text.starts_with("about:") {
        return text.to_string();
    }
    let host = text.split(['/', '?', '#']).next().unwrap_or_default();
    if is_local(host) {
        format!("http://{text}")
    } else if host.contains('.') {
        format!("https://{text}")
    } else {
        search_url(text)
    }
}

/// localhost and private IP addresses usually have no HTTPS certificate.
fn is_local(host: &str) -> bool {
    let name = host.split(':').next().unwrap_or_default();
    name == "localhost"
        || name
            .parse::<Ipv4Addr>()
            .is_ok_and(|ip| ip.is_private() || ip.is_loopback())
}

fn search_url(query: &str) -> String {
    let mut url = SEARCH_URL.to_string();
    for byte in query.bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                url.push(byte as char)
            }
            b' ' => url.push('+'),
            _ => url.push_str(&format!("%{byte:02X}")),
        }
    }
    url
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_input_opens_home_page() {
        assert_eq!(normalize_url(None), HOME_PAGE);
        assert_eq!(normalize_url(Some("  ")), HOME_PAGE);
    }

    #[test]
    fn adds_https_only_when_missing() {
        assert_eq!(normalize_url(Some("youtube.com")), "https://youtube.com");
        assert_eq!(normalize_url(Some("http://a.com")), "http://a.com");
        assert_eq!(
            normalize_url(Some("localhost:3000")),
            "http://localhost:3000"
        );
    }

    #[test]
    fn local_addresses_use_http() {
        assert_eq!(normalize_url(Some("192.168.1.1")), "http://192.168.1.1");
        assert_eq!(
            normalize_url(Some("127.0.0.1:8000")),
            "http://127.0.0.1:8000"
        );
        assert_eq!(normalize_url(Some("8.8.8.8")), "https://8.8.8.8");
        assert_eq!(normalize_url(Some("about:blank")), "about:blank");
    }

    #[test]
    fn other_text_is_searched() {
        assert_eq!(normalize_url(Some("rust")), format!("{SEARCH_URL}rust"));
        assert_eq!(
            normalize_url(Some("c++ & rust")),
            format!("{SEARCH_URL}c%2B%2B+%26+rust")
        );
    }
}
