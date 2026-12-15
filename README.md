<p align="center">
  <img src="docs/screenshots/icon.png" width="128" alt="Lazy Disk icon">
</p>

<h1 align="center">Lazy Disk</h1>

<p align="center">
  A fast, native disk space analyzer for macOS.<br>
  See what fills your disk as an interactive sunburst, then drag the junk into the bin.
</p>

<p align="center">
  <img src="docs/screenshots/explore.png" width="820" alt="Lazy Disk showing /System/Library as a sunburst">
</p>

## Install

```sh
brew tap WilliamThogersen/tap
brew trust WilliamThogersen/tap
brew install --cask lazy-disk
```

Recent Homebrew only loads casks from taps you trust, hence the middle line.

Apple silicon, macOS 13 or later. The app is signed ad hoc, not notarized; the cask removes the quarantine flag so
it opens. You can also download `LazyDisk-<version>-arm64.tar.gz` from
[Releases](https://github.com/WilliamThogersen/lazy-disk/releases) and drag the app to Applications.

## What it does

- **Scans fast.** A parallel scanner reads each folder once with `readdir` and `fstatat`, so no path is resolved
  per file. `~/Library` with 700 000 items takes 6 s, against 20 s for `du -sk`.
- **Remembers.** Every scan is saved in a compact cache. Opening it again takes a fraction of a second, and the home
  screen tells you how old it is. Scan again whenever you like.
- **Shows it as a sunburst.** Hover a slice to see what is inside, click to zoom in, click the center to go up. Zooms
  unfold smoothly, and a folder keeps its colour all the way down.
- **Lets you clean up by dragging.** Drag a row from the list or a slice from the chart onto the bin. When you are
  done, choose Move to Trash, or Delete Permanently to free the space at once.
- **Measures like Finder.** Sizes are allocated blocks, hard links count once, and a whole-disk scan stays on that
  disk. What it cannot read shows as hidden space.

<table>
  <tr>
    <td><img src="docs/screenshots/home.png" alt="Home screen with disks and saved scans"></td>
    <td><img src="docs/screenshots/scanning.png" alt="A scan in progress"></td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/zoom.png" alt="Zoomed into a folder"></td>
    <td><img src="docs/screenshots/cleanup.png" alt="Items collected in the bin"></td>
  </tr>
</table>

## Keyboard

| Keys | Action |
| --- | --- |
| cmd-o | Scan a folder |
| cmd-r | Scan the current result again |
| cmd-[ and cmd-] | Back and forward |
| escape, backspace or cmd-up | Up one folder |
| cmd-, | Settings: Full Disk Access and saved scans |

Right-click a slice to put it in the bin without dragging.

## Full Disk Access

macOS hides some folders (Mail, Safari, other apps' containers) from apps without Full Disk Access. Lazy Disk still
scans everything else and counts the rest as hidden space. To see it all, open Settings (cmd-,) and grant access.

## Command line

```sh
lazy-disk <folder>              # open the window and scan that folder
lazy-disk scan <path> [threads] # scan without a window and print a JSON report
```

The cask links `lazy-disk` into your path.

## Build from source

Needs Rust (the version is pinned in `rust-toolchain.toml`) and Xcode.

```sh
export DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer
export SDKROOT=$(xcrun --sdk macosx --show-sdk-path)
scripts/check.sh    # fmt, clippy, tests and the repo's own checks
scripts/bundle.sh   # builds target/release/Lazy Disk.app
open "target/release/Lazy Disk.app"
```

Built with [GPUI](https://www.gpui.rs) through gpui-kit. The code follows a strict rule set, adapted from NASA/JPL's
"Power of 10": no `unsafe`, no recursion, no panics outside tests, short functions. See
[docs/code-rules.md](docs/code-rules.md), and [CLAUDE.md](CLAUDE.md) for why the code is the way it is.

## License

[MIT](LICENSE)
