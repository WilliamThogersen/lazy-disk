# Lazy Disk

Native macOS disk space analyzer in Rust with GPUI (gpui-kit 0.12). See
`README.md` for what it does and `docs/code-rules.md` for the code rules (NASA/JPL "Power of 10", read for this app).
Follow those rules.

## Build and check

```sh
scripts/check.sh               # cargo fmt --check, clippy -D warnings, cargo test, no-comments check, icons
scripts/bundle.sh              # release build wrapped in target/release/Lazy Disk.app (ad-hoc signed) and a tarball
scripts/release.sh             # GitHub release of the version in Cargo.toml and the cask in WilliamThogersen/homebrew-tap
lazy-disk scan <path> [threads] # scan without the window, prints a JSON report (benchmarks)
lazy-disk <folder>              # open the window and scan that folder at once
```

Build with Xcode's SDK: `DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer`, then
`SDKROOT=$(xcrun --sdk macosx --show-sdk-path)` in a separate statement. With the Command Line Tools SDK the linker
fails with `tapi error: unknown architecture` (`arm64e.x1`).

- The toolchain is pinned in `rust-toolchain.toml`. Lints live in `Cargo.toml` and `clippy.toml`; do not loosen them.
  A lint is switched off at one place only, with `#[expect(lint, reason = "...")]` on the smallest item.
- Icons: `IconName` comes from `gpui_kit::assets`. A new one needs `scripts/sync-icons.sh`, which copies the Lucide SVG
  into `assets/icons`; `scripts/check-icons.sh` fails otherwise.

- The app icon is drawn by `packaging/icon/make-icon.py` (`uv run --with pillow python3 packaging/icon/make-icon.py`),
  which writes `LazyDisk.icns`; `bundle.sh` copies it into the app. README screenshots live in `docs/screenshots` and
  are taken of a scan of `/System/Library` with an empty `HOME`, so no personal folder names show.
- A release needs `packaging/release-notes/<version>.md`. The cask template is `packaging/homebrew/lazy-disk.rb.in`.

## Layout

- `scan/`: `walk.rs` is the parallel scanner, `tree.rs` the arena that holds the result, `store.rs` the saved scans
  in `~/Library/Caches/app.lazydisk`.
- `chart/`: the sunburst as plain data (`layout.rs`: segments, angles, hues; `rings.rs`: radii and hit geometry),
  tested without GPUI. `motion.rs` places each segment during a zoom or reveal, also as plain data.
- `app/`: `mod.rs` holds the window, screens (Home, Scanning, Explore), actions and handlers; `explore.rs` the state
  of one scan result (navigation, hover, collector, removal).
- `ui/`: one file per part of the window: `home`, `scanning`, `topbar`, `chart` (paths, paint, hit test), `legend`,
  `collector` (the trash bin at the bottom), `drag` (what a dragged row or slice carries and its preview chip), `settings`
  (the cmd-, window). Colours live in `ui::Palette`.
- `platform/`: assets, Reveal in Finder and the Full Disk Access settings link. `volumes.rs` lists disks via sysinfo.

## Why the code is the way it is

- Performance first. The scanner runs `available_parallelism * 4 / 3` threads (4 to 64) over one MPMC queue of
  folders. Each folder is opened once and its entries are read with `readdir` (d_type) and `fstatat` relative to the
  folder's descriptor (rustix), so no full path is resolved per file. Folders found by d_type are not stat'ed at all:
  their device is checked with `fstat` when they are opened.
- `getattrlistbulk` would be faster still, but needs `unsafe` (`libc`), which the rules forbid. rustix gives the
  same syscalls safely.
- On the machine it was measured on, endpoint security software makes every file syscall expensive: scans are bound
  by kernel time, not ours.
  Measured: `~/Library` (700k items) 6 s vs 19.7 s for `du -sk`; the startup disk (8M items) about 50 s.
  Threads, measured on 12 cores: `~/Library` 4.4 s with 8, 5.5 s with 16, 7.5 s with 36; `~/Developer` (4.2M) 30 s
  with 8, 24 s with 16, 24 s with 36. Past ~16 the threads only wait on the same kernel locks (sys time 160 s to
  200 s). Our own code is about 3% of the CPU time: the rest is in the kernel.
