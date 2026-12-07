# 📦 BootCrate

**BootCrate** is a lightweight, native desktop application written in **Rust** designed to automate the setup, configuration, and restoration of **Windows** and **Linux** machines from a single portable profile.

No Electron, no heavy web runtimes—just a fast native interface powered by `egui` and high-ratio `tar` + `zstd` archives.

---

## ✨ Features

* **Cross-Platform Provisioning (Windows & Linux)**
  * **Windows**: Automate `winget` packages, `npm` globals, PowerShell scripts, and silent `.exe` / `.msi` installers from direct URLs or local files.
  * **Linux**: Automate `apt` packages, `npm` globals, shell scripts, local/remote `.deb` packages, and automatic `.AppImage` integration (`chmod +x`, installation directory, and `.desktop` entry generation).
* **System & Appearance Customization**
  * Save and restore wallpapers, desktop themes, dotfiles, and custom post-install commands.
* **True Offline Mode**
  * Export your profile in **Offline Mode** to automatically download and bundle all installers (`.exe`, `.msi`, `.deb`, `.AppImage`, assets) inside a single compressed archive—ready to deploy on air-gapped or offline machines.
* **High-Performance Compression & Encryption**
  * Bundles configurations and binaries into compact `.tar.zst` (Zstandard) archives with optional password encryption (`ChaCha20-Poly1305` + `Argon2`).
* **Optional GitHub Sync**
  * Push and pull your configuration profiles directly to your own GitHub repository.

---

## 🛠️ Tech Stack

* **Language**: Rust
* **GUI**: [`eframe` / `egui`](https://github.com/emilk/egui) (Immediate-mode native GUI)
* **Archiving & Compression**: `tar` + `zstd`
* **Encryption**: `chacha20poly1305` + `argon2`
* **Networking**: `reqwest` + `tokio`

---

## 🚀 Getting Started

### Prerequisites
* [Rust & Cargo](https://rustup.rs/) installed on your system.
* **Linux build dependencies** (Debian/Ubuntu):
  ```bash
  sudo apt install -y libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev libssl-dev pkg-config
