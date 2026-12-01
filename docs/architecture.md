# ClipForge architecture

Status: Phase 1 (foundation). This document records the decisions that the rest
of the implementation is built on; it is updated as phases land.

## 1. Stack evaluation

The brief prefers Tauri 2 + React + TypeScript + Rust + SQLite. Each element was
checked against the requirements (cross-platform, low footprint, privacy, test
ability):

| Option | Verdict | Reasoning |
| --- | --- | --- |
| **Tauri 2** (chosen) | Adopt | Uses the OS webview instead of bundling Chromium (Electron ≈ 150 MB+ per app; Tauri binaries are ~5–15 MB). Rust backend gives direct, low-level access to clipboard, tray and global-shortcut APIs. Ships signed installers for all three target OSes via `tauri-action`. |
| Electron | Reject | 5–10× larger memory/binary footprint; no advantage for a local-only app. |
| Native per-OS (Swift/WinUI/GTK) | Reject | Three UIs to build and maintain; contradicts the single-codebase goal. |
| **Rust core crate** (chosen, deviation) | Adopt | Clipboard logic, storage, search and privacy rules live in `crates/clipforge-core`, free of Tauri/OS APIs. They are unit-testable on any machine and cannot accidentally couple to a UI. `src-tauri` is a thin adapter. |
| **rusqlite + bundled SQLite** (chosen over SQLx) | Adopt | The workload is low-frequency writes and indexed reads; `rusqlite` is synchronous, fast and compiles SQLite from source (`bundled`), so no system SQLite variance. All statements are in one module, so swapping to SQLx later is contained. SQLx's async/compile-time-checked macros add build complexity without a measurable win here. |
| pnpm + Vite (chosen) | Adopt | Fast installs, strict dependency resolution, first-class Vite integration. |
| Tailwind CSS 4 | Adopt | Utility-first styling with no runtime; theming via CSS variables for light/dark. |
| Vitest + Playwright + `cargo test` | Adopt | Unit tests for TS helpers and Rust core; Playwright for the webview E2E flows (Phase 6). |

Documented deviations from the brief: the monorepo has a `crates/` workspace for
the platform-independent core, and the Rust crates use `rusqlite` rather than
SQLx. Both are deliberate and reversible.

## 2. Component view

```text
┌──────────────────────────── src/ (React + TS) ────────────────────────────┐
│  Sidebar · SearchBar · HistoryList · PreviewPanel · SettingsPage           │
│  src/lib/backend.ts  →  invoke("<command>")                                │
└───────────────────────────────────┬────────────────────────────────────────┘
                                    │ Tauri IPC (typed serde payloads)
┌───────────────────────────────────▼──────────── src-tauri (Rust) ─────────┐
│ commands.rs   thin: validate args, lock state, call core, map errors       │
│ monitor.rs    polling loop + dedupe suppression of our own writes          │
│ platform/     macOS NSPasteboard · Windows clipboard listener · X11/Wayland│
│ tray.rs       tray menu (Phase 4)                                          │
└───────────────────────────────────┬────────────────────────────────────────┘
                                    │
┌───────────────────────────────────▼──── crates/clipforge-core ────────────┐
│ CaptureService → CapturePolicy (exclusions, sensitive policy, size limits) │
│                → classify · preview · sensitive · hash                     │
│                → storage (SQLite: entries, blobs, FTS5, collections)       │
│ EntryQuery / Page (keyset pagination) · Settings (validated)               │
└────────────────────────────────────────────────────────────────────────────┘
```

Dependency rule: `clipforge-core` must never depend on `tauri` or an OS crate.
Platform code implements the `PlatformInfo` trait; everything else is portable.

## 3. Capture pipeline

1. The monitor thread reads the clipboard (`arboard`) and produces a
   `ClipboardPayload` plus the foreground `SourceApplication`.
2. `ClipboardMonitor::observe` applies change detection, pause semantics and
   self-write suppression *before* any work is done (see below).
