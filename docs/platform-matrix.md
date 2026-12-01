# Platform support matrix

What has actually been verified, and how. This file exists so that no claim in
`README.md` or `docs/architecture.md` outruns the evidence.

Legend: ✅ verified · 🟡 compiled and unit-tested, not exercised on real hardware
· ⛔ not implemented · 🚫 blocked by the platform

| Capability | macOS | Windows | Linux X11 | Linux Wayland |
| --- | --- | --- | --- | --- |
| Read text / HTML / image / file list | 🟡 | 🟡 | 🟡 | 🟡 (needs `wlr-data-control`) |
| Write back to clipboard | 🟡 | 🟡 | 🟡 | 🟡 (needs `wlr-data-control`) |
| Change detection | 🟡 polling | 🟡 polling | 🟡 polling | 🟡 polling |
| Source application | ✅ compiled and queried locally | 🟡 | ⛔ | 🚫 |
| Per-application exclusions | 🟡 logic tested | 🟡 | ⛔ ineffective | ⛔ ineffective |
| Sensitive-content detection | ✅ | ✅ | ✅ | ✅ |
| History limit, retention, pause | ✅ | ✅ | ✅ | ✅ |
| Global shortcut registration | ✅ registered on the OS | 🟡 | 🟡 | 🟡 |
| System tray | 🟡 created without error | 🟡 | 🟡 (needs StatusNotifier/AppIndicator) | 🟡 (same) |
| Start at login | 🟡 LaunchAgent | 🟡 Run key | 🟡 XDG autostart | 🟡 XDG autostart |
| Close to tray / hide window | ✅ logic tested, launched with `--minimized` | 🟡 | 🟡 | 🟡 |

## Evidence

| Item | Evidence |
| --- | --- |
| Core monitor state machine | 11 unit tests in `crates/clipforge-core/src/monitor.rs` (change detection, duplicates, self-write suppression, pause/resume priming, exclusions, settings reload, size limits) |
| Capture policy + classification + secret detection | 41 unit tests in `clipforge-core` |
| Storage, search, retention, collections | 11 integration tests in `crates/clipforge-core/tests/history.rs` |
| IPC JSON contract | 5 tests in `crates/clipforge-core/tests/ipc_contract.rs` + `monitor::tests::status_keys_match_the_typescript_type` |
| Collections filter + sidebar statistics | 2 tests in `crates/clipforge-core/tests/history.rs` |
| UI logic (grouping, paging merge, selection, view queries, settings validation) | 42 Vitest unit tests |
| UI components and end-to-end UI flow | 17 jsdom/Testing Library tests, including an App test that drives the real `backend.ts` wrapper against the mock backend |
| Infinite scroll | Manually verified in a browser: 50 → 100 rows on scroll |
| Shortcut grammar agrees across core, plugin and UI | 6 Rust tests + 1 cross-check test + 11 TypeScript tests |
| Shortcut recorder component | 4 jsdom tests (record, cancel, bare-key message, aria state) |
| Settings warnings surface OS failures | Dialog test asserting `onSaved(settings, warnings)` |
| Global shortcut registers with the real OS | Verified: launching the binary logged `global shortcut registered shortcut=CmdOrCtrl+Shift+V` on macOS |
| Tray creation does not crash | Verified: app launched with the tray built, no panics in the log |
| Autostart helpers | Unit-level only; the plugin writes OS state that the sandbox may block, so it is reported as a warning rather than verified |
| Copy-back payload reconstruction (text/HTML/image/files) | 5 tests in `src-tauri/src/commands.rs` |
| PNG encode/decode used by the image path | 3 tests in `src-tauri/src/platform/mod.rs` |
| On-disk persistence and WAL | 2 tests in `src-tauri/tests/persistence.rs` |
| Desktop app starts and migrates a real database | Verified manually: binary launched, `clipforge.sqlite3` created with schema v1 |
| Windows FFI (`GetForegroundWindow` → exe name) | `cargo check --target x86_64-pc-windows-msvc` passes against the real Windows SDK bindings |
| **Real clipboard read/write** | ⛔ **not yet executed** — the development sandbox has no pasteboard access. Run the manual tests below. |

## Manual verification (required before claiming clipboard support)

On each platform, with a logged-in desktop session:

```bash
cargo test -p clipforge --test clipboard -- --ignored --nocapture --test-threads=1
```

That runs three checks that overwrite the clipboard:

1. `text_round_trips_through_the_real_clipboard`
2. `image_round_trips_through_the_real_clipboard`
3. `reports_what_the_clipboard_contains_right_now` (prints capabilities, source
   application and the detected payload without asserting)

Then run the app itself (`pnpm tauri dev`) and confirm:

**OS integration (Phase 4)**

- the tray icon appears and its menu opens the window;
- Pause/Resume in the tray updates both the menu label and the in-app banner;
- the global shortcut (`CmdOrCtrl+Shift+V` by default) hides and reveals the window;
- changing the shortcut in settings takes effect without restarting, and picking an
  already-taken combination shows a warning toast;
- closing the window keeps the app in the tray when "keep running in the tray" is
  enabled, and quits otherwise;
- toggling "start at login" produces a login item (verify in System Settings /
  Task Manager / `~/.config/autostart`) and the launched app starts hidden.

**Clipboard (Phase 2–3)**

- copying text appears in the list within one poll interval;
- copying the same text twice does not duplicate the entry;
- copying an image stores a PNG preview entry;
- copying a file from Finder/Explorer/Nautilus stores a file entry;
- clicking **Copy** on an entry does **not** create a new entry (self-write
  suppression) and promotes the existing one;
- **Pause capture** stops new entries from appearing.

Record results here when they are run.

## Known platform limitations

### All platforms
- **Pasteboard opt-out markers are not honoured yet.** macOS password managers
  write `org.nspasteboard.ConcealedType`/`TransientType`, and KDE sets
  `x-kde-passwordManagerHint`, to tell clipboard managers to ignore an item.
  Phase 2 does not read those markers, so the supported mitigations are
  per-application exclusions (macOS, Windows), the sensitive-content heuristic,
  and pause. Implementing marker support is part of Phase 5.

### macOS
- `NSPasteboard` has no change notification; detection polls `changeCount`-like
  state via `arboard` at `poll_interval_ms` (default 500 ms, minimum 100 ms).
- The App Sandbox blocks pasteboard access. Distributed builds are not sandboxed;
  signing and notarization are required for Gatekeeper.
- Universal builds need both `aarch64-apple-darwin` and `x86_64-apple-darwin`.

### Windows
- Source attribution cannot identify elevated processes (UIPI). Entries get an
  empty source application instead; capture still works.
- Polling is used because event-driven notification needs a message-only window
  on the UI thread, while all clipboard access is serialised on the monitor
  thread. Revisit if idle CPU ever becomes measurable.

### Linux
- **Source attribution is not implemented.** It needs X11
  (`_NET_ACTIVE_WINDOW` + `WM_CLASS`) and has no Wayland equivalent. Rather than
  ship an unverified FFI path, ClipForge reports `source_attribution: false` and
  the UI explains that per-application exclusions do not apply. All other privacy
  controls work.
- Wayland: background reads require a compositor implementing
  `wlr-data-control` (Sway, Hyprland, …). GNOME and KDE restrict it by design.
  `arboard` tries Wayland first and silently falls back to X11, so ClipForge
  cannot tell from the session alone whether background capture will work: it
  attempts the read and surfaces any failure in the monitor banner instead of
  claiming success.
- X11 clipboard content is lost if the source application exits before the read;
  polling reads eagerly to minimise the window.
