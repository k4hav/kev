//! Kev's own downloads (block lists) must use the same route as web pages.

use std::{process::Command, sync::Mutex};

static PROXY: Mutex<String> = Mutex::new(String::new());

/// Empty means the system's setting.
pub fn set_proxy(address: &str) {
    if let Ok(mut proxy) = PROXY.lock() {
        *proxy = address.to_string();
    }
}

/// `curl`, sent through the proxy if there is one.
pub fn curl() -> Command {
    let mut command = Command::new("curl");
    let proxy = PROXY.lock().map(|p| p.clone()).unwrap_or_default();
    if !proxy.is_empty() {
        command.arg("--proxy").arg(remote_dns(&proxy));
    }
    command
}

/// Lets the proxy look up names, so that they never reach the local network.
fn remote_dns(address: &str) -> String {
    address
        .replacen("socks5://", "socks5h://", 1)
        .replacen("socks4://", "socks4a://", 1)
}

#[cfg(test)]
mod tests {
    #[test]
    fn names_are_looked_up_by_the_proxy() {
        assert_eq!(super::remote_dns("socks5://a:1"), "socks5h://a:1");
        assert_eq!(super::remote_dns("http://a:1"), "http://a:1");
    }
}
