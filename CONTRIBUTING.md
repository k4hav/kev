# Contributing to kev

Thanks for wanting to help! kev is a young, lightweight browser written in Rust.

## Where to start

- **Bugs and ideas:** [open an issue](https://github.com/k4hav/kev/issues/new/choose).
- **Security problems:** never in a public issue, see [SECURITY.md](https://github.com/k4hav/kev/blob/main/SECURITY.md).
- **Something to work on:** any open issue. Comment on it first, so two people don't build the same thing.

## Building

You need stable [Rust](https://rustup.rs). On Linux also install the system libraries:

```bash
# Arch
sudo pacman -S --needed base-devel webkit2gtk-4.1 gtk3 gst-plugins-good gst-libav
# Debian / Ubuntu
sudo apt install build-essential libwebkit2gtk-4.1-dev libgtk-3-dev
```

```bash
cargo run --release -p kev-app   # run it
cargo test -p kev-core           # run the tests
```

## Project layout

| Folder | What goes here |
| --- | --- |
| `crates/kev-app` | Entry point and window setup |
| `crates/kev-core` | Shared logic, no OS-specific code |
| `crates/kev-linux` | Linux (WebKitGTK): tabs, theme, ad blocker |
| `crates/kev-windows` | Windows (WebView2), early stage |
| `crates/kev-macos` | macOS (WKWebView), early stage |

## How to send a pull request

1. Fork the repository and clone your fork.
2. Create a branch: `git checkout -b fix-address-bar`
3. Make your change, then build and try it.
4. Commit: `git commit -m "Fix address bar focus"`
5. Push: `git push origin fix-address-bar`
6. Open a pull request against `main` and fill in the template.

## Rules

- One change per pull request. Small ones are reviewed faster.
- Say what was wrong and how you tested the fix. Add a screenshot for anything visible.
- If you could not test on some OS, just say so.
- Features that change browsing behaviour are off by default and can be switched on.
- Keep RAM use in mind. Explain why a new dependency is needed.
- Code, comments and commit messages are in English. Commit titles stay under 72 characters.
- Don't reformat files you didn't change.

## License

By sending a pull request you agree that your contribution is released under the [LICENSE](https://github.com/k4hav/kev/blob/main/LICENSE) of this project.
