# 📦 BootCrate

**BootCrate** is a lightweight, native desktop application written in **Rust**
that captures, exports, shares and replays a complete **Windows** or **Linux**
machine configuration — including a fully offline mode for air-gapped machines.

No Electron, no WebView, no JavaScript: a fast native interface powered by
`egui`/`eframe`, and compact `tar` + `zstd` archives.

<p align="center">
  <img src="assets/bootcrate-256.png" width="128" alt="BootCrate icon">
</p>

---

## ✨ Features

### Cross-platform provisioning

| Windows | Linux |
|---------|-------|
| `winget` packages | `apt` packages |
| `npm` global packages | `npm` global packages |
| PowerShell / Batch scripts | bash / sh / zsh / Python scripts |
| silent `.exe` installers | local or downloaded `.deb` / `.rpm` |
| `.msi` with `msiexec` | clean `.AppImage` install (`~/.local/bin`, `chmod +x`, `.desktop` entry) |

### Appearance & personalization

* Wallpapers: image (local file, URL or latest GitHub release), solid colour or
  two-colour gradient (GNOME, KDE, XFCE, Sway, `feh`, Windows `SystemParametersInfo`).
* GTK theme, icon theme, cursor and dark-mode preference.
* Dotfiles and configuration files copied to their destination.
* Arbitrary post-install commands, with optional elevation.

### Scan this PC

The editor header has a **Scanner ce PC** button. It inspects the running
machine in a background job and opens a checklist with four tabs:

* **Logiciels** — manual `apt` packages, `winget`, global `npm`, `cargo
  install --list`, user `pip`, Flatpak, Snap, AppImages and platform installers
  found in the usual download folders. When a tool is provided by several
  managers, the language manager (`npm`/`cargo`/`pip`) wins over an `apt`
  package that only ships an older copy: OpenCode installed with
  `npm install -g` is restored with `npm install -g`, never with `sudo apt`.
* **Fonds d'écran** — the current wallpaper plus images from wallpaper folders.
* **Thème** — GTK/icon/cursor themes and dark mode (GNOME) or the KDE colour
  scheme.
* **Config** — common dotfiles (shell, git, editors, terminal, window managers).

Select what to keep, then **Ajouter N élément(s)**. BootCrate converts the
selection into real profile actions, skips packages and files already present,
and reports how many items were skipped. Local files keep their `local` source,
so the next **offline export** copies wallpapers, AppImages, installers and
dotfiles into the `.bcrate` archive.

### True offline mode

Export the profile in **offline mode** and BootCrate downloads every installer,
script and asset, bundles them in `packages/` and `assets/`, rewrites the action
sources to `bundled`, and produces a single `.bcrate` archive that restores a
machine with no Internet connection.

### Flexible installer sources

Every installer (`.exe`, `.msi`, `.deb`, `.rpm`, `.AppImage` or another format)
can take its file from:

* a **local file** chosen with the native file picker;
* a **direct URL** downloaded at install time (or bundled offline);
* the **latest GitHub release** of a repository: paste the repository link
  (`https://github.com/owner/repo` or `owner/repo`) and BootCrate does the rest.

For GitHub sources, BootCrate resolves `/releases/latest` automatically and
picks the asset matching the selected format (for example the x64 `.deb` for a
Debian installer). An optional `asset` field in the manifest JSON (name,
substring or glob such as `*win64*.exe`) overrides the automatic choice. The
release is resolved at installation time in online mode, and at export time in
offline mode so the latest asset is embedded in the archive. Set `GITHUB_TOKEN`
(or `GH_TOKEN`) to avoid anonymous API rate limits or to read private
repositories.

### Native archive format

* `tar` + `zstd` compression (level 1–19).
* Real-time compression progress: files read, total and compressed bytes,
  current file and percentage are streamed to the UI while the archive is
  written.
* Optional password encryption: **ChaCha20-Poly1305** + **Argon2id**
  (64 MiB, 3 passes, per-chunk AEAD).
* Automatic download of remote resources with progress and SHA-256 inventory.
* Atomic writes: a failed export never leaves a truncated archive.
* Safe extraction: absolute paths, `..`, symlinks and hard links are rejected.

### Optional GitHub sync

Push/pull the current profile as JSON, or upload the whole `.bcrate` archive to
a private repository through the GitHub Contents API. The personal access token
is only kept in memory and is **never written to disk**.

---

## 🚀 Getting started

### Prerequisites