3. `CapturePolicy::evaluate` runs **before any write**: empty payloads, excluded
   applications, disabled images, oversize text/images and (optionally)
   sensitive content are rejected.
4. Accepted payloads are hashed (`sha256` over kind + bytes), classified and
   previewed.
5. `Database::insert_or_promote` inserts, or promotes the existing live row with
   the same hash (re-copy moves it to the top instead of duplicating).
6. `trim_to_limit` enforces capacity; pinned and favorite entries never count
   against it and are never trimmed.

### Monitor thread model

There is exactly **one** thread that touches the OS clipboard (`src-tauri/src/monitor.rs`,
thread name `clipforge-clipboard`). This is a correctness requirement, not a
performance choice:

- `arboard` must create and use an X11 clipboard from a single thread;
- Windows serialises clipboard access per thread and warns about concurrent use;
- copy-back writes must be observed by the same actor that suppresses their echo.

Tauri commands never call the OS clipboard. `copy_entry` sends a `Write` command
to the monitor thread and waits (3 s timeout) for the result.

Change detection is polling-based on every platform. macOS has no pasteboard
change notification; Windows event-driven notification needs a message-only
window on the UI thread; X11 needs an `XFixes` listener. A single cheap poll
(one clipboard read per `poll_interval_ms`, default 500 ms, minimum 100 ms)
gives identical semantics everywhere and avoids three platform-specific
message loops. If idle CPU ever becomes measurable, Windows and X11 can move to
event notification without changing the core state machine.

### Change detection, duplicates and self-writes

`ClipboardMonitor` keeps the hash of the last observed payload:

| Situation | Behaviour |
| --- | --- |
| Same payload observed again on the next poll | `Unchanged`; no database write, `last_copied_at` is **not** bumped |
| Content seen before but not the last one | `Promoted`; the existing row moves to the top |
| Payload written by ClipForge (copy-back) | `SelfWrite`; recorded in a bounded suppression queue and never captured |
| Write fails after being registered | Suppression entry is cancelled, so the next genuine copy is captured |
| Monitoring paused | `Paused`; the hash is tracked but nothing is written |
| Resumed | The current clipboard is *primed* (recorded, not captured), so content copied while paused is not back-filled |
| Clipboard cleared | Observed state resets, so copying the previous content again is a new capture |

### Pause semantics

`monitoring_enabled` is persisted (so it survives a restart) and is the single
source of truth for pause. While paused the thread does not read the clipboard
at all, so a paused ClipForge costs nothing beyond a 250 ms wake-up to check for
commands.

### Reading priority

Files → image → HTML (+ plain-text alternative) → text. Copying files also
exposes their paths as text, and many applications put an image plus a filename
on the pasteboard, so text is only used when no richer representation exists.
Oversize payloads are rejected during the read (`ReadOutcome::TooLarge`) so they
are never encoded (images) or copied into the database just to be discarded.

## 4. Cross-platform clipboard challenges

Clipboard behaviour is the riskiest part of the product; it is isolated behind
platform modules so each OS can be correct independently.

### macOS
- `NSPasteboard.general` has no change notification. The reliable, documented
  approach is polling `changeCount`; polling every 400–800 ms costs well under
  1 % CPU and is what comparable apps do. No busy-wait loops.
- Reading a password manager's pasteboard requires no permission, but the App
  Sandbox blocks pasteboard access unless the app is entitled; ClipForge ships
  outside the sandbox (notarized, hardened runtime) and documents this.
- Accessibility permission is required only for *named* foreground application
  detection beyond the frontmost bundle id; capture degrades gracefully without
  it (`SourceApplication` stays empty).
- Universal binaries: build `aarch64-apple-darwin` and `x86_64-apple-darwin`
  and merge with `lipo`, or ship two DMGs. Signing + notarization are required
  for distribution outside Gatekeeper bypass.

### Windows
- `AddClipboardFormatListener` (or `WM_CLIPBOARDUPDATE`) gives event-driven
  change notification; no polling. Requires a message window on the UI thread.
