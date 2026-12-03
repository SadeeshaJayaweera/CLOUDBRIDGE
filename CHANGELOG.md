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
