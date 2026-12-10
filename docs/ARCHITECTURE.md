# BootCrate architecture

BootCrate is a native Rust desktop application (`eframe` / `egui`) that stores a
portable description of a machine in a profile, then replays that description on
the same machine or on a fresh one. There is no WebView, no embedded browser and
no JavaScript at runtime.

## Source tree

```text
BootCrate/
├─ Cargo.toml
├─ src/
│  ├─ main.rs              native window, PNG icon, eframe bootstrap
│  ├─ app.rs               application state, background jobs, event pump
│  ├─ model.rs             on-disk contract: profiles, actions, manifest
│  ├─ store.rs             per-profile JSON + settings.toml persistence
│  ├─ core/
│  │  ├─ mod.rs
│  │  ├─ archive.rs        .bcrate export / inspect / extraction
│  │  ├─ actions.rs        executor for all ten action kinds
│  │  ├─ crypto.rs         container header + chunked ChaCha20-Poly1305
│  │  ├─ download.rs       reqwest streaming downloads, bounded concurrency
│  │  ├─ events.rs         Bus: logs, progress, action and job events
│  │  ├─ exec.rs           CommandSpec, live stdout/stderr, UAC / pkexec / sudo
│  │  ├─ scan.rs           machine inspection → checklist → profile actions
│  │  └─ util.rs           paths, hashes, which, safe_join, file manager
│  ├─ platforms/
│  │  ├─ mod.rs            platform dispatch
│  │  ├─ linux.rs          wallpaper, GTK theme, .desktop entries
│  │  ├─ windows.rs        wallpaper, theme, elevation helpers
│  │  └─ fallback.rs       no-op implementations for other targets
│  ├─ github/mod.rs        GitHub Contents API (GET/PUT, base64)
│  ├─ github/release.rs    latest release asset resolution
│  └─ ui/
│     ├─ mod.rs            window layout, header, tab bar, live logs
│     ├─ onboarding.rs     first-run tutorial and first profile creation
│     ├─ theme.rs          dark theme palette and widget styles
│     ├─ widgets.rs        cards, badges, reusable editors
│     ├─ editor.rs         profile and action editor
│     ├─ scan.rs           "Scanner ce PC" checklist window
│     ├─ export.rs         online / offline export controls
│     ├─ install.rs        archive loading and action execution
│     └─ github.rs         GitHub connection and sync controls
├─ assets/                 application icon (PNG / ICO)
├─ docs/                   this document and a manifest example
├─ packaging/
│  ├─ linux/               .deb + AppImage packaging
│  └─ windows/             portable folder + MSI packaging
├─ scripts/                icon generation
├─ run.sh / run.bat        launch without a manual build step
├─ clean.sh                reset profiles/settings/cache (optional --build)
└─ compil.sh / compil.bat  produce distributable artifacts
```

## Threading model

The UI runs on the main thread. Every long operation (export, download,
inspection, installation, GitHub transfer) runs in a `std::thread` and reports
through a cloneable `Bus` backed by `std::sync::mpsc`. The UI drains the channel
once per frame (`App::poll_events`) and requests a repaint every 100 ms while a
job is running. Only one global job can run at a time; this keeps logs, progress
and destructive actions deterministic.

```text
UI thread ──start_job()──▶ std::thread ──Bus──▶ mpsc channel ──▶ UI thread
```

`BusEvent` carries log lines, progress updates, per-action state changes,
inspection results, export results, pulled profiles and scan reports. The
`TempDir` produced by inspection is moved through `BusEvent::Inspected` and kept
in `InstallUi`, so bundled files stay readable for the whole session.

## Profile model

A `Profile` is a JSON document containing metadata and an ordered `Vec<Action>`.
A fresh store has no profile at all; `src/ui/onboarding.rs` creates the first one
through `App::create_profile`, which saves it immediately. Ten action kinds are
supported:

