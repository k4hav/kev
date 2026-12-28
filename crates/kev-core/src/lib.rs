//! Logic shared by every platform. No OS-specific code here.

pub const HOME_PAGE: &str = "https://duckduckgo.com";

/// Turns user input into a URL the webview can load.
pub fn normalize_url(input: Option<&str>) -> String {
    match input.map(str::trim) {
        None | Some("") => HOME_PAGE.to_string(),
        Some(url) if url.contains("://") => url.to_string(),
        Some(url) => format!("https://{url}"),
    }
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
    }
}
