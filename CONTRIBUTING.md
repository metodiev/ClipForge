# Contributing to ClipForge

Thanks for helping build ClipForge. This project values correctness, privacy and
maintainability over speed of delivery.

## Getting started

```bash
git clone https://github.com/metodiev/ClipForge.git
cd ClipForge
pnpm install
cargo test -p clipforge-core
```

Requirements: Rust stable (2021 edition), Node.js 20+, pnpm 10.

## Project layout

- `crates/clipforge-core` — portable logic. **Must not** depend on Tauri or OS
  crates; this keeps it testable everywhere and prevents UI coupling.
- `src-tauri` — Tauri shell and OS integration. Thin: validate input, lock state,
  call the core, map errors. No business rules here.
- `src` — React frontend. Talk to Rust only through `src/lib/backend.ts`.
- `migrations` — append-only SQL. Never edit a shipped migration.

## Making changes

1. Open an issue describing the problem before large changes.
2. Add or update tests with the change. Storage changes need a test in
   `crates/clipforge-core/tests/`.
3. Keep commits focused; explain *why* in the message.
4. Run before pushing:

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test -p clipforge-core
pnpm test
pnpm build
```

## UI development without Rust

The frontend can run against an in-memory backend with realistic data. This is
how the UI is developed and reviewed without building the desktop shell:

```bash
VITE_CLIPFORGE_MOCK=1 pnpm dev
```

`src/lib/mock-backend.ts` implements the same snake_case IPC contract as the Rust
commands; it is excluded from production bundles (the flag is a compile-time
constant, so the import is dead-code eliminated). When you add a command, add it
to the mock as well, and add a component or App test under `src/`.

Component tests use jsdom via a `@vitest-environment jsdom` docblock; pure logic
tests stay in the default node environment because they are faster.

## Code guidelines

- Handle every `Result`; never swallow errors silently.
- Never log clipboard content, secrets or database payloads.
- Platform-specific code goes in `src-tauri/src/platform/<os>.rs`, behind a
  trait or `#[cfg]` module; no `cfg` branches in the core.
- Prefer existing dependencies to new ones; justify additions in the PR.
- Document behaviour that users cannot discover from the UI (Wayland limits,
  permission requirements, signing).

## Tests

- Rust unit tests live next to the code (`#[cfg(test)] mod tests`).
- Cross-cutting storage behaviour lives in `crates/clipforge-core/tests/`.
- Frontend unit tests use Vitest (`*.test.ts`).
- E2E tests (Phase 6) use Playwright against the Tauri build.

## Commit messages

Conventional style is appreciated: `feat:`, `fix:`, `docs:`, `test:`, `chore:`.
Reference issues (`Closes #12`).

## License

By contributing you agree your work is licensed under the MIT License.
