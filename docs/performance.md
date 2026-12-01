# Performance baseline

Measured, not assumed. Re-run any time:

```bash
cargo test -p clipforge-core --release --test performance -- --ignored --nocapture
```

## Environment

| | |
| --- | --- |
| Machine | Apple M4 Pro, 24 GB RAM |
| OS | macOS 27.2.1 (arm64) |
| Build | `--release` (LTO, `opt-level = "s"`) |
| Store | SQLite (bundled), in-memory database, WAL settings identical to production |

## Results — 50,000 text entries

| Operation | Time |
| --- | --- |
| Seed 50,000 entries (one transaction each) | 3.15 s |
| First page, `LIMIT 50` | 0.05 ms |
| Full-text search `quarterly` (trigram FTS) | 38.25 ms |
| 2-char search `qu` (LIKE fallback) | 0.08 ms |
| Category filter with no matches | 0.03 ms |
| Walk 500 pages × 50 rows (keyset pagination) | 156.75 ms (≈0.31 ms/page) |
| 100 inserts | 6.47 ms (≈65 µs each) |
| Trim 50,100 → 10,000 rows | 321.91 ms |
| Clear 10,000 rows (soft delete) | 11.69 ms |

## Interpretation

- **Listing and pagination are index-only and flat**: page 500 costs the same as
  page 1 because pagination is keyset-based, and the result is visible in the
  0.31 ms average per page.
- **Trigram FTS costs ~38 ms on a cold-ish first query** over 50k rows. That is
  within the 50 ms target for interactive search and is the worst case for the
  index (very common term, 50 results, ordered). Repeated queries in the same
  session benefit from the SQLite page cache.
- **Writes are cheap** (~65 µs) because of WAL + `synchronous = NORMAL`, which is
  the right trade-off for clipboard history (a crash is acceptable; corruption is
  not, and WAL still guarantees consistency).
- **Trimming is the most expensive operation** because it deletes ~40k rows and
  maintains the FTS triggers. It runs after a capture only when the capacity is
  exceeded, which is a steady-state single-row delete, not a 40k-row sweep.

## Not yet measured

These are known gaps, recorded so the numbers are not overclaimed:

- Process startup time and idle CPU (requires the desktop app; Phase 2–6).
- Image-heavy databases (blobs are stored out of band, so listing is unaffected,
  but write cost and disk usage scale with image size).
- Windows and Linux numbers; only macOS has been measured so far.
- On-disk (not in-memory) database timings. Expect modest page-cache differences
  on first access.