- Elevated processes cannot be inspected from a non-elevated app (UIPI); source
  application attribution is best-effort. Duplicate suppression must therefore
  not depend on attribution.
- Windows 10/11 clipboard history (`Win+V`) coexists; ClipForge must not fight
  it. Large images are handled as `CF_DIBV5`/PNG and size-capped.

### Linux
- X11: the clipboard is owner-based; ClipForge subscribes to
  `XFixesSetSelectionOwnerNotify` (or a small `x11rb` listener). When the source
  application exits before the read completes, content is lost — read eagerly on
  notification.
- Wayland: **no protocol allows a background client to read the clipboard.**
  `wlr-data-control` (wlroots compositors: Sway, Hyprland) and GNOME's
  `RemoteDesktop` portal expose it, but coverage varies. ClipForge detects the
  session type and, where unavailable, runs in "paste-on-demand" mode: the UI
  reads the clipboard while focused. This limitation is shown in the UI rather
  than hidden.
- Tray: StatusNotifierItem/AppIndicator is not available on all desktops (e.g.
  plain GNOME without an extension). The app must remain usable via its window
  and global shortcut when the tray is missing.

## 5. Privacy and security design

- Local-only SQLite under the OS app-data directory; no network code exists in
  the shipping binary (`reqwest` is intentionally not a dependency).
- Clipboard content is never logged. Logs use entry ids, hashes and counts.
- Credential heuristics (`sensitive.rs`) flag private-key blocks, provider token
  formats, bearer headers and `password=…`-style assignments. Policy is
  configurable: `flag` (default, masked in UI) or `ignore` (never store).
- Excluded applications (bundle id / executable / WM_CLASS, `*` wildcards) are
  checked before any payload is written.
- Retention (`expires_at`) allows automatic expiry; `purge_expired` hard-deletes.
- Soft deletes keep history recoverable only until `purge_deleted` runs; the UI
  offers immediate purge for "secure delete" semantics.
- Database encryption is **not implemented in Phase 1**. The planned approach is
  SQLCipher via `rusqlite`'s `bundled-sqlcipher` feature with the key held in the
  OS keychain (macOS Keychain / Windows DPAPI / libsecret). This is an opt-in
  setting, documented as unavailable until implemented — not faked.

## 6. Performance plan

Targets: ≥50,000 entries, list query <50 ms, startup <1 s, idle CPU ≈0 %.

Techniques in place: indexes for every list/filter path, keyset pagination (no
`OFFSET` scans), FTS5 trigram index with LIKE fallback, images stored in a
separate table so list queries never read blobs, WAL journaling, and a single
writer connection behind a mutex.

Measurements are part of Phase 6: a seeded 50k-entry database exercises
list/search/insert timings in CI and the numbers are recorded in
`docs/performance.md`. No performance claim is made before that exists.

## 7. User interface

Layout: sidebar (views, category counts, collections) · search bar · history list ·
preview panel · settings dialog.

**Rendering rules**

- Entries are grouped by local day (Today / Yesterday / date). Grouping is a pure
  function (`src/lib/feed.ts`) so it is unit-tested rather than eyeballed.
- Previews never render sensitive content: the list and preview use
  `displayPreview`, and revealing requires an explicit per-entry click that resets
  when the selection changes.
- Infinite scroll uses `IntersectionObserver` with a 200 px root margin plus a
  visible "Load more" fallback, which also keeps the list usable in webviews
  without the observer.
- Paging is keyset-based, and every page response is tagged with a request token
  so a slow response for a previous view can never overwrite the current one.
- Written state is optimistic (pin/favorite toggle immediately) and reverted with
  an error toast if the backend rejects it.

**Keyboard model** (disabled while typing in an input)

