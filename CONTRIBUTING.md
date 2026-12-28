# Contributing

| Folder | What goes here |
| --- | --- |
| `crates/kev-app` | Entry point and window setup |
| `crates/kev-core` | Shared logic, no OS-specific code |
| `crates/kev-linux` | Linux only (WebKitGTK) |
| `crates/kev-windows` | Windows only (WebView2) |
| `crates/kev-macos` | macOS only (WKWebView) |

Before a pull request:

```bash
cargo fmt
cargo test -p kev-core
cargo build
```

Write code, comments and commit messages in English.
