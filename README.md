# ClipForge

A fast, privacy-first, open-source clipboard manager for **Windows, Linux and
macOS**. ClipForge captures what you copy, keeps a local searchable history, and
puts it back on the clipboard in one keystroke.

- **Local-first and private** — clipboard data never leaves your machine; there is
  no telemetry and no network code in the app.
- **Fast** — SQLite with FTS5 search, keyset pagination and an image store that
  keeps list queries off the blob path. Designed for 50,000+ entries.
- **Native feel** — Tauri 2 with the OS webview: small binaries, low memory.
- **Open** — MIT licensed, documented architecture, contribution-friendly.

## Status

Phase 1 (foundation) is implemented and tested:

| Area | State |
| --- | --- |
| Architecture, stack decisions, risk register | ✅ [docs/architecture.md](docs/architecture.md) |
| SQLite schema + embedded migrations | ✅ [migrations/0001_init.sql](migrations/0001_init.sql), [docs/database.md](docs/database.md) |
| Storage: entries, dedupe/promotion, soft delete, retention, trimming | ✅ `clipforge-core` (81 tests) |
| Search: FTS5 trigram + LIKE fallback, filters, keyset pagination | ✅ |
| Classification (text/code/url/email/image/files), previews, hashing | ✅ |
| Privacy gate: excluded apps, sensitive-content detection, size limits | ✅ |
| Settings validation + persistence, live reload | ✅ |
| Custom collections | ✅ |
| Measured 50k-entry performance baseline | ✅ [docs/performance.md](docs/performance.md) |
| Clipboard monitor: change detection, duplicate promotion, self-write suppression, pause/resume | ✅ logic tested (11 monitor tests) |
| Capture: text, HTML, PNG images, file lists | 🟡 implemented, needs a real desktop to verify |
| Copy-back to the clipboard (all four payload kinds) | ✅ payload reconstruction tested; clipboard write needs a desktop |
| Platform source attribution | ✅ macOS · 🟡 Windows · ⛔ Linux (documented) |
| UI: day-grouped list, infinite scroll, search, preview, pin/favorite, collections, settings | ✅ 59 frontend tests + browser-verified |
| Keyboard: ↑/↓, Enter to copy, Delete, P/F, / and ⌘F | ✅ tested |
| System tray, global shortcut, autostart, close-to-tray | ✅ shortcut registered on macOS; tray/autostart need a desktop check |
| Encryption at rest (SQLCipher) | ⏳ Phase 5, not implemented |
| Installers, signing, release automation | ⏳ Phase 7 |

Clipboard capture is implemented but has **not** been exercised against a real
desktop pasteboard yet — the development environment used to build it has no
display server. Run the manual checks in
[docs/platform-matrix.md](docs/platform-matrix.md) before relying on it. Nothing
in this repository claims to work that has not been tested.

## Repository layout

```text
crates/clipforge-core/   Platform-independent logic (Rust library)
  src/storage/           SQLite: migrations, entries, collections
  tests/history.rs       Storage/search integration tests
src-tauri/               Tauri shell: commands + OS integration (Phase 2+)
src/                     React + TypeScript + Tailwind frontend
migrations/              SQL migrations (embedded into the binary)
docs/                    Architecture, database design
scripts/                 Developer utilities
.github/workflows/       CI: test/build on macOS, Windows, Linux
```

## Development

Prerequisites: Rust stable, Node.js 20+, pnpm 10.

```bash
pnpm install            # frontend dependencies
pnpm tauri dev          # run the desktop app (captures the clipboard)
pnpm test               # Vitest unit + component tests
pnpm build              # TypeScript + Vite production build

# Work on the UI without Rust: an in-memory backend with realistic data.
VITE_CLIPFORGE_MOCK=1 pnpm dev

cargo test --workspace                  # core, shell and storage tests
cargo test -p clipforge --test clipboard -- --ignored   # real clipboard round-trip
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
```

The core crate has no OS or GUI dependencies, so `cargo test -p clipforge-core`
runs identically on every platform and in CI. The clipboard integration tests are
`#[ignore]`d because they overwrite your clipboard and need a desktop session.

## Using ClipForge

| Action | Shortcut |
| --- | --- |
| Focus search | `⌘F` / `Ctrl+F` or `/` |
| Move selection | `↑` / `↓` |
| Copy selected entry back | `Enter` or double-click |
| Delete selected entry | `Delete` |
| Pin / favourite selected entry | `P` / `F` |
| Clear search | `Esc` |
| Pause or resume capture | Toolbar button, monitor banner, or the tray menu |
| Open / hide ClipForge from anywhere | `⌘⇧V` / `Ctrl+Shift+V` (configurable) |

## Design principles

1. Cross-platform correctness over convenience; OS differences are explicit.
2. Privacy by default: local storage, no content in logs, exclusions first.
3. Small, testable modules; the core never depends on the UI or Tauri.
4. Measure before claiming performance.
5. No placeholder features presented as finished.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Security reports: [SECURITY.md](SECURITY.md).

## License

MIT — see [LICENSE](LICENSE).