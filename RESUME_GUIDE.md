# DodaZip — Laptop Migration, Backup & Resume Guide

This guide contains everything you need to safely back up this project, replace your laptop's hard disk, reinstall your Windows environment, and resume development smoothly without any lost work.

---

## 1. Pre-Backup Checklist (Before Swapping the Hard Disk)

> [!IMPORTANT]
> **Do NOT copy `target/` or `ui/node_modules/` into your backup.**
> Intermediate build caches, dependency objects, and node modules consume **12+ GB** and contain hundreds of thousands of tiny files.
> The clean source code of DodaZip is only **~15 MB** and copies to a USB drive in seconds.

### Quick Clean Commands (Run in PowerShell before copying):

```powershell
cd C:\projects\DodaZip

# 1. Clean Rust build targets
cargo clean

# 2. (Optional) Remove node_modules to keep backup featherlight
Remove-Item -Recurse -Force ui\node_modules -ErrorAction SilentlyContinue
Remove-Item -Recurse -Force ui\dist -ErrorAction SilentlyContinue
```

### What to Copy to your External Drive / USB:
* Copy the entire `C:\projects\DodaZip\` folder to your external drive.
* Verify the copied folder size is **under 50 MB** (without `target/` and `node_modules/`).

---

## 2. Fresh Windows Setup (After Installing New Hard Disk)

Once Windows 11/10 is installed on your new drive, open **PowerShell as Administrator** and run:

### Step 1: Install Git & Node.js (via winget)
```powershell
winget install --id Git.Git -e --source winget
winget install --id OpenJS.NodeJS.LTS -e --source winget
```

### Step 2: Install Visual Studio 2022 C++ Build Tools
Rust on Windows uses the MSVC compiler (`x86_64-pc-windows-msvc`) and requires the C++ Build Tools:
```powershell
winget install --id Microsoft.VisualStudio.2022.BuildTools --override "--passive --config vsbuildtools.json --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
```
*(Alternatively, download the installer from [Visual Studio Downloads](https://visualstudio.microsoft.com/visual-cpp-build-tools/) and check **"Desktop development with C++"**).*

### Step 3: Install Rust (`rustup`)
```powershell
winget install --id Rustlang.Rustup -e --source winget
```
Open a new terminal to verify:
```powershell
rustup default stable-x86_64-pc-windows-msvc
rustc --version
cargo --version
```

*(Note: Windows 10/11 already has Microsoft Edge WebView2 runtime pre-installed, so no separate WebView2 install is needed for Tauri).*

---

## 3. Restoring & Resuming DodaZip

1. Copy the `DodaZip` folder from your external drive to `C:\projects\DodaZip`.
2. Open PowerShell in `C:\projects\DodaZip`:

### Step 1: Install Frontend Dependencies
```powershell
cd C:\projects\DodaZip\ui
npm install
npm run build
cd ..
```

### Step 2: Run Backend Tests (Verify 26/26 Tests Pass)
```powershell
cargo test --lib
```
*Expected: `test result: ok. 26 passed; 0 failed; 0 ignored`.*

### Step 3: Check Tauri Backend Compilation
```powershell
cargo check --manifest-path src-tauri/Cargo.toml
```

### Step 4: Run Development Mode (Desktop App)
```powershell
# Run the desktop app with hot-reloading:
npm run tauri dev
```

---

## 4. Current State of the Project (Completed Milestones)

All core architecture, bug fixes, and flagship features are verified and working:

### 🛡️ Flagship Data Recovery & Error Protection
* **Distinct Error Messages**: Replaced the ambiguous `"Decryption failed - wrong password or corrupted data"` with exact messages:
  * Incorrect password: `"Incorrect password. Please verify and try again."` (auto-focuses password box in red).
  * Corrupted data on disk: `"Archive data is corrupted on disk (cryptographic integrity check failed)"`.
  * Checksum mismatch: `"Data corruption detected: BLAKE3 checksum mismatch"`.
  * Password required: `"Archive is encrypted - password required"`.
* **Fault-Tolerant Data Salvage**: If an archive contains 10 files and 1 file is damaged beyond repair, DodaZip **does not abort**. It salvages and verifies all 9 healthy files to disk and informs the user:
  > *"Recovery Complete: Successfully salvaged 9 of 10 files into your target folder. 1 file suffered damage beyond parity capacity."*
* **One-Click Parity Repair Tool (`repair_archive`)**:
  * Added dedicated archive repair engine in `src/archive.rs` (`repair_and_rebuild`) and `src-tauri/src/main.rs`.
  * Accessible from **Tools → Repair Archive...** or directly via the **`[🛠️ Attempt Parity Repair]`** button inside the Integrity Verification dialog.
  * Reconstructs damaged chunks using Reed-Solomon parity records and outputs a clean `<name>_repaired.dzip`.

### ⚡ Performance & Responsiveness
* **Multi-Core Rayon Parallel Encryption & ECC**: Encrypts and computes Reed-Solomon parity shards across all CPU cores simultaneously (`chunks.par_iter_mut()`), speeding up 250MB+ archives from minutes to seconds.
* **Non-Blocking Background Extraction**: Offloaded heavy decompression to Tokio background worker threads (`spawn_blocking`), preventing the UI from freezing or getting stuck at 0%.
* **Smooth Live Streaming Progress Bars**: Pinned progress banners in both `CompressModal.tsx` and `ExtractView.tsx` stream chunk extraction percentages in real time.
* **Instant Cancellation**: Real-time thread-safe `cancel_flag` lets users hit Cancel or Esc at any time during compression or extraction.

### 🪟 UI & Explorer Fixes
* **Input Deletion Protection**: Fixed global keydown handler in `Home.tsx` so pressing Delete inside file name input fields no longer triggers file deletion prompts.
* **Delete & Shred Safety**: The Cancel button is focused by default in confirmation modals so hitting Enter reflexively does not destroy files.
* **Status Bar & Details Panel**: Real file counts, uncompressed sizes, and accurate `XChaCha20-Poly1305 (256-bit)` labels.

---

## 5. Strict User Directives & Next Steps

> [!WARNING]
> **DO NOT MAKE INSTALLATION FILES AGAIN AND AGAIN:**
> The user explicitly requested not to run `cargo tauri build` or generate `.exe`/`.msi` installers repeatedly during feature testing.
> Test and verify all features in the browser or via `cargo test --lib`, `cargo check`, and `npm run build`.

### Immediate Next Steps to Resume:
1. Boot into new hard disk and complete Section 2 & 3 above.
2. Confirm `cargo test --lib` passes (26/26).
3. Test UI features in development mode via `npm run tauri dev`.
4. Proceed to final polish items as requested by the user.