| Key | Action |
| --- | --- |
| `⌘F` / `Ctrl+F`, `/` | Focus search |
| `↑` / `↓` | Move selection |
| `Enter`, double-click | Copy the entry back to the clipboard |
| `Delete` | Delete the selected entry |
| `P` / `F` | Pin / favourite |
| `Esc` | Close dialog, else clear search |

**States that must be visible, not silent**: backend unavailable (preview mode),
monitor stopped or erroring, monitoring paused, platform limitations, last item
skipped and why, invalid settings, failed mutations.

## 8. Operating-system integration

All of this lives in `src-tauri` and is additive: when a platform cannot provide a
feature, the window and the global shortcut remain usable and the limitation is
reported instead of hidden.

### Single owner for window visibility

`src-tauri/src/window.rs` is the only place that shows, hides or focuses the main
window. The tray, the global shortcut and the frontend all call it, so behaviour
cannot drift between entry points.

- **Global shortcut** toggles: hides when the window is visible and focused,
  otherwise reveals and focuses it. That makes one key both summon and dismiss.
- **Close button** hides the window when "keep running in the tray" is enabled
  (`WindowEvent::CloseRequested` + `api.prevent_close()`), otherwise the app exits.
- **Dock icon click** with no visible window reveals it (`RunEvent::Reopen`).
- **Autostart** launches with `--minimized`, because an app that starts with the
  session must not steal focus.

### Tray

`src-tauri/src/tray.rs` builds one tray icon with a menu: Open ClipForge, Pause /
Resume capture, Clear history…, Quit. The pause item's label is synchronised from
the persisted setting by `tray::sync`, which is called on startup, after a settings
save, after `set_monitoring`, and after a tray action — so the label is correct no
matter which surface changed the state.

The tray is additive, never required. On desktops without a tray (plain GNOME
without an extension) the window and shortcut remain the primary interface.

### Global shortcut

`src-tauri/src/shortcut.rs` registers the accelerator with
`tauri-plugin-global-shortcut`. Registration is best-effort by design:

1. The accelerator is validated by the **core** parser (`Settings::validate`), so
   the UI and the shell agree on what is valid.
2. The plugin has its own grammar; when it rejects an accelerator the core
   explanation is preferred, so the user sees one consistent message.
3. If the OS refuses the combination (already owned by another application), the
   settings are still saved and the failure is returned as a **warning** to the UI,
   which shows it in an error toast. A silently dead shortcut is worse than a loud
   one.

The accepted grammar is deliberately identical in three places (core validator,
plugin, TypeScript validator) and tested in each: modifiers `Ctrl`, `Shift`, `Alt`,
`Super` (+ aliases `Cmd`/`Command`/`Meta`/`Win`, and `CmdOrCtrl`), keys A–Z, 0–9,
punctuation, F1–F12 and named keys (`Space`, `Tab`, `Enter`, `Escape`, `Backspace`,
`Delete`, `Insert`, `Home`, `End`, `PageUp`, `PageDown`, arrows).

### Autostart

`src-tauri/src/autostart.rs` uses `tauri-plugin-autostart`: LaunchAgent on macOS, a
Run key on Windows, an XDG autostart entry on Linux. It reads the current OS state
first and only writes when it differs, so saving settings repeatedly does not churn
login items. Failures are warnings, not errors.

### Frontend

- `ShortcutRecorder` records a combination from real key presses (with Escape to
  cancel, and a clear message when only a bare key is pressed), formats it
  natively (`⌘⇧V` on macOS, `Ctrl+Shift+V` elsewhere) and validates it before it is
  sent to the backend.
- The settings dialog exposes the two previously stored-but-inert preferences
  ("keep running in the tray", "start at login") and shows backend warnings.

## 9. Testing strategy

