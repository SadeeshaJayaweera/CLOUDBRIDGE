<p align="center">
  <img src="src/assets/cloudbridge-logo.png" alt="CloudBridge Logo" width="88" />
</p>

<h1 align="center">CloudBridge</h1>

<p align="center">
  <strong>Move your cloud. Your way.</strong>
</p>

<p align="center">
  A free, open-source, local-first desktop application for cloud-to-cloud migration and synchronization on macOS and Windows — with zero CloudBridge servers, subscriptions, or telemetry.
</p>

---

## Application Preview

![CloudBridge Dashboard](docs/screenshots/dashboard.png)

---

## Core Capabilities

- **Multi-Account Cloud Management:** Connect and manage **Microsoft OneDrive**, **Google Drive**, and **MEGA** accounts with credentials stored exclusively in **macOS Keychain** or **Windows Credential Manager**.
- **Cloud Explorer:** Browse remote folders with breadcrumb navigation, `Up` traversal, folder creation, and explicit backend error reporting.
- **8-Step Migration Wizard:** Choose source/destination providers and accounts, browse remote folders inline, configure conflict policies (`skip`, `keep_both`, `replace`), preview file counts, sizes, and destination conflicts, and launch queued transfers.
- **Reliable Transfer Queue & Recovery:** Persistent SQLite job tracking, bounded exponential-backoff retries, live `"transfer-progress"` event streaming, pause/resume/cancel controls, startup recovery for interrupted jobs, and post-transfer verification (`rclone check`).
- **Synchronization Engine:** One-way and incremental sync using persisted `sync_baselines`, dry-run change previews, scheduled intervals/cron evaluation, capability-guarded bidirectional sync, and a **Conflicts** resolution queue.
- **System Diagnostics:** Built-in **Diagnostics** view reporting bundled Rclone sidecar version/path, per-account remote validity, keychain token presence, OAuth client ID configuration, live root-listing checks, the last 50 redacted activity logs, and one-click **Copy Diagnostics** with secret redaction.

> **Transparency note on transfers:** Cross-provider transfers stream through your own machine and internet connection via the bundled Rclone sidecar rather than a CloudBridge server. CloudBridge never advertises server-to-server transfers across different cloud providers.

---

## Supported Providers & OAuth Notes

| Provider | Auth Method | Capabilities & Notes |
|---|---|---|
| **Microsoft OneDrive** | Rclone OAuth or custom Azure OAuth 2.0 + PKCE | Supports recursive listing, resumable uploads, and content hashes. |
| **Google Drive** | Rclone OAuth or custom Google Desktop OAuth 2.0 + PKCE | Supports recursive listing, content hashes, and conflict detection. If Rclone's shared public OAuth client (`project_number:202264815644`) hits `403 RATE_LIMIT_EXCEEDED`, expand **Advanced: Use custom Google Client ID** in **Cloud Accounts** and supply your own Google Cloud Desktop OAuth **Client ID** and **Client Secret**. |
| **MEGA** | Email + password (obscured via `rclone obscure`) | Supports listing, copy, and size-based verification; bidirectional sync is blocked by capability guard because MEGA lacks reliable delta/modtime guarantees. |

See [docs/PROVIDERS.md](docs/PROVIDERS.md) for detailed provider setup and limitations.

---

## Architecture

CloudBridge is built on **Tauri 2** with a strict separation between the React/TypeScript UI and the Rust backend:

```mermaid
flowchart LR
    UI["React + TypeScript UI<br/>(Vite, Tailwind, shadcn/ui)"]
    IPC["Tauri 2 IPC<br/>(Strict Capabilities & CSP)"]
    CORE["Rust Core Services<br/>(AccountManager, CloudExplorer,<br/>MigrationPlanner, TransferQueue,<br/>SyncManager, Diagnostics)"]
    RCLONE["Bundled Rclone Sidecar<br/>(Allowlisted Subcommands +<br/>Ephemeral 0600 rclone.conf)"]
    DB["SQLite<br/>(Versioned Migrations)"]
    KEYCHAIN["OS Keyring<br/>(macOS Keychain /<br/>Windows Credential Manager)"]

    UI <--> IPC
    IPC <--> CORE
    CORE <--> RCLONE
    CORE <--> DB
    CORE <--> KEYCHAIN
```

### Technology Stack

- **Desktop Shell:** Tauri 2 (`src-tauri/tauri.conf.json`, `capabilities/default.json`)
- **Frontend:** React 19, TypeScript (strict), Vite 6, Tailwind CSS v4, Lucide icons (`src/`)
- **Backend:** Rust, Tokio async runtime, `rusqlite` (bundled SQLite), `keyring`, `reqwest`, `sha2`, `zeroize` (`src-tauri/src/`)
- **Transfer Engine:** Bundled Rclone `v1.68.2` sidecar (`src-tauri/binaries/`) invoked via `RcloneProcessManager` with strict argument and path-traversal validation

### Security & Privacy Model

