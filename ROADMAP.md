# DodaZip — Product Roadmap & Future Milestones

This document tracks planned features, enhancements, and architectural milestones for upcoming versions of DodaZip beyond **v0.2.0**.

---

## 🎯 Completed in v0.2.0 - v0.2.5 (Current Release)

* ✅ **Self-Healing Parity Repair (`repair_archive`)**: Reconstructs damaged chunks from Reed-Solomon parity records on demand.
* ✅ **Fault-Tolerant Data Salvage**: Automatic continuation of archive extraction to recover all intact files when corruption occurs.
* ✅ **Multi-Core Rayon Parallel Encryption & ECC**: High-throughput parallel processing across modern multi-core processors.
* ✅ **Precision Error Messaging**: Clear separation between wrong passwords and disk data corruption.
* ✅ **Real-Time Cancellation & Streaming Progress**: Instant Esc/Cancel support with non-blocking background workers.
* ✅ **Multi-Tab File Explorer & Acrylic UI**: Tabbed file navigation, dark/light modes, and DoD 3-pass permanent file shredder.

---

## 🎯 v0.3.0 Milestone: Portability & Distribution

### 1. 📦 Self-Extracting Archives (SFX)
- **Goal:** Allow users to create standalone `.exe` archives that unpack themselves on any Windows machine with a single double-click.
- **Implementation:** 
  - Embed a lightweight, headless Rust stub extractor (`sfx-stub.exe`, ~150 KB).
  - Append the compressed `.dzip` or `.zip` payload with an offset marker.
  - Optional custom GUI prompt for target directory and extraction password.

### 2. ☁️ Automated Cloudflare R2 Bucket CDN Deployment
- **Goal:** Push compiled binaries and updates to Cloudflare R2 bucket (`download.dodatech.com`) alongside GitHub Releases.
- **Implementation:**
  - Standard S3-compatible API upload script (`scripts/r2_upload.py`).
  - Automatic `latest.json` metadata sync for built-in in-app auto-updates.
  - Zero-cost egress bandwidth utilizing Cloudflare's global edge network.

### 3. 🐧 Cross-Platform Desktop Builds (Linux & macOS)
- **Goal:** Provide official binaries for Linux distributions and Apple macOS.
- **Implementation:**
  - **Linux:** Native `.deb` (Debian/Ubuntu), `.rpm` (Fedora/RHEL), `.AppImage`, and `.tar.gz`.
  - **macOS:** Universal `.dmg` bundle with Apple Silicon (aarch64) and Intel (x86_64) support.
  - Leverage Tauri v2's cross-platform runtime and existing memory-safe Rust core.

---

## 🎯 v0.4.0 Milestone: Advanced Power Tools

### 4. 🪟 Windows 11 Modern Context Menu (Sparse Package)
- **Goal:** Seamlessly appear in the primary top-level Windows 11 right-click menu without requiring users to click *"Show more options"*.
- **Implementation:**
  - Package an identity manifest (`AppxManifest.xml`) and register a Sparse Package via Windows MSIX APIs.
  - Implement `IExplorerCommand` COM interface for native Shell verbs.

### 5. 💬 Archive Comments & Metadata Annotations
- **Goal:** Add and edit descriptive comments, README notes, or license text directly embedded inside `.dzip` and `.zip` archives.
- **Implementation:**
  - GUI comment editor tab in the Archive Properties view.
  - CLI support: `dodazip comment <archive> "Deployment Build 2026-11"`.

### 6. ⚡ Multi-Core Accelerated Deduplication
- **Goal:** Scale FastCDC chunking and BLAKE3 hashing across all available CPU cores using Rayon chunk streaming for massive 100+ GB datasets.

---

---

## 🚀 v0.2.3+ Planned Milestone: Competitor Parity & New Rust Crates

> **Release Note:** Increment version to **`v0.2.3`** before building the next installation packages (`Cargo.toml`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`, `package.json`, `ui/src/utils/updateChecker.ts`, `scripts/installer.nsi`, `dodazip/latest.json`).

### 1. Missing Features & Competitor Gaps to Close
* [ ] **Windows 11 Primary Context Menu (`IExplorerCommand` / Sparse Package):** Appear directly in the top-level Windows 11 right-click menu (matching NanaZip, WinRAR, Bandizip) plus **Windows Taskbar Progress Bar (`ITaskbarList3`)**.
* [ ] **1-Click Silent In-App Auto-Updater:** Upgrade from browser download links to silent in-app download, signature verification, and restart.
* [ ] **In-Archive Wildcard Search & Dual-Pane Commander Mode:** Recursive wildcard filtering (`*.pdf`, `*.rs`) inside large open archives and optional side-by-side dual-pane browsing (`F9`).
* [ ] **Batch Queue & Multi-Archive Actions:** Support *"Extract each archive to separate folder"*, *"Test all selected archives"*, and batch archive conversion.
* [ ] **Multi-Volume Split Archives (`.7z.001`, `.zip.001`/`.z01`, `.part1.rar`):** Native creation and seamless extraction of split volumes for standard formats.
* [ ] **In-Place Editing for `.7z` & `.dzip`:** Add, delete, or update files inside existing `.7z` and `.dzip` archives (matching `.zip` in-place editing).
* [ ] **Full AES-256 `.zip` (WinZip AE-2) & `.7z` Interoperability:** Create and extract password-protected `.zip` and `.7z` archives compatible with 7-Zip and WinRAR.
* [ ] **CLI (`dodazip.exe`) Format Parity:** Bring GUI-only format crates (`cab`, `cpio`, `backhand`, `delharc`, `iso9660`, `udif`, `cfb`, `ignore`) into the root `dodazip` CLI crate.
* [ ] **Disk Image Support (`.wim`, `.vhd`/`.vhdx`, `.ext4`):** Direct inspection and extraction of Windows/Linux disk images like 7-Zip.
* [ ] **Code Signing (SignPath.io):** Sign `.exe` installers, `dodazip-ui.exe`, `dodazip.exe`, and SFX stubs to eliminate Windows SmartScreen warnings.

### 2. Useful Rust Crates to Add
| Crate | Target | Purpose |
| :--- | :--- | :--- |
| **`windows`** (`windows-rs`) | GUI / Shell | Windows 11 `IExplorerCommand`, `ITaskbarList3` taskbar progress, NTFS reparse-point safety |
| **`tauri-plugin-updater`** | GUI | Silent 1-click signed in-app self-updates |
| **`xxhash-rust`** (`xxh3`, `xxh64`) | Core + GUI | Ultra-fast 10–30 GB/s XXH3/XXH64 checksums (7-Zip parity) & fast dedup pre-checks |
| **`globset`** | Core + GUI | Compiled wildcard include/exclude filtering (`--include` / `--exclude`, in-archive search) |
| **`indicatif` + `console`** | CLI | Real-time terminal progress bars, ETA, and `MB/s` throughput in `dodazip.exe` |
| **`aes-gcm`** + `zip`/`sevenz-rust` AES features | Core + GUI | Hardware-accelerated AES-256-GCM in `.dzip` + AES-256 `.zip` / `.7z` interoperability |
| **`zopfli`** | Core + GUI | Optional "Ultra" mode producing 3–8% smaller 100% standard DEFLATE `.zip` files |
| **`junction`** | Core + GUI | Safe detection/handling of Windows NTFS junctions & symlinks against traversal attacks |
| **`wim` / `fatfs` / `ext4-view`** | Core + GUI | Read/extract Windows `.wim` and Linux `.ext4`/FAT disk images |

---

*Last Updated: December 2026 &bull; DodaTech Engineering*
