```text
┌─┬─────────────────────────────────────────────────────────────────────────────────┬─┐
├─┼─────────────────────────────────────────────────────────────────────────────────┼─┤
│ │                                                                                 │ │
│ │         █████ █  █ ███ ████   ███ ████    ██  ███   ████ █    ████ ████         │ │
│ │           █   █  █  █  █       █  █      █  █  █    █    █    █  █ █  █         │ │
│ │           █   ████  █  ████    █  ████   ████  █    ████ █    █  █ ████         │ │
│ │           █   █  █  █     █    █     █   █  █  █       █ █    █  █ █            │ │
│ │           █   █  █ ███ ████   ███ ████   █  █ ███   ████ ████ ████ █            │ │
│ │                                                                                 │ │
├─┼─────────────────────────────────────────────────────────────────────────────────┼─┤
└─┴─────────────────────────────────────────────────────────────────────────────────┴─┘
```

---

<p align="center"><img src="assets/genome.svg" width="72" alt="GENOME"></p>
<h1 align="center">GENOME</h1>
<p align="center">A small offline studio for image DNA, editable patterns and looping materials.</p>
<p align="center">
<a href="https://github.com/cabal312512/GENOME/releases/latest"><img alt="Release" src="https://img.shields.io/github/v/release/cabal312512/GENOME?color=187665"></a>
<a href="https://github.com/cabal312512/GENOME/actions/workflows/windows.yml"><img alt="Windows build" src="https://github.com/cabal312512/GENOME/actions/workflows/windows.yml/badge.svg"></a>
<a href="LICENSE"><img alt="MIT" src="https://img.shields.io/badge/license-MIT-187665"></a>
<img alt="Windows x64" src="https://img.shields.io/badge/platform-Windows%20x64-263339">
</p>
<p align="center"><a href="docs/README.zh-CN.md">简体中文</a> · <a href="https://github.com/cabal312512/GENOME/releases/latest">Download</a> · <a href="docs/USAGE.md">Guide</a> · <a href="BENCHMARKS.md">Research</a></p>

![GENOME in light mode](docs/media/create-light.png)

Turn an image into a compact representation you can inspect and edit. Fit a
pattern, change its color and structure, preview its repetition, and export a
tile or an independent looping player. Everything runs locally.

## Download

Choose an asset from the [latest release](https://github.com/cabal312512/GENOME/releases/latest).

| Download | Use |
|---|---|
| `GENOME-…-windows-x64.zip` | Recommended. Portable app, guide and licenses. |
| `GENOME-…-windows-x64.exe` | The same application as a single executable. |
| `GENOME-…-windows-x64-compact.zip` | Smaller build, same features; fitting may be slower. |
| `GENOME-…-examples.zip` | Recipes, PNG tiles, atlases, SVGs and offline HTML players. |
| `SHA256SUMS.txt` | SHA-256 hashes of the downloadable assets. |
| Source code (ZIP / TAR.GZ) | For building and modifying the application. |

Windows 10/11 **x64**, an OpenGL 2.1+ graphics driver, and a writable folder.
Unzip and run `genome.exe`. No installer, administrator privileges, Rust, Python,
model download or background service is required. Binaries are currently unsigned.
Preferences stay beside the EXE. First launch is **English / Light**; settings
offer English, 简体中文, 日本語 and 한국어, with a teal light/dark theme.

```powershell
Get-FileHash .\GENOME-0.2.0-windows-x64.zip -Algorithm SHA256
```

## Three workspaces

- **Rebuild** — explore 32 B–16 KiB image budgets, protect regions, inspect actual
  encoded instruction contributions, and save standalone DNA.
- **Create** — fit editable periodic rules or palette pixel art. Adjust color,
  density, shear, bend and variation; paint or protect cells; preview tiles and
  designed loops. Reopen recipes without their original images.
- **Explore** — search for the smallest found file satisfying global, region and
  edge error limits. Reallocate a fixed byte budget and preview real tradeoffs.

PNG, JPEG, WebP, BMP and GIF input; DNA and GRECIPE reopening. PNG tiles,
16-frame atlases and independent HTML export. Plain pixel geometry also exports
actual SVG paths and palette text.

![Examples from editable recipes](docs/media/examples.png)

`Ctrl+O` open · `Ctrl+S` save · `Space` pause/play · `Ctrl+Z` undo · `Esc` dismiss preview.
See the [guide](docs/USAGE.md) for masks, constraints and byte accounting.

## Honest limits

Periodic fitting is useful for repeated color patterns; it can blur hard edges
and fail on photographs or noise. Animation is designed motion, not recovered
physical motion. Pixel protection is user-guided, not semantic understanding.
The search is finite: “smallest found” is not a theoretical-minimum proof.

PNG/WebP generally preserve ordinary pictures better at moderate and larger
budgets. GENOME is for compact, editable creative representations. Research
includes losses, three seeds and a held-out set; see [measurements](BENCHMARKS.md).
Fresh-machine and human blind-quality testing are not claimed.

## Build

Source, assets, tests and the lockfile are included. Toolchains, caches, personal
settings and experiment intermediates are excluded.

```powershell
# Project-local GNU toolchain; no global PATH changes.
.\scripts\bootstrap.ps1
.\scripts\build.ps1 -Test
```

With an existing Rust/MSVC environment:

```powershell
.\scripts\build.ps1 -UseSystemToolchain -Test
```

Output: `dist/genome.exe`. Compiler: `rust-toolchain.toml`. Python 3 is optional
for example packaging; the normal build and app do not require it. See
[CONTRIBUTING](CONTRIBUTING.md) and [release maintenance](docs/RELEASING.md).

## License

[MIT](LICENSE) · Copyright © 2026 Cabal. Dependencies, CJK fonts and compiler
runtime retain their own [notices](THIRD-PARTY-NOTICES.txt).
No telemetry, account, update check or runtime network access.