- **Zero Plaintext Secrets in SQLite or Logs:** Account tokens and obscured passwords are stored only in macOS Keychain or Windows Credential Manager (`CredentialManager`). SQLite stores only opaque `credential_ref` identifiers.
- **Ephemeral Rclone Configs:** `EphemeralConfigFile` writes a `0600` `rclone.conf` inside a `0700` temporary directory for the duration of a single command, then zeroes the file contents and deletes it on `Drop`.
- **Command & Path Hardening:** `RcloneProcessManager` enforces an explicit subcommand allowlist (`version`, `lsjson`, `mkdir`, `copy`, `sync`, `check`, `about`, `obscure`, `authorize`), blocks `--config` injection, and rejects `..` path traversal.
- **Redacted Diagnostics:** Activity logs, transfer reports, and the **Copy Diagnostics** export strip `access_token`, `refresh_token`, `client_secret`, and `password` values via `redact_sensitive`.

See [docs/SECURITY.md](docs/SECURITY.md) and [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for full details.

### Database Schema

SQLite (`cloudbridge.db` in the OS app-data directory) uses versioned SQL migrations (`src-tauri/src/db/mod.rs`) with foreign keys enabled:

- `accounts` — Connected cloud accounts and `credential_ref` pointers
- `transfers` & `transfer_items` — Persistent migration jobs, progress, retries, and checksum status
- `sync_profiles`, `sync_runs`, `sync_baselines` — Sync schedules, run history, and incremental file state snapshots
- `conflicts` — Detected dual-modification / delete conflicts awaiting user resolution
- `activity_logs` & `settings` — Local audit trail and user preferences (theme, transfer concurrency)

See [docs/DATABASE.md](docs/DATABASE.md) for the complete schema reference.

---

## Project Structure

```text
CLOUDBRIDGE/
├── src/                        # React + TypeScript frontend
│   ├── assets/                 # App logo (cloudbridge-logo.png)
│   ├── components/             # AppShell, Sidebar, TopBar, ThemeToggle, shadcn/ui primitives
│   ├── features/               # Dashboard, Cloud Accounts, Explorer, Migration, Transfers, Sync, Conflicts, History, Settings, Diagnostics, Security, About
│   ├── hooks/                  # Theme persistence hook
│   ├── lib/                    # Typed Tauri IPC wrappers (tauri.ts) & formatting helpers
│   └── App.test.tsx            # Frontend Vitest + Testing Library suite
├── src-tauri/                  # Rust + Tauri 2 backend
│   ├── binaries/               # Platform Rclone sidecar binaries (externalBin)
│   ├── capabilities/           # Tauri 2 capability permissions
│   ├── icons/                  # macOS (.icns), Windows (.ico), and PNG app icons
│   ├── src/
│   │   ├── commands/           # Strictly typed #[tauri::command] handlers
│   │   ├── core/               # AccountManager, CloudExplorer
│   │   ├── db/                 # SQLite manager & versioned migrations
│   │   ├── migration/          # MigrationPlanner, MigrationExecutor, TransferQueue, Verifier, Report
│   │   ├── providers/          # OneDrive, Google Drive, MEGA, PKCE OAuth, Rclone ops
│   │   ├── rclone/             # RcloneProcessManager & EphemeralConfigFile
│   │   ├── security/           # Keyring backend & secret redaction
│   │   └── sync/               # SyncManager, ChangeDetector, ConflictResolver, SyncScheduler
│   └── tests/                  # Integration tests (local Rclone copy, recovery, redaction)
├── scripts/                    # Sidecar fetch scripts (fetch-rclone.sh, fetch-rclone.ps1)
└── docs/                       # Architecture, Security, Database, Providers, Sync, Audit docs
```

---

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

### Fetching the Rclone Sidecar

- **macOS / Linux:** `./scripts/fetch-rclone.sh`
- **Windows (PowerShell):** `./scripts/fetch-rclone.ps1`

### Verification & Test Suite

```bash
# Frontend TypeScript check, Vitest suite, and production build
npm run lint
npm test
npm run build

# Rust formatting, Clippy (warnings as errors), and unit + integration tests
cd src-tauri
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

---

## Documentation

- [Architecture](docs/ARCHITECTURE.md)
- [Security](docs/SECURITY.md)
- [Database Schema](docs/DATABASE.md)
- [Providers & Limitations](docs/PROVIDERS.md)
- [Sync Engine](docs/SYNC_ENGINE.md)
- [Production Readiness Audit](docs/PRODUCTION_READINESS_AUDIT.md)
- [Pull Request Roadmap](docs/PULL_REQUEST_ROADMAP.md)
- [Third-Party Licenses](docs/THIRD_PARTY_LICENSES.md)
- [Contributing](CONTRIBUTING.md)
- [Security Policy](SECURITY.md)
- [Changelog](CHANGELOG.md)

---

## License

MIT License — see [LICENSE](LICENSE). Subject to third-party license compliance (including bundled Rclone — see [docs/THIRD_PARTY_LICENSES.md](docs/THIRD_PARTY_LICENSES.md)).
