//! Logic shared by every platform. No OS-specific code here.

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
    if text.contains("://") {
        return text.to_string();
    }
    let host = text.split(['/', '?', '#']).next().unwrap_or_default();
    if host == "localhost" || host.starts_with("localhost:") {
        format!("http://{text}")
    } else if host.contains('.') {
        format!("https://{text}")
    } else {
        search_url(text)
    }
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
        assert_eq!(normalize_url(Some("localhost:3000")), "http://localhost:3000");
    }

    #[test]
    fn other_text_is_searched() {
        assert_eq!(normalize_url(Some("rust")), format!("{SEARCH_URL}rust"));
        assert_eq!(normalize_url(Some("c++ & rust")), format!("{SEARCH_URL}c%2B%2B+%26+rust"));
    }
}
