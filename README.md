# CloudBridge

**Move your cloud. Your way.**

CloudBridge is a free, open-source, privacy-first desktop application for migrating and synchronizing files across cloud storage providers—running entirely on your own computer without subscriptions, accounts, or CloudBridge-owned servers.

## Supported Providers (Initial Release)

- **Microsoft OneDrive** (OAuth 2.0 + Microsoft Graph / Rclone)
- **Google Drive** (OAuth 2.0 + Google Drive API / Rclone)
- **MEGA** (Rclone MEGA backend)

> **Transparency note on transfers:** Cross-provider transfers stream through your computer's internet connection using the embedded Rclone engine rather than downloading entire files to disk when avoidable. CloudBridge does not claim direct server-to-server transfers across different cloud providers.

## Technology Stack

- **Desktop:** Tauri 2
- **Frontend:** React, TypeScript (strict), Vite, Tailwind CSS, shadcn/ui, Lucide icons
- **Backend:** Rust, Tokio, SQLite (versioned SQL migrations)
- **Transfer Engine:** Bundled Rclone sidecar with controlled argument validation
- **Security:** macOS Keychain & Windows Credential Manager, OAuth 2.0 with PKCE

## Development Setup

### Prerequisites

- **Node.js** 20+ and `npm`
- **Rust** (stable toolchain via `rustup`)
- **macOS:** Xcode Command Line Tools (`xcode-select --install`)
- **Windows:** Visual Studio Build Tools (C++), WebView2

### Running Locally

```bash
npm install
npm run tauri dev
```

### Running Tests

```bash
# Frontend tests
npm test

# Rust backend tests
cd src-tauri && cargo test
```

## Documentation

- [Architecture](docs/ARCHITECTURE.md) *(planned)*
- [Providers & Limitations](docs/PROVIDERS.md) *(planned)*
- [Sync Engine](docs/SYNC_ENGINE.md) *(planned)*
- [Pull Request Roadmap](docs/PULL_REQUEST_ROADMAP.md)
- [Contributing](CONTRIBUTING.md)
- [Security Policy](SECURITY.md)
- [Changelog](CHANGELOG.md)

## License

MIT License — see [LICENSE](LICENSE). Subject to third-party license compliance (including bundled Rclone).
