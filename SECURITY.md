# Security Policy

Security and user privacy are foundational to CloudBridge.

## Core Security Guarantees

- **Zero Central Servers:** CloudBridge runs locally on your computer. There is no CloudBridge account, no central file storage, and no mandatory telemetry.
- **OS-Backed Credential Storage:** OAuth tokens and provider credentials are stored exclusively in **macOS Keychain** or **Windows Credential Manager**. Plaintext tokens are never written to SQLite, frontend storage, or diagnostic logs.
- **OAuth 2.0 + PKCE:** Browser-based OAuth flows use PKCE (`S256`) and cryptographic `state` validation where supported.
- **Controlled Sidecar Execution:** Rclone is executed as a bundled sidecar with structured, validated arguments—never via shell interpolation. Ephemeral Rclone configurations use restrictive file permissions (`0600` on Unix) and are removed immediately after execution.
- **Strict Tauri IPC Boundaries:** The React frontend has no direct access to tokens, filesystem APIs, or shell execution. All inputs are validated in Rust.
- **Data Safety:** Normal migrations never delete source files. Synchronization never silently propagates deletions.

## Reporting a Vulnerability

If you discover a security vulnerability in CloudBridge, please **do not** open a public GitHub issue.

Instead, report it privately via GitHub Security Advisories on the repository (`Security > Advisories > Report a vulnerability`) with:
- A clear description of the vulnerability and potential impact
- Steps to reproduce
- Any suggested remediation

We will acknowledge receipt promptly and coordinate a fix before public disclosure.
