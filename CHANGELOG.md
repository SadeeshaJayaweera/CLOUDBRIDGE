# Changelog

All notable changes to CloudBridge will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- **PR 01:** Repository foundation, MIT license, security policy, contributing guide, PR template, and 30-PR roadmap.
- **PR 02:** Tauri 2 desktop application and Rust backend skeleton (`AppError`, `get_app_info`).
- **PR 03:** React 19, strict TypeScript, Vite, and Vitest test setup.
- **PR 04:** Tailwind CSS v4 design system tokens and reusable UI primitives (`Button`, `Card`, `Badge`, `EmptyState`).
- **PR 05:** Responsive desktop layout with `Sidebar`, `TopBar`, and `AppShell`.
- **PR 06:** Dashboard interface with real metric cards, honest empty states, Activity History, Security & Privacy, and About views.
- **PR 07:** Persistent Light/Dark/System theme management (`useTheme`, `ThemeToggle`, `SettingsView`).
- **PR 08:** Local SQLite `DatabaseManager` with versioned migrations for all 9 core tables (`accounts`, `transfers`, `transfer_items`, `sync_profiles`, `sync_runs`, `sync_baselines`, `conflicts`, `activity_logs`, `app_settings`).
- **PR 09:** Bundled Rclone (`v1.68.2`) sidecar integration, `RcloneProcessManager`, and `EphemeralConfigFile` (`0600` + zero-on-drop).
- **PR 10:** `CloudProvider` trait, `ProviderCapabilities`, and `ProviderRegistry`.
- **PR 11:** OS-backed `CredentialManager` (macOS Keychain / Windows Credential Manager) and `redact_sensitive` log sanitization.
- **PR 12–14:** `OneDriveProvider`, `GoogleDriveProvider`, and `MegaProvider` with OAuth 2.0 PKCE loopback and explicit provider limitation reporting.
- **PR 15–17:** `AccountManager`, `CloudExplorer`, `MigrationPlanner`, Connected Accounts UI, Cloud Explorer UI, and 8-step Migration Wizard.
- **PR 18–22:** `MigrationExecutor`, persistent `TransferQueue` with configurable concurrency, live progress parsing, pause/resume/cancel, startup recovery, and `ActiveTransfersView`.
- **PR 23–24:** Post-transfer integrity verification (`rclone check --one-way` with `--size-only` fallback) and exportable Markdown/JSON migration reports.
- **PR 25–28:** `SyncManager`, `ChangeDetector`, `SyncScheduler`, `ConflictResolver` with MEGA bidirectional-sync guard, deletion protection, `SyncManagerView`, and `ConflictsView`.
- **PR 29–30:** Security & reliability integration tests (`reliability_and_security.rs`), `ARCHITECTURE.md`, `PROVIDERS.md`, `SYNC_ENGINE.md`, `THIRD_PARTY_LICENSES.md`, and GitHub Actions CI/Release workflows.