| Layer | Tool | What |
| --- | --- | --- |
| Core unit | `cargo test -p clipforge-core` | classification, secret detection, previews, hashing, settings validation, exclusion matching, capture policy |
| Storage integration | `cargo test -p clipforge-core --test history` | migrations, dedupe/promotion, search (FTS + fallback), pagination, pin/favorite filters, retention purge, trimming, collections, blobs |
| Frontend unit | `vitest` | formatting, day grouping, pagination merge, selection movement, view→query mapping, settings validation, shortcut formatting/recording/validation |
| Component | `vitest` + jsdom + Testing Library | `EntryList` (day groups, masking, keyboard, pin/favorite, load-more), `SettingsDialog` (load, validate, save, exclusions), `Sidebar`, and an App-level integration test driving the real `backend.ts` against the mock backend |
| End-to-end | Playwright + `tauri-driver` | capture → search → copy back → pin (Phase 6) |
| Platform smoke | GitHub Actions matrix | build + tests on macOS, Windows, Ubuntu; Linux also under Xvfb |

## 10. Technical risks

| Risk | Impact | Mitigation |
| --- | --- | --- |
| Wayland blocks background clipboard reads | Feature unavailable on some Linux desktops | Detect session/portal capabilities; fall back to focused paste-on-demand; document per desktop |
| Global shortcut conflicts with OS/apps | Shortcut fails to register | Configurable shortcut; report registration failure in UI instead of failing silently |
| Tray unsupported (GNOME) | App hard to reach | Window + global shortcut remain primary; tray is additive |
| Sensitive-content heuristics miss secrets | Confidential data stored | Conservative detection, exclusions, pause switch, expiry, local-only storage, encryption roadmap |
| Frequent polling hurts battery | User-visible cost | Event-driven listeners where the OS allows (Windows/X11/macOS uses cheap `changeCount` polling); interval configurable, minimum 100 ms |
| Large images bloat the DB | Slow queries/disk use | Separate blob table, size cap, configurable `maxImageBytes`, manual purge |
| Webview differences across OSes | UI inconsistency | Test on all three in CI; avoid webview-specific APIs; Playwright E2E per platform |
| macOS notarization / Windows signing | Users cannot install | CI release workflow with signing secrets; clearly documented unsigned dev builds |

## 11. Roadmap

Phase 1 (this change) — foundation:
architecture + database + migrations + validated settings + capture policy +
storage/search + collections + core tests + frontend shell + CI skeleton.

Phase 2 — capture (**implemented, pending hardware verification**): `arboard`
readers/writers for text, HTML, images (PNG-encoded) and file lists; the
single-thread monitor with change detection, duplicate promotion, self-write
suppression, pause/resume priming and live settings reload; copy-back for all
four payload kinds; macOS source attribution via `NSWorkspace`; Windows
attribution via the foreground window's process image. Verified by unit and
integration tests and by type-checking the Windows FFI against the real Windows
bindings; the actual clipboard round-trip must still be run on each desktop (see
`docs/platform-matrix.md`).

Phase 3 — UI (**implemented**): day-grouped history list with infinite scroll,
debounced search, preview with masked sensitive content, pin/favorite/delete,
collections (create, delete, assign), full settings dialog with validation and
excluded-application management, light/dark/system theme, keyboard navigation,
toast feedback and honest error/empty/loading states. Verified by 59 frontend
tests including an App-level integration test against the mock backend, plus
manual verification in a browser.

Phase 4 — OS integration (**implemented**): system tray with open / pause-resume /
clear / quit, configurable global shortcut that toggles the window, start-at-login
(launching hidden with `--minimized`), close-to-tray behaviour, Dock-icon reopen on
macOS, and honest reporting when the OS refuses a shortcut or login item.

Phase 5 — privacy: excluded-app management UI, retention enforcement scheduler,
secure delete, optional SQLCipher encryption with keychain-stored keys.

Phase 6 — quality: Playwright E2E, 50k-entry performance suite, accessibility
pass, cross-platform bug fixing.

Phase 7 — release: installers (MSI/NSIS, AppImage/deb/rpm, DMG), signing,
documentation site, first tagged release.

Out of scope for 1.0 but enabled by the design: sync (entries already carry
stable content hashes), OCR, syntax highlighting, plugins, local API.