- `getattrlistbulk` (attributes of ~800 entries per call) would cut the syscalls most. The `getattrlistbulk` crate
  was looked at and not used: it opens folders by full path following symlinks, and does not return the device or
  link count needed to stay on one disk and count hard links once.
- The tree is an arena: 32-byte `Node`s in one `Vec`, names in one byte pool, children of a folder contiguous (a
  folder's entries are added in one batch). Children are ordered by size through a separate `order` array, so a node's
  id never changes: removing items after Move to Trash re-sorts `order` and leaves every id (view root, history,
  collector) valid.
- Sizes are allocated blocks (`st_blocks * 512`), like the Finder and DaisyDisk. Hard links are counted once per
  (device, inode).
- Scanning `/` allows the root device and the Data volume (firmlinks such as `/Users` point there) and skips
  `/System/Volumes`, `/Volumes`, `/dev` and `/cores`, so the Data volume is not counted twice and other disks are not
  crossed. What is used but not scanned shows as "hidden space".
- The chart's paths are built once per layout and window size and kept in `Chart` (an `Rc` the canvas shares); a
  hover only repaints with other colours. Slices under 0.004 rad are folded into a grey "smaller objects" slice, so
  a frame never has more than a few thousand paths.
- Colours come from a slice's position on the full disk's circle, so a folder keeps its colour when zoomed into.

- Every scan is saved (in the background, from an `Arc<Tree>` the view shares) and opened again from the cache: the
  home screen says "scanned 2 h ago" and View opens it without scanning. Measured: 4.2M items save in 0.4 s and load
  in 0.2 s (43 MB), against 23 s to scan. The file is a small uncompressed header (read alone for the home screen)
  and an lz4 frame of records in breadth-first order (kind, size, child count, name), so first child and parent
  are rebuilt while reading and no ids are stored. Removed items are left out.
- The window has fixed sizes the user cannot change: compact (640 wide, as tall as its rows) on the home and scan
  screens, 1180 x 800 on a result. `fit_window` notices the change in `render`; `platform::native_window::transition`
  then animates the frame through objc2-app-kit's safe bindings (`setFrame:display:animate:`, content min and max
  size set to the new size), keeping the window's middle and pushing it back onto the screen. GPUI alone can only
  resize, which keeps a corner fixed and does not animate. The call runs in a task spawned from `render`, as in Loqui:
  inside the entity update GPUI cannot take the new size and the new area stays black. The content fades in, keyed by
  `changes`.
- Animations: a zoom in unfolds the clicked slice to the full circle while the rings slide inward; a zoom out does
  the reverse; a fresh result sweeps open ring by ring; hover colours ease over 150 ms. During a motion the paths are
  built each frame (`paint_moving`) and the canvas asks for the next frame; when it ends, the cached paths are used
  again. Motions use fractional ring positions (`Rings::edge`).

- Cleaning up is drag and drop: a legend row or a hovered chart slice can be dragged onto the bin, which collects it;
  Remove then asks once, with Move to Trash (the default, can be undone) or Delete Permanently (frees the space at
  once). Permanent deletion uses `remove_dir_all`, which does not follow symlinks; a test guards that. Right-click on a
  slice also collects.
- Full Disk Access and the saved scans live in Settings (cmd-, or the app menu), not in the result view. Whether
  access is granted is read by opening the TCC database, which only works with Full Disk Access.

### Dropped results (`let _ =`)

- `this.update(...)` in spawned GPUI tasks: an error means the window is gone; there is nothing left to update.
- `platform::reveal` and `platform::open_full_disk_access`: best-effort UI actions with nowhere to show an error.
- Removing the temp folder in tests, and a saved scan when its folder is forgotten (`store::forget`).
- Removing saved scans in `store::clear` and the Settings window handle's `activate_window`: a file or window that
  is already gone needs nothing more.
- `store::save` in the background: the cache is an optimisation; without it the next View scans again.
