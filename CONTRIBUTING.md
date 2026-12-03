# Contributing to CloudBridge

Thank you for contributing to CloudBridge! We follow a structured, transparent Pull Request workflow so every change is small, reviewable, tested, and secure.

## Branch & Commit Conventions

- Keep `main` as the stable integration branch.
- Create a dedicated branch for every PR:
  - `feature/<topic>`
  - `fix/<topic>`
  - `security/<topic>`
  - `test/<topic>`
  - `chore/<topic>`
  - `docs/<topic>`
- Use [Conventional Commits](https://www.conventionalcommits.org/):
  - `feat: ...`, `fix: ...`, `security: ...`, `test: ...`, `docs: ...`, `refactor: ...`, `chore: ...`

## Pull Request Checklist

1. Keep each PR focused on one logical objective.
2. Never commit OAuth secrets, API keys, tokens, or `rclone.conf` files.
3. Never use `unwrap()` in production Rust paths where typed errors belong.
4. Never invoke arbitrary shell commands or shell interpolation for Rclone or OS operations.
5. Run linting, formatting, and tests before opening a PR:
   - Frontend: `npm run lint && npm test`
   - Rust: `cargo fmt --check && cargo clippy -- -D warnings && cargo test`
6. Fill out `.github/PULL_REQUEST_TEMPLATE.md` completely, including actual test results.
7. Update `docs/PULL_REQUEST_ROADMAP.md` and `CHANGELOG.md` as appropriate.
