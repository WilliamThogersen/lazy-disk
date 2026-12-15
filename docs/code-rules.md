# Code rules

Lazy Disk follows NASA/JPL's ["Power of 10"](https://spinroot.com/gerard/pdf/P10.pdf) rules, read for a single-binary
desktop app (GPUI) that scans file systems.

The rules are enforced by lints: `[lints]` in `Cargo.toml` and the thresholds in `clippy.toml`.
`cargo clippy --all-targets -- -D warnings` must pass, and `cargo fmt --check`. A lint is switched off at one place
only with `#[expect(lint, reason = "...")]`.

## No comments

No `//`, `/* */` or `///` in Rust. Names carry the what; the why lives in `CLAUDE.md` ("Why the code is the way it
is") and in these docs. Checked by `scripts/check-no-comments.sh`. `unsafe_code` is forbidden.

## Rules

| # | Rule | In Lazy Disk | Checked by |
|---|------|---------|------------|
| 1 | Simple control flow, no recursion | No recursion, direct or mutual: walk trees (the scan tree, the chart layout) with a list of what is left to visit. No `unwrap`, `expect`, `panic!`, `unreachable!`, `todo!` or indexing that can fail, outside tests | clippy lints; recursion by review |
| 2 | Every loop has a provable limit | `for` over a finite collection or range, or a loop whose limit is in its condition. Loops that run as long as something else lives are listed below with their bound | `infinite_loop`; the list by review |
| 3 | No allocation after start-up | Does not fit a desktop app. Instead everything read from outside has a cap (below), and every wait has a bound | Review; tests for caps |
| 4 | Functions fit on a page | At most 60 lines per function, at most 7 arguments. Big render functions are split into smaller ones | `too_many_lines`, `too_many_arguments` |
| 5 | Check assumptions | Invariants the types cannot hold become an error the caller handles (`ensure!`, `bail!`, `ok_or_else`), never a crash | Review |
| 6 | Smallest scope | No global mutable state. A scan shares its state through one `Shared` value that lives for the scan | Review |
| 7 | Check inputs and return values | File names are kept as bytes and shown lossily; sizes come from stat as typed fields. A `Result` is dropped only with `let _ =`, and each kind of drop has its reason in `CLAUDE.md` | `unused_must_use`; review |
| 8 | Little preprocessor use | No `macro_rules!`; library macros (`derive`, `actions!`, `json!`) are fine | Review |
| 9 | Restricted pointer use | No `unsafe`. Platform calls go through safe crates (rustix, sysinfo, trash, objc2-app-kit) | `unsafe_code = "forbid"` |
| 10 | Zero warnings | `clippy::pedantic` plus the lints above, 0 warnings, `cargo fmt --check` | `scripts/check.sh` |

Release builds keep overflow checks on.

## Loops whose bound isn't in their condition (rule 2)

| Where | Bound |
|-------|-------|
| `scan::walk` worker loop | Ends when no folder is pending (every folder is queued once) or the scan is cancelled |
| `scan::walk::read` over a folder's entries | The entries of one folder |
| `chart::layout` open list | Each node is pushed at most once, and only down to `RINGS` levels |
| `Tree::lineage` | At most the number of nodes, and each step moves to a parent with a smaller id |
| `store::read_nodes` | The node count in the header; each record is read once |
| Breadth-first walks in `store` | Each node is queued once |
| Animation frames | A motion asks for frames until its duration (at most 820 ms) has passed; the scan spinner while its screen shows |
| `app` scan ticker | Ends on the first tick after the scan finishes, is cancelled or the window closes |

## Caps on outside input (rule 3)

| What | Cap |
|------|-----|
| Nodes in one scan | `u32::MAX`; a bigger scan stops with an error |
| Name of one entry | 65 535 bytes (APFS allows 255 characters); longer names are skipped |
| Scan threads | 64 |
| Scans kept in memory | the current one plus 3 |
| Saved scans read for the home screen | 50 files, header only; texts in a header at most 64 KB |
| Saved scan | at most the node count in its header (and `u32::MAX`); each name at most 4096 bytes; numbers at most 10 bytes |