| `kind`       | Platform | Behaviour |
|--------------|----------|-----------|
| `winget`     | Windows  | `winget install --id … -e` |
| `apt`        | Linux    | `apt-get update` then `apt-get install -y` |
| `npm`        | both     | `npm install [-g]` (via `cmd /C` on Windows) |
| `script`     | both     | inline body or file, bash/sh/zsh/PowerShell/Batch/Python |
| `installer`  | both     | `.exe`, `.msi`, `.deb`, `.rpm` with silent arguments |
| `appimage`   | Linux    | copy, `chmod +x`, optional `.desktop` entry |
| `file_copy`  | both     | dotfiles and configuration files |
| `wallpaper`  | both     | image, solid colour or gradient via desktop-specific APIs |
| `theme`      | both     | GTK theme, icon theme, cursor, dark mode |
| `command`    | both     | arbitrary program with arguments and cwd |

Every action flattens `ActionOptions` (`enabled`, `elevated`, `note`) into its
JSON object. `elevated` triggers UAC on Windows (`Start-Process -Verb RunAs`) and
`pkexec` (falling back to `sudo`) on Linux.

Action sources use a tagged `ArtifactSource`:

```json
{"type": "url", "url": "https://example.com/tool.deb"}
{"type": "local", "path": "~/Downloads/tool.deb"}
{"type": "github", "repo": "owner/repo", "asset": "tool-*.deb"}
{"type": "bundled", "path": "packages/tool.deb"}
{"type": "none"}
```

A `github` source targets the latest release of a repository. `repo` accepts
`owner/repo` or any GitHub URL; `asset` is optional (empty = automatic choice).
The resolver (`github/release.rs`) filters assets by the action format
(`.exe`/`.msi`/`.deb`/`.rpm`/`.AppImage`), prefers the host architecture and
downloads `browser_download_url`. An explicit asset name, substring or glob
overrides the automatic selection.

An action targeting the other operating system is reported as `skipped`, never
as a hard failure, so a mixed profile remains usable on both platforms.

A `wallpaper` action has a `mode` field (`image`, `solid` or `gradient`, default
`image` for older manifests). `image` uses the regular `ArtifactSource` above.
`solid` reads `color`; `gradient` reads `gradient_start`, `gradient_end` and
`gradient_angle`. Both colour modes render a local 1920 × 1080 PNG at install
time, so they need no bundled asset and work in offline archives.

## Machine scan (`Scanner ce PC`)

`core/scan.rs` inspects the machine and returns a `ScanReport` that the UI can
render as a checklist. It never mutates the profile. Detection is best-effort
per source, so a missing tool only removes that source from the report:

| Category | Sources |
|----------|---------|
| software | `apt-mark showmanual` + `dpkg-query` versions, `winget export`, `npm ls -g`, `cargo install --list`, `pip list --user`, `flatpak list`, `snap list`, AppImages and Linux installers (`.deb`/`.rpm`); on Windows, `.exe`/`.msi` |
| wallpapers | current GNOME / KDE / XFCE background, wallpaper folders, root of `Images`/`Pictures` |
| theme | `gsettings` GTK/icon/cursor/colour-scheme, or KDE `kreadconfig` |
| config | curated dotfiles (shell, git, editors, terminals, Waybar, i3/sway/Hyprland); no SSH keys or secrets |

`App::start_scan` runs the scan on a job thread and sends
`BusEvent::Scanned { report }`. The result opens `ui/scan.rs`, which keeps the
per-item checkboxes, section tabs, filter and rescan button. Applying the
selection calls `core::scan::build_actions`, which groups `apt` and `npm` into a
single action, emits one `winget` action per package, uses `Command` actions for
`cargo install` and `pip install --user` (so the original manager is replayed),
generates install scripts for Flatpak and Snap, and creates
`appimage`/`installer`/`wallpaper`/`file_copy`/`theme` actions. Existing
packages, script bodies, local paths and themes are deduplicated, and local
sources stay `local`, so the offline exporter copies them into `packages/` or
`assets/` as usual.

`reconcile_origins` resolves the binaries exposed by npm/cargo/pip packages,
checks `which` and asks `dpkg -S` which apt package owns the resolved path. When
a selected apt package is only an older copy of a tool managed by
npm/cargo/pip, it is deselected and the reason is added to `ScanReport::notes`.

Base snaps (`core*`, `*-core2x`, `wine-platform-*`, GNOME/KDE/Mesa runtimes) and
obvious base system packages are deselected by default to keep the checklist
focused on user applications.

## Archive format (`.bcrate`)

