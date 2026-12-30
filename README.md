# Kev

<p align="center">
  <strong>A lightweight, fast, privacy-focused browser built with Rust.</strong>
</p>

<p align="center">
  Built for speed. Designed for privacy. Made to stay lightweight.
</p>

---

## About

**Kev** is an open-source, lightweight, cross-platform web browser written in Rust.

The project aims to provide a fast and efficient browsing experience while keeping memory consumption, background resource usage, and unnecessary overhead to a minimum.

Inspired by the need for a simpler and more resource-efficient alternative to traditional browsers, Kev aims to combine essential browsing features with built-in ad blocking, privacy protection, and offline browsing capabilities.

The long-term goal is to create a browser that feels fast, stays lightweight, and gives users more control over their browsing experience.

## Project Status
## Project Status

**Kev is currently in its early stages of development. The developer is also busy completing their academic syllabus, so development is progressing a little slowly for now.**

This project has just started, and its core architecture and essential features are still under development.

It is not yet ready for everyday use or production environments. Features, architecture, and implementation details may change as development progresses.

Contributions, ideas, suggestions, and feedback are welcome.

## Vision & Goals

Kev aims to provide:

- **Lightweight Performance** – Minimize memory consumption and unnecessary background processes.
- **Fast Browsing** – Focus on quick startup, responsive navigation, and efficient resource usage.
- **Built-in Ad Blocking** – Block unwanted advertisements, trackers, and intrusive web elements without requiring additional extensions.
- **Privacy First** – Reduce unnecessary tracking and give users greater control over their browsing data.
- **Offline Browsing** – Save webpages and access previously stored content without an internet connection.
- **Online Search** – Search the web using integrated search engines.
- **Cross-Platform Support** – Bring a consistent browsing experience to Linux, Windows, and macOS.

## Planned Features

The following features represent the project's development direction. They are not necessarily implemented yet.

- [ ] Basic browser interface and navigation
- [ ] Address bar and integrated web search
- [ ] Tab management
- [ ] Bookmarks and browsing history
- [ ] Fast startup and optimized resource usage
- [ ] Built-in advertisement and tracker blocking
- [ ] Customizable search engines
- [ ] Private browsing mode
- [ ] Download manager
- [ ] Save webpages for offline access
- [ ] Offline browsing and local content search
- [ ] Cross-platform support
- [ ] Keyboard shortcuts
- [ ] Additional privacy and security features

## Technology Stack

Kev is being developed with a Rust-based architecture.

| Component          | Technology                  |
| ------------------ | --------------------------- |
| Core               | Rust                        |
| Linux Web Engine   | WebKitGTK                   |
| Windows Web Engine | WebView2                    |
| macOS Web Engine   | WKWebView                   |
| Ad Blocking        | Planned: Brave adblock-rust |

The project uses platform-provided web engines rather than implementing a complete browser rendering engine from scratch.

## Platform Support

Kev aims to support:

- Linux
- Windows
- macOS

Linux is the initial development target. Windows and macOS support are part of the long-term development roadmap.

Actual compatibility and installation requirements will depend on platform-specific dependencies and testing.

## Performance Philosophy

Kev is being designed with resource efficiency as a core priority.

The project aims to:

- Keep idle memory usage low.
- Avoid unnecessary background activity.
- Minimize resource consumption across multiple tabs.
- Optimize startup and navigation performance.
- Keep the application lightweight without compromising essential browsing functionality.

Performance improvements will be evaluated through actual testing and benchmarking rather than assumptions based on the programming language alone.

## Getting Started

Kev is currently under active development.

Installation instructions and stable release packages will be provided as the project becomes more mature.

For now, developers interested in the project can explore the source code and follow its development.

## Contributing

Kev is an open-source project, and contributions are welcome.

Whether you want to report a bug, suggest an improvement, discuss an idea, or contribute code, your participation is appreciated.

Before submitting a pull request, please check the project's contribution guidelines.

## Disclaimer

Kev is an experimental project under active development.

It is not affiliated with or endorsed by Brave, WebKit, Microsoft, or Apple.

The project does not guarantee production-level stability, security, or performance at its current stage.

## License

Kev is licensed under the Apache License, Version 2.0.

See the [LICENSE](LICENSE) file for details.
