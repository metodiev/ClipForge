# Security policy

ClipForge stores everything you copy, so its threat model is taken seriously.

## Reporting a vulnerability

Please **do not** open a public issue for security problems. Report privately via
GitHub Security Advisories ("Report a vulnerability" on the repository) or email
the maintainer listed in `Cargo.toml`. Include reproduction steps and affected
platforms. You can expect an acknowledgement within 72 hours.

## Security properties of the current build (Phase 1)

- Clipboard data is stored in a local SQLite database under the OS app-data
  directory. Nothing is transmitted: the shipping binary has no HTTP client.
- Clipboard content, secrets and payloads are never written to logs.
- Credential-shaped payloads (private-key blocks, provider tokens, bearer
  headers, `password=…` assignments) are flagged so the UI can mask them, and can
  be configured to be dropped entirely.
- Entries from excluded applications are rejected before any write.
- Retention and hard-delete operations are available; deletes are soft until
  purged.

## Known limitations (do not assume otherwise)

- **Pasteboard opt-out markers are not honoured yet.** Password managers tell
  clipboard managers not to record an item by writing `org.nspasteboard.ConcealedType`
  (macOS) or excluding formats such as `x-kde-passwordManagerHint` (Linux).
  ClipForge does not inspect those markers in Phase 2, so configure the password
  manager as an excluded application (bundle id / executable) until this lands in
  Phase 5. This is tracked in `docs/platform-matrix.md`.
- **Encryption at rest is not implemented yet.** The database is unencrypted;
  SQLCipher integration is planned for Phase 5. Anyone with filesystem access to
  your user account can read it.
- Secret detection is heuristic. It reduces accidental capture of credentials; it
  is not a guarantee and must not be treated as a security boundary.
- On Wayland, background clipboard access may be impossible; the app documents
  the fallback instead of bypassing compositor security.
- Soft-deleted rows can remain on disk until purged; SQLite does not guarantee
  physical erasure on flash storage.
- Dev builds are unsigned. Distributed builds will be signed/notarized in
  Phase 7.

## Supported versions

Until 1.0, only the latest `main` is supported with security fixes.