* [Rust & Cargo](https://rustup.rs/) (Rust 1.82+).
* **Linux build dependencies** (Debian/Ubuntu):

  ```bash
  sudo apt install -y build-essential pkg-config \
      libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev \
      libxkbcommon-dev libwayland-dev libssl-dev libgl1-mesa-dev
  ```

* **Windows**: Visual Studio Build Tools with the “Desktop development with
  C++” workload (MSVC toolchain).

### Launch without manual compilation

```bash
# Linux
./run.sh

# Windows
run.bat
```

Both scripts use the existing release binary when present, otherwise they build
it with Cargo first. `./run.sh --rebuild` forces a fresh release build.

### First launch

A fresh install starts with **zero profiles** and opens a short tutorial that
explains the workflow. The final step creates the first profile, which is saved
immediately. Existing profiles are never overwritten by the tutorial.

To return to a completely fresh state (profiles, settings, download cache and
generated wallpapers removed), close BootCrate and run:

```bash
./clean.sh          # asks for confirmation
./clean.sh --yes    # no prompt
./clean.sh --build  # also removes target/, dist/ and packaging output
```

The next launch shows the tutorial again with no profile selected.

### Build manually

```bash
cargo build --release
cargo run --release
```

---

## 📦 Packaging

### Linux — AppImage, `.deb`, portable tarball

```bash
./compil.sh
```

Artifacts are written to `dist/`:

* `bootcrate_<version>_<arch>.deb`
* `BootCrate-<version>-<arch>.AppImage`
* `BootCrate-<version>-linux-<arch>.tar.gz`

The AppImage step downloads `appimagetool` on first use; without network access
the `.deb` and tarball are still produced.

### Windows — portable folder, zip, MSI

```bat
compil.bat
```

Artifacts are written to `dist/`:

* `BootCrate-<version>-windows-x64/` — `bootcrate.exe` + VC++ runtime DLLs
* `BootCrate-<version>-windows-x64.zip`
* `BootCrate-<version>-x64.msi`

The MSI requires [WiX Toolset v3](https://github.com/wixtoolset/wix3/releases)
(`choco install wixtoolset -y`). Without it, the portable folder and zip are
still generated.

### Automated releases

`.github/workflows/release.yml` detects the word **`upgrade`** in any commit of
a push, builds Linux and Windows artifacts, and publishes a single GitHub
release tagged `v<version>-build.<run_number>`.

---

## 🧭 Usage

1. **Éditeur** — create a profile, choose the target OS and add actions.
   Each action has a source (local file, direct URL, latest GitHub release or
   bundled file), optional elevation and a free-form note. The **Scanner ce PC**
   button can also detect installed packages, wallpapers, theme and dotfiles.
2. **Export / Hors ligne** — pick an output directory, a file name, compression
   level and optional password. Enable *Hors ligne* to bundle every resource.
3. **Installation** — load a `.bcrate` archive (or drag and drop it on the
   window), enter the password if needed, review the execution plan and run
   everything or a single action. Logs stream live in the bottom panel.
4. **Sync GitHub** — configure owner/repo/branch/path and a PAT, then push or
   pull the current profile or upload the archive.

Profiles are stored in:

| Platform | Directory |
|----------|-----------|
| Linux | `~/.config/BootCrate/` |
| Windows | `%APPDATA%\BootCrate\` |

Each profile is stored as its own JSON file in the `profiles/` subdirectory;
`settings.toml` holds non-secret UI settings. Legacy `profiles.json` files are
migrated automatically on load.

---

## 🗂️ Archive layout

```text
manifest.json      metadata + profile + bundled file inventory
assets/…           wallpapers, dotfiles
packages/…         installers, AppImages, scripts
```

The container starts with a 64-byte `BCRATE01` header followed by a zstd stream
(optionally chunk-encrypted). Plain `.tar.zst` files are also accepted for
backward compatibility.

See [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) for the module tree, threading
model, encryption format and security notes, and
[`docs/manifest.example.json`](docs/manifest.example.json) for a complete manifest.

---

## 🛠️ Tech stack

| Concern | Crate |
|---------|-------|
| GUI | `eframe` / `egui` 0.31 |
| Serialization | `serde`, `serde_json`, `toml` |
| Archive | `tar`, `zstd` |
| Encryption | `chacha20poly1305`, `argon2` |
| HTTP | `reqwest` (rustls), `tokio`, `futures` |
| Hashing | `sha2`, `hex` |
| Misc | `anyhow`, `dirs`, `chrono`, `tempfile` |

---

## 🔐 Security

* Commands run with explicit argv vectors — no shell interpolation.
* Archive extraction refuses unsafe paths, symlinks and hard links.
* Elevation is requested per action (UAC / `pkexec` / `sudo`), not globally.
* The GitHub token lives only in memory.
* Encrypted archives are unrecoverable without the password — store it safely.

---

## 🗺️ Roadmap

* [ ] Automatic updates (see [issue #1](https://github.com/cyprien63/BootCrate/issues/1)).
* [ ] GitHub Releases as storage for archives above the Contents API limit.
* [ ] Import/export of single actions between profiles.
* [ ] Package detection from the live machine to bootstrap a profile.
* [ ] More desktop environments for wallpaper/theme application.

---

## 📄 License

MIT — see [LICENSE](LICENSE).
