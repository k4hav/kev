//! Logic shared by every platform. No OS-specific code here.

pub mod lists;
pub mod net;
pub mod offline;
pub mod pages;
pub mod privacy;
pub mod safety;
pub mod search;
pub mod store;

use std::net::Ipv4Addr;

pub const HOME_PAGE: &str = "kev://home";

/// Turns user input into a URL: a web address is opened, anything else is searched.
/// `search` is the search engine address that the query is added to.
pub fn normalize_url(input: Option<&str>, search: &str) -> String {
    let text = input.map(str::trim).unwrap_or_default();
    if text.is_empty() {
        return HOME_PAGE.to_string();
    }
    if text.contains(' ') {
        return search_url(search, text);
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
        search_url(search, text)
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

fn search_url(search: &str, query: &str) -> String {
    let mut url = search.to_string();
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

    const SEARCH: &str = "https://duckduckgo.com/?q=";

    fn open(text: &str) -> String {
        normalize_url(Some(text), SEARCH)
    }

    #[test]
    fn empty_input_opens_home_page() {
        assert_eq!(normalize_url(None, SEARCH), HOME_PAGE);
        assert_eq!(open("  "), HOME_PAGE);
    }

    #[test]
    fn adds_https_only_when_missing() {
        assert_eq!(open("youtube.com"), "https://youtube.com");
        assert_eq!(open("http://a.com"), "http://a.com");
        assert_eq!(open("localhost:3000"), "http://localhost:3000");
        assert_eq!(open("192.168.1.1"), "http://192.168.1.1");
        assert_eq!(open("about:blank"), "about:blank");
    }

    #[test]
    fn other_text_is_searched() {
        assert_eq!(open("rust"), format!("{SEARCH}rust"));
        assert_eq!(open("c++ & rust"), format!("{SEARCH}c%2B%2B+%26+rust"));
    }

    #[test]
    fn settings_need_the_secret_token() {
        let good = "kev://set?token=abc&key=accent&value=blue";
        assert_eq!(
            pages::parse_action(good, "abc"),
            Some(("accent".into(), "blue".into()))
        );
        assert_eq!(pages::parse_action(good, "other"), None);
    }
}