```text
┌──────────────────────────────┐
│ 64-byte container header     │  magic "BCRATE01", version, flags, KDF params
├──────────────────────────────┤
│ zstd(tar(                    │
│   manifest.json              │  first entry, JSON, schema 1
│   assets/…                   │  wallpapers, dotfiles
│   packages/…                 │  installers, AppImages, scripts
│ ))                           │
└──────────────────────────────┘
```

* Compression: `zstd` level 1–19 (default 10).
* Streaming progress: a counting writer exposes the real compressed size while
  a progress reader reports bytes read per file (throttled to ~120 ms). The UI
  displays the percentage, `lu / total`, compressed size and current file.
* Encryption (optional): the zstd stream is split into 1 MiB plaintext chunks.
  Each chunk is sealed with `ChaCha20-Poly1305`, a per-chunk nonce derived from a
  random base nonce and the chunk counter, and the fixed AAD `BootCrate/v1`.
* Key derivation: `Argon2id`, 64 MiB memory, 3 iterations, 1 lane, 16-byte salt.
* The header stores the salt, base nonce, chunk size and the Argon2 parameters.
* A wrong password or a corrupted tag fails the first chunk immediately; the
  partial output is `.partial` and is renamed only after a successful finish.
* The reader also accepts plain `.tar.zst` (zstd magic `28 B5 2F FD`) for
  interoperability with archives produced by older builds.

Extraction rejects absolute paths, `..` components, symlinks and hard links, and
uses `unpack_in` as a second containment check. The manifest is parsed after
extraction and every bundled path is verified to exist.

## Offline export

1. Clone the profile and mark it as updated.
2. For every enabled action that carries an `ArtifactSource`:
   * URL → streamed download into `packages/` (or `assets/` for dotfiles and
     wallpapers) with SHA-256 computation and live progress;
   * GitHub release → `/releases/latest` is queried first, the matching asset is
     selected and then downloaded like a URL;
   * local file → copied into the same layout;
   * already bundled → left untouched.
3. Rewrite every successfully bundled action source to
   `{"type": "bundled", "path": "…"}`.
4. Build `manifest.json` with `mode = "offline"`, the current machine info and
   the `packages` / `assets` inventories (size, SHA-256, original URL/name).
5. Write the archive atomically and emit the final path and size.

Online export skips steps 2–3: URLs and local paths are preserved and the archive
only contains the manifest.

## Persistence

| File | Location | Contents |
|------|----------|----------|
| `profiles.json` | `dirs::config_dir()/BootCrate` | profiles, IDs, timestamps |
| `settings.toml` | same directory | last export dir, last archive, GitHub owner/repo/branch/path, compression level |

Writes are atomic (`*.tmp` then rename). The GitHub token is **never** written to
disk; it lives only in `GithubUi::token` for the current session.

## GitHub sync

`github/mod.rs` uses the Contents API with a bearer token:

* `GET /repos/{owner}/{repo}/contents/{path}` with `Accept: application/vnd.github.raw+json`
  (works up to GitHub's 100 MB response limit).
* `PUT` with the base64 payload and the existing blob SHA when updating.
* Files above ~95 MB are rejected with an explicit message; release assets are
  the intended path for larger archives (tracked as future work).

The UI can push/pull the current profile as JSON and push a `.bcrate` archive.

## Security notes

* Archive extraction never trusts paths from the archive.
* No shell interpolation: commands are executed with an explicit argv vector.
* Scripts written to temporary files are removed after execution.
* The application never elevates itself globally; elevation is per command.
* Config and archive writes are atomic to avoid truncated files on crash.
* Encryption is opt-in. Losing the password means losing the archive.

## Build & packaging

```bash
./run.sh          # build (incrementally) and launch
./compil.sh       # release binary + AppImage + .deb in dist/
```

```bat
run.bat           :: build and launch
compil.bat        :: portable folder (exe + VC runtime DLLs) + MSI + zip
```

Linux packaging requires `dpkg-deb`; the AppImage step downloads
`appimagetool` on first use. Windows MSI packaging requires WiX Toolset v3
(`candle.exe`, `light.exe`) and uses `heat.exe` to harvest the portable folder.

The GitHub Actions workflow (`.github/workflows/release.yml`) builds both
platforms when any commit message in a push contains the word `upgrade`, then
publishes a single release with the AppImage, the `.deb`, the portable Windows
zip and the MSI.
