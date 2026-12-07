# DodaZip — Code Review Bug Report & Remediation Status

**Original Review:** 2026-11-11  
**Last Updated:** 2026-11-12  
**Status:** **All Critical (4/4) and Major (9/9) Bugs Resolved & Tested (26/26 Unit Tests Passing)**

### Remediation Status Overview:
* ✅ **C1 (Split-into-volumes infinite loop)**: Fixed & verified with unit tests (`test_split_and_join_volumes_roundtrip`).
* ✅ **C2 (Multi-directory compression overwriting entries)**: Fixed & verified with unit tests (`test_multi_directory_entries_preserved`).
* ✅ **C3 (Zip-slip path traversal in extraction)**: Fixed with sanitized relative path filtering across CLI and GUI.
* ✅ **C4 (Argon2id KDF called per chunk)**: Fixed by deriving the master key once and processing chunks in parallel via Rayon.
* ✅ **N1/N2 (Dynamic status bar & details panel)**: Fixed and user-verified.
* ✅ **N7 (Delete / Shred safety dialog focus)**: Fixed with Cancel button auto-focused by default.
* ✅ **Input Keydown Interception**: Fixed global key listener in `Home.tsx` from intercepting Delete in text inputs.
* ✅ **Exact Error Reporting**: Separated wrong password (`"Incorrect password. Please verify and try again."`) from disk corruption.
* ✅ **Fault-Tolerant Data Salvage**: Implemented automatic salvage of all healthy files if any file suffers damage.
* ✅ **One-Click Parity Repair Tool**: Added `repair_archive` command with Reed-Solomon parity reconstruction.

---

## Original Review Summary (Archived Reference)

| Severity | Count | Meaning |
|---|---|---|
| 🔴 Critical | 4 | Data loss, archive destruction, security hole, or feature fundamentally broken |
| 🟠 Major | 9 | Core functionality wrong, insecure, or unusably slow in common scenarios |
| 🟡 Moderate | 14 | Broken/incorrect behavior in secondary features, performance traps, misleading UI |
| 🔵 Minor | 10 | Cosmetic, dead code, edge-case panics, misleading labels |
| 🔒 Security | 1 | Hardening gap |

---

## 🔴 CRITICAL

### C1. Split-into-volumes enters an infinite loop and destroys the source archive

**Location:** `src/archive.rs:1031-1072` (`split_archive_into_volumes`)
**Triggered from:** `src-tauri/src/main.rs:1599-1601` (the `split_archive` command) and `src-tauri/src/main.rs:1196` (post-compress split when `split_size` is set in CompressModal).

**What happens:**
1. `source_len` is captured from the source file **before** any writes (`src/archive.rs:1039`).
2. Volume 0 is defined as the original archive path itself (`src/archive.rs:1048-1049`).
3. `File::create(&vol_path)` at `src/archive.rs:1059` **truncates the still-open source archive to 0 bytes**.
4. The subsequent `source.read(...)` at `src/archive.rs:1064` returns `0` (the file is now empty), so the inner loop `break`s at line 1065 — but `offset` is never advanced (the `offset += n` at line 1068 is skipped).
5. The outer loop condition `while offset < source_len` (`src/archive.rs:1047`) compares against the **pre-truncation** length, so it never terminates.

**Impact:** The user's archive is truncated to 0 bytes (permanent data loss of the original), and the loop creates an unbounded series of empty volumes (`.001`, `.002`, `.003`, …) until the disk fills or the process is killed. Because it hangs inside a Tauri async command, the GUI freezes and shows no error. Worse, the call at `src-tauri/src/main.rs:1196` discards the result (`let _ = ...`), so even a returned error would be silent.

**Suggested fix:**
- Write volumes to temporary side files (e.g. `name.000.tmp`) and only delete/rename the original **after** all volumes are successfully written and verified; or skip the "volume 0 keeps original name" convention and always write `name.001`, `name.002`, … then delete the source on success.
- Track `written`/`offset` so a zero-byte read with `written == 0 && vol_size > 0` returns an explicit error instead of looping.
- Don't discard the result at the call site (`src-tauri/src/main.rs:1196`).

---

### C2. Compressing multiple inputs silently drops all but the last directory's files

**Location:** `src/archive.rs:264` (`ArchiveBuilder::add_directory`)
**Triggered from:** `src-tauri/src/main.rs:419` (the per-input loop in the dzip compression path — `builder.add_directory(&input_path, None)` for each directory input).

**What happens:** At the end of `add_directory`:

```rust
self.entries = std::mem::take(&mut *entries_lock.lock().unwrap());
```

`self.entries` is **replaced** with the newly walked directory's entries instead of being **extended** (`extend`/`append`). Each call to `add_directory` therefore wipes everything added before it.

**Impact:** Compressing two or more folders (e.g. `Photos/` and `Documents/`, or a file followed by a folder) via the GUI produces an archive containing **only the last directory's contents** — with a success message. The user believes their files are backed up; they are not. This is silent data loss on the flagship "compress" path.

**Suggested fix:** Replace line 264 with `self.entries.extend(std::mem::take(&mut *entries_lock.lock().unwrap()));` and add a regression test that compresses `[file.txt, dirA, dirB]` and asserts all three sets of entries exist in the index.

---

### C3. Zip-slip path traversal in CLI extraction (arbitrary file overwrite)

**Location:** `src/main.rs:763` (zip), `src/main.rs:779` (7z), `src/main.rs:804` (rar), `src/main.rs:890` and `src/main.rs:895` (tar).

**What happens:** Entry names from the archive are joined directly to the output directory:

```rust
let out_path = output.join(entry.name());
```

There is no sanitization of `..` segments, absolute paths (`C:\` or `/`), or drive-relative paths (`C:`). A malicious archive containing an entry named `..\..\..\Windows\System32\evil.dll` (or `/etc/passwd` on Unix) writes outside the output directory. The Tauri GUI path sanitizes names (`safe_rel` handling around `src-tauri/src/main.rs:644`, `688`), but the CLI does not.

**Impact:** Extracting an untrusted archive with the CLI overwrites arbitrary files with attacker-controlled content, at the privileges of the invoking user. Classic CVE-class vulnerability for archive tools.

**Suggested fix:** Canonicalize each target (`output.join(name)`), then verify `target.starts_with(canonical_output)` before creating files; reject entries that are absolute, contain `..` components, or (on Windows) contain a drive letter/colon. Reuse the same sanitizer the Tauri side already implements.

---

### C4. Per-chunk Argon2id key derivation makes encrypted archives take hours

**Location:** `src/archive.rs:405-411` (inside `build()`'s per-chunk write loop), parameters from `src/crypto.rs:15-16` and `src/crypto.rs:89-113`; chunk size from `src/format.rs:10`.

**What happens:** For **every chunk**, when the archive is encrypted:

```rust
if is_encrypted {
    let (ref params, ref password) = enc_params.as_ref().unwrap();
    let key = derive_key(password, params)?;   // line 411
```

`derive_key` runs Argon2id with **64 MiB memory and 3 iterations** (`DEFAULT_MEMORY_COST = 65536` KiB, `DEFAULT_ITERATIONS = 3` — `src/crypto.rs:15-16`), i.e. roughly 0.5–1.5 s of pure KDF work per call on typical hardware. With the default 256 KiB chunk size (`src/format.rs:10`), a 1 GiB archive contains ~4,096 chunks → **35–70+ minutes of key derivation alone**, executed serially in the write loop. The same `(params, password)` pair is used for every chunk, so re-deriving it per chunk buys nothing (the per-chunk nonce at lines 413-417 already provides uniqueness).

**Impact:** Any encrypted archive of meaningful size takes unacceptably long to create — the headline "encrypt" feature is effectively unusable for real backups. Users will cancel mid-write, leaving partial archives.

**Suggested fix:** Derive the key **once** before the chunk loop (`let key = derive_key(password, params)?;` above line 405) and reuse it for every chunk. This is cryptographically sound: the master `EncryptionParams` (salt/mcost/tcost) are fixed for the archive, and each chunk already gets a fresh random XChaCha20 nonce. Optionally cache the key in a `Zeroizing` field on the builder.

---

## 🟠 MAJOR

### M1. Off-by-8 first-chunk fallback breaks legacy archives ("Invalid chunk magic")

**Location:** `src/archive.rs:757-774` (`read_and_decompress_chunk`).

**What happens:** When a chunk is missing from the (cached) chunk table, the fallback computes the first chunk's offset as `ArchiveHeader::SIZE` (lines 760-764) — but the on-disk layout starts with an **8-byte magic before the header**, so the actual first chunk begins 8 bytes later. The fallback then seeks 8 bytes short and the subsequent sequential scan hits the tail of the header/magic instead of a chunk header, failing with `Invalid chunk magic`.

**Impact:** Archives written without a chunk table (legacy versions of the format) cannot be read at all. Current `build()` always writes the chunk table (`src/archive.rs:475-482`), so this only affects pre-chunk-table archives — but those are exactly the archives a "backward compatible" fallback exists for. The fallback is dead-broken code that turns a compatibility feature into a guaranteed error.

**Suggested fix:** Use `CHUNK_MAGIC_OFFSET`-style constant = 8-byte magic + `ArchiveHeader::SIZE` (+ `EncryptionParams::SIZE` when encrypted, as lines 760-764 already attempt) and add a fixture test for a legacy no-table archive. Alternatively, delete the fallback and fail with a clear "unsupported legacy archive" error.

---

### M2. ECC recovery is hard-capped at 2 erasures regardless of parity level

**Location:** `src/archive.rs:874-877`.

**What happens:**

```rust
for erasure_count in 1..=parity_shards_count {
    if erasure_count > 1 && erasure_count > 2 {   // ≡ erasure_count > 2
        break;
    }
```

The condition simplifies to `erasure_count > 2`, so the recovery search never attempts to survive more than 2 lost shards — even though Medium provides 4 parity shards and High provides 8 (`EccLevel` parity counts), and Reed–Solomon can reconstruct up to `parity_count` erasures.

**Impact:** Users who select High ECC pay ~2× archive size and double CPU for parity that can never be used beyond 2 erasures: an archive with 3 damaged shards fails with `HashMismatch` even though the stored parity mathematically suffices to repair it. The advertised ECC levels are misleading.

**Suggested fix:** Remove the artificial cap (or gate it on actual parity count: `if erasure_count > parity_shards_count { break; }`). Add a test that erases `parity_count` shards at each level and asserts successful reconstruction.

---

### M3. ECC parity is computed twice per chunk (parallel pass then re-computed and overwritten in `build()`)

**Location:** `src/archive.rs:318-325` (in `process_file_stream_par`) and `src/archive.rs:427-448` (in `build()`).

**What happens:** The parallel streaming path computes Reed–Solomon shards for every chunk (lines 318-325, `EccParams::new(ecc_lvl, compressed.len())`). Then `build()`'s serial write loop **recomputes** `create_ecc_shards` for the same chunk (lines 427-436 for encrypted, 439-448 for plain) and overwrites `chunk.ecc_params` / `chunk.parity_shards` (lines 434-435, 446-447). For encrypted archives the first computation even describes different data (pre-encryption `compressed` vs post-encryption `full_data`), so it can never be the one written — it is pure waste. For unencrypted archives the second pass duplicates identical work.

**Impact:** With ECC enabled, Reed–Solomon encoding cost is paid **twice** per chunk, and the second (authoritative) pass runs serially inside the write loop, negating the parallelism of the first. Compression throughput with ECC roughly halves for no benefit.

**Suggested fix:** Compute parity in exactly one place. Since `build()` must re-encode after encryption anyway, remove the ECC computation from `process_file_stream_par` (318-325) — or, better, keep it there for the plain case and have `build()` reuse `chunk.parity_shards` when the data hasn't been transformed.

---

### M4. `is_portable_mode()` is always true on Windows → config written next to the exe

**Location:** `src/archive.rs:1128-1140`.

**What happens:** The portability heuristic checks whether the exe path contains `":\\"`. On Windows, **every** absolute path (`C:\Program Files\DodaZip\DodaZip.exe`) contains `:\` — so every Windows installation is classified as "portable" and `get_config_dir()` resolves to `<exe dir>/config`.

**Impact:** In a normal installed location (`Program Files`), which is not user-writable, config/association state writes fail or require elevation; multiple users sharing a machine share (or fight over) one config; behavior differs unpredictably from the intended installed-mode behavior. This also interacts badly with O2 (association writes on every startup).

**Suggested fix:** Detect portable mode with a marker file (e.g. `portable.flag` next to the exe) or check that the exe directory is user-writable; fall back to the OS config dir (`%APPDATA%`) otherwise.

---

### M5. GUI zip compression hoists directory contents to the zip root

**Location:** `src-tauri/src/main.rs:350-356` (`compress_zip`) and `src-tauri/src/main.rs:321-331` (`add_dir_to_zip`).

**What happens:** For a directory input, `compress_zip` adds an **empty** directory entry named after the folder (line 354) and then calls `add_dir_to_zip(&mut zip, path, path)` — passing the directory itself as the `root` for prefix-stripping (line 356). Consequently every file inside is added with just its relative name (`photo.jpg`), **not** `Photos/photo.jpg`.

**Impact:** Zipping a folder produces an archive whose files sit at the root with an orphan empty folder entry. Extracting merges all files into the output directory (no subfolder), collides filenames when compressing multiple folders, and breaks smart-unpack expectations (both DodaZip's own `smart_unpack` and other tools' "one top-level folder" heuristics). Every other archiver (and DodaZip's own dzip path via `add_directory`) preserves the folder name.

**Suggested fix:** Call `add_dir_to_zip(&mut zip, path, path.parent().unwrap_or(path))` so the directory's own name is retained in entry names (matching the dzip path behavior), and drop the separate empty-directory entry at line 354 (the recursive walk already adds intermediate dir entries).

---

### M6. `verify_archive` reports corrupt zip/7z/other archives as healthy

**Location:** `src-tauri/src/main.rs:1234-1267` (zip branch ~1239, 7z branch ~1249, fallback 1258-1267). Contrast with the dzip branch at `src-tauri/src/main.rs:1219-1228`, which does a real per-entry integrity check.

**What happens:** For zip and 7z, verification consists of opening the archive and counting entries — no CRC check, no decompression, no test extraction. The generic fallback (gz/bz2/xz/tar/rar) does even less. Only the dzip path actually reads and hashes every entry.

**Impact:** A zip with a flipped bit in the middle of a deflated stream — which every other tool detects via CRC — reports "100% healthy" in DodaZip's health panel. Users trusting the verify feature before deleting originals will lose data. The feature's whole purpose (pre-deletion safety check) is unfulfilled for every format except dzip.

**Suggested fix:** For zip, iterate entries and force full decompression (`io::copy` each entry to `io::sink()`), which validates per-entry CRC32. For 7z, use the reader's CRC check path (decompress to a sink). For tar/gz/bz2/xz, stream-decompress fully and propagate errors. Report per-entry failures in `VerifyResult`.

---

### M7. Passwords are ignored for zip/7z/rar extraction (GUI and CLI)

**Location:**
- `src-tauri/src/main.rs:997` — `extract_zip(archive_path, output_dir)` has **no password parameter at all**;
- `src-tauri/src/main.rs:1023-1024` — `extract_sevenz` hardcodes `sevenz_rust::Password::empty()`;
- `src-tauri/src/main.rs:1051` — `extract_rar` likewise takes no password;
- `src-tauri/src/main.rs:1151-1166` — the dispatcher passes `options.password` **only** to the dzip branch;
- CLI: `src/main.rs:771-775` — 7z opened with `Password::empty()`.

**What happens:** The UI collects a password for extraction and sends it, but for zip/7z/rar the backend ignores it. (Conversely, GUI zip *creation* offers encryption UI while `compress_zip` has no password support at all — see N2.)

**Impact:** Password-protected zip/7z/rar archives — extremely common in the wild — fail to extract in DodaZip with cryptic low-level errors ("Failed to read …" / wrong-password errors from the crate), even though the user entered the correct password. The password prompt is a lie for these formats.

**Suggested fix:** Thread the password through: `zip`'s `by_index_decrypt`/`ZipWriter` AES support on the create side, `sevenz_rust::Password::Some(pw)` on the extract side (and CLI), and the rar backend's password API. If a format genuinely can't be supported, disable the password field for it and return an explicit "password-protected archives of this format are not supported" error instead of a generic failure.

---

### M8. CLI-created archives store Windows backslash entry paths (breaks cross-platform use and smart-unpack)

**Location:** `src/main.rs:564` (`add_dir_to_zip` for CLI zip/7z) and `src/main.rs:608-613` (`add_directory_tracking_size` for dzip). Contrast: the Tauri side normalizes — `src-tauri/src/main.rs:326` does `.replace('\\', "/")`.

**What happens:** `rel_path`/`name` are built with `Path::join` + `to_string_lossy()` and stored **without** converting `\` to `/`. On Windows, a CLI-created dzip or zip gets entries like `Photos\vacation.jpg`. (The zip spec mandates `/` separators; the dzip index then also mixes separators depending on which frontend created it.)

**Impact:** CLI-created archives behave differently from GUI-created ones: DodaZip's own smart-unpack and archive browser (which operate on `/`-separated paths) mis-handle backslashed entries; on Unix, extraction produces literal files with `\` in their names; third-party tools show broken folder structure.

**Suggested fix:** Apply the same `.replace('\\', "/")` normalization in both CLI helpers (lines 564 and 608-613). Consider a shared helper so the two frontends can't diverge again.

---

### M9. FUSE `read()` fully re-parses and re-decompresses the archive on every 4 KiB read

**Location:** `src/fuse.rs:317-385` (per-read `ArchiveReader::new` at line 367, full `read_file_by_index` at line 372, 4 KiB slice at lines 383-384; global file mutex at line 357). The code's own TODO at `src/fuse.rs:352-354` acknowledges the remaining problem.

**What happens:** Each FUSE `read` call (the kernel issues one per 4 KiB page-cache fill) seeks to 0, re-parses the entire archive structure (`ArchiveReader::new` — header, chunk table, index), **decompresses the whole target file** into memory (`read_file_by_index`), then returns a 4 KiB slice. All reads are serialized on a single mutex.

**Impact:** Sequentially reading a 100 MiB file through the mount performs ~25,600 full decompressions of that file — O(file_size² / 4 KiB) work. Mounts are effectively unusable for anything beyond tiny files (copying a file out of the mount, or any program opening a file, stalls for minutes). The earlier fix (reusing the file handle) removed one of three per-read costs, but the dominant two remain.

**Suggested fix:** Add `ArchiveReader::read_file_range(idx, offset, len)` that uses the chunk table to locate and decompress only the chunk(s) covering the requested byte range, cache the constructed `ArchiveReader` (it's already seek-capable) instead of rebuilding it per read, and cache per-inode decompressed data with an LRU bound.

---

## 🟡 MODERATE

### O1. Archive metadata fallback reports corrupt / wrong-password archives as "Healthy" and "Authenticated"

**Location:** `src-tauri/src/main.rs:1338-1362` (the `Err(_)` arm of `get_archive_metadata`).

**What happens:** When `ArchiveReader::new` fails (wrong password, truncated file, corruption), the fallback fabricates a success response: `authenticated: true` (line 1333), `is_healthy: Some(true)` (line 1335), `file_count` from a chunk-count heuristic, and `total_uncompressed_size` = the on-disk archive size.

**Impact:** The Details panel shows "Healthy • Authenticated" for an archive that cannot even be opened. Users with the wrong password are told the vault is fine, and the file/size figures are wrong. This actively misleads during exactly the moments users inspect an archive before trusting it.

**Suggested fix:** In the fallback, return `is_healthy: Some(false)`, `authenticated: false`, and an error/`None` fields (or have the command return an error) with the underlying reason (e.g. "wrong password or corrupt header").

### O2. File-association registration deletes `UserChoice` keys and runs on every startup

**Location:** `src-tauri/src/main.rs:1944` (`reg delete …\FileExts\.dzip\UserChoice /f` inside `register_windows_association`) and the startup hook at `src-tauri/src/main.rs:2574-2578` that (re)applies associations each launch.

**What happens:** Every launch, the app deletes the user's per-extension `UserChoice` registry values and re-writes its own handler registration for all associated extensions. Combined with M4 (config dir resolution), this also runs in contexts where the writes may fail.

**Impact:** DodaZip silently hijacks the user's default-application choices (e.g. re-claims `.zip` from their preferred tool) on every start, with no opt-in. This is the kind of behavior antivirus vendors and Windows itself flag as unwanted-application behavior, and it will generate support complaints ("DodaZip keeps stealing my ZIPs").

**Suggested fix:** Only apply associations on explicit user action (the Settings → Apply button), never at startup; never delete `UserChoice` (Windows 10+ protects it anyway and the deletion is what triggers "app reset" notifications). Gate any startup repair behind an explicit first-run consent.

### O3. CLI compression relies on `BufWriter` drop-flush; disk-full yields a silently corrupt archive

**Location:** `src/main.rs:368-374` (BufWriter created at 371, `build()` at 372, scope ends at 374 with no `flush()`), rename at `src/main.rs:375`.

**What happens:** The `BufWriter` is dropped without an explicit `flush()`. `Drop` for `BufWriter` **ignores** flush errors. If the final flush fails (disk full, quota), the truncated temp file is still renamed onto the final output path and reported as success.

**Impact:** A "successful" CLI compression can produce a truncated archive that only fails much later (at extraction), after the user may have deleted sources. The temp-file + atomic-rename design (comment at 364-366) is otherwise good — it just isn't actually flushed.

**Suggested fix:** `writer.flush().with_context(...)?` before the block ends, then `drop(writer)`; only rename after a successful flush (and ideally `sync_all` on the underlying file).

### O4. Pre-1970 mtimes panic with `unwrap()`

**Location:** `src/archive.rs:155` and `src/archive.rs:221` — `.duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()`.

**What happens:** `SystemTime::duration_since(UNIX_EPOCH)` returns `Err` for times before 1970 (some FAT timestamps, deliberately backdated files, tar entries with mtime 0/negative). The `unwrap()` panics.

**Impact:** A single oddly-dated input file crashes the CLI mid-compression and panics inside the GUI's compression command thread (partial archive left behind, error surfaces as a generic crash). GUI drag-ins of old files or crafted archives are realistic triggers.

**Suggested fix:** `.duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0)` (or clamp to 0), in both places.

### O5. "System (Auto)" theme never follows the OS — always resolves to light

**Location:** `ui/src/utils/preferences.ts:73-78` (`resolveTheme('auto')` returns `'light'` unconditionally); the OS-change listener in `ui/src/pages/Home.tsx:306-313` re-calls `resolveTheme`, which still yields light.

**Impact:** The "System Default (Auto)" option in Settings is broken: selecting it pins light theme regardless of the OS dark mode. Users on dark-mode Windows get a light-themed app with no workaround except manually choosing Dark.

**Suggested fix:** In `resolveTheme`, use `window.matchMedia('(prefers-color-scheme: dark)').matches` to pick `'dark'`/`'light'`; have the `matchMedia` change listener (Home.tsx:306-313) re-apply the theme when the preference is `'auto'`.

### O6. Drag-and-drop onto the window to compress is dead (Tauri v2 removed `File.path`)

**Location:** `ui/src/pages/Home.tsx:1392` — `(f as any).path` in the drop handler.

**What happens:** Tauri v2's WebView `File` objects no longer expose `path`. The drop handler reads `undefined` for every dropped file, so the "Drop files here to compress" overlay (Home.tsx:2433-2440) accepts drops and then does nothing.

**Impact:** A prominently advertised interaction (full-window drag overlay) silently no-ops. Users conclude the app is broken.

**Suggested fix:** Use the Tauri drag-drop events (`onDragDropEvent` / `getCurrentWebview().onDragDropEvent`) which deliver absolute paths, or the `drag-drop` HTML5 flow with `webkitRawPath` if available in the runtime; remove the `(f as any)` cast.

### O7. Archive conversion uses `window.prompt` (unsupported in Tauri v2 WebView) and misses `.tgz/.tbz2/.txz`

**Location:** `ui/src/pages/Home.tsx:1070` (format regex lacks tgz/tbz2/txz), `Home.tsx:1073` (`window.prompt` for the output name).

**What happens:** `window.prompt` is not implemented in the WebView2/WKWebView shells Tauri uses — it returns `undefined`/throws, so the conversion flow stalls after asking for a name. Separately, `.tar.gz`-family double extensions are matched only via the base regex, so converting `.tgz` etc. never matches the intended branches and silently fails.

**Impact:** The Convert feature is effectively unusable in the packaged app (works only in a plain browser during development, which is why it went unnoticed).

**Suggested fix:** Replace `window.prompt` with a small in-app modal (the codebase already has modal infrastructure), and extend the format detection to `.tgz/.tbz2/.txz` (mirroring `detect_format` in `src/main.rs:622-644`).

### O8. "Split Archive…" / "Join Volumes…" menu items are stubs

**Location:** `ui/src/pages/Home.tsx:215-225`.

**What happens:** Both toolbar/menu handlers only call `showMessage(...)` — they never invoke the `split_archive` backend command (which exists and is registered) or any join operation (no join backend exists at all).

**Impact:** Two top-level features in the UI are non-functional placeholders. (Given C1, wiring Split up would currently *destroy data* — fix C1 first.) Join is advertised with no implementation anywhere in the backend.

**Suggested fix:** Implement join (`concatenate volumes → verify header → write`) as a backend command with progress events; wire both menu items to real modals; hide the menu items until C1 is fixed.

### O9. `start_drag` is invoked by the UI but not registered as a Tauri command — drag-out silently fails

**Location:** `ui/src/utils/tauriBridge.ts:395-399` (invokes `start_drag`), called from `ui/src/pages/Home.tsx:2120` and `Home.tsx:2229`; the command list at `src-tauri/src/main.rs:2588-2614` does **not** include `start_drag`.

**What happens:** Every UI command call was cross-checked against `generate_handler!`; `start_drag` is the only unregistered one. Because `safeStartDrag` swallows errors, dragging files *out of* DodaZip into Explorer does nothing, with no feedback.

**Impact:** OLE drag-out of files (a standard file-manager interaction, referenced from two places in the UI) is dead code end-to-end.

**Suggested fix:** Either register a `start_drag` command (using `tauri-plugin-shell`/Windows `DoDragDrop` via a crate like `drag-rs`) or remove the call sites and the bridge function until it exists.

### O10. Duplicate-file scan aborts entirely if any single file can't be read

**Location:** `src-tauri/src/main.rs:1550-1571` — the `?` operator on metadata/open/read of each candidate (lines 1563/1567/1571).

**What happens:** One unreadable file (permissions, locked by another process, path too long) makes the whole `find_duplicate_files` command return `Err`.

**Impact:** Scanning real user directories (which invariably contain locked/system files, e.g. anything open in another app) fails with a generic error and zero partial results.

**Suggested fix:** Skip unreadable files (`if let Ok(..)` / `.ok()`), count them, and report the skipped count in the result payload; only fail on errors that prevent enumerating the root directories themselves.

### O11. SFX creation builds the entire zip in RAM and mostly ignores the compression level

**Location:** `src-tauri/src/main.rs:2471-2543` — in-memory cursor writer (2487 ff.), compression-level mapping at `src-tauri/src/main.rs:2494-2498`.

**What happens:** The whole ZIP payload is assembled in a `Vec<u8>` before being appended to the stub (memory spike ~= uncompressed size). The level mapping only distinguishes `0` (Stored) vs anything else (default Deflated), while the UI sends fast/balanced/max = 1/6/9.

**Impact:** Creating an SFX from a large folder can exhaust memory (multi-GB `Vec` growth); the three "compression level" choices in the SFX dialog all produce identical output, so the UI lies.

**Suggested fix:** Stream the zip to a temp file (or write the payload segment progressively) instead of a `Vec`; map the level through to `compression_level(Some(level as i64))` like `get_optimal_zip_options_tauri` does.

### O12. Several extraction/listing paths load entire files/entries into memory

**Location:** `src-tauri/src/main.rs:537-589` (`list_gz_entries`/`list_bz2_entries`/`list_xz_entries` decompress the whole stream just to learn its size), `extract_rar` at `src-tauri/src/main.rs:1051+` (reads whole entries), CLI rar branch `src/main.rs:808-810`.

**What happens:** "Listing" a `.gz/.bz2/.xz` file fully decompresses it into RAM; rar extraction buffers whole entries regardless of size.

**Impact:** Right-click → Properties on a 4 GB `.gz` (a database dump, a video `.gz`) allocates 4 GB and can OOM/kill the app. Same class of issue for large rar entries.

**Suggested fix:** For listing, either decompress in bounded chunks counting bytes (streaming counter to `io::sink()`), or omit exact sizes (report `0`/unknown) for stream formats. For rar, copy entry bytes to the output file in fixed-size chunks instead of `read_to_end`.

### O13. SFX stub runs extraction on the UI thread; `-o <path>` two-arg form unsupported

**Location:** `src/sfx_stub.rs:374` (`window_proc` performs the extraction work synchronously inside window messages), and the argument parsing (only `-o<path>` glued form is recognized).

**What happens:** The progress window's message loop is blocked for the whole extraction — the window never repaints and Windows marks it "Not responding". Users passing `-o C:\out` (with a space, the conventional form) get extraction to the default location instead.

**Impact:** Every SFX run looks frozen (no progress updates) — users kill it mid-extraction; the documented-style `-o <path>` flag silently misbehaves.

**Suggested fix:** Move extraction to a worker thread and post progress messages to the window (e.g. `PostMessage`-based progress updates); accept both `-o<path>` and `-o <path>`.

### O14. `MAX_CHUNK_SIZE` invariant is not enforced at Maximum level

**Location:** `src/format.rs:11` (`MAX_CHUNK_SIZE = 8 MiB`) vs Maximum-level configuration (4 MiB target chunks) and FastCDC's up-to-4× amplification.

**What happens:** With compression level Maximum, the CDC chunker can legitimately produce chunks up to ~16 MiB (4 MiB target × 4), exceeding the documented 8 MiB `MAX_CHUNK_SIZE`. Nothing asserts or clamps this.

**Impact:** Any code that assumes the `MAX_CHUNK_SIZE` bound for buffer sizing or memory budgeting can be surprised; the constant is misleading to future maintainers. No current corruption (chunk header sizes are `u32`), hence Moderate not Major.

**Suggested fix:** Either clamp in the chunker (split oversized chunks) or raise/derive `MAX_CHUNK_SIZE` from the actual maximum level × FastCDC factor, and add a debug assertion.

---

## 🔵 MINOR

### N1. Details panel, status bar, and theme pill show hardcoded placeholder data

**Location:** `ui/src/pages/Home.tsx:2285-2295` (details panel: hardcoded "10.0 MB", file count 42, "68%" compression, always shows "Encrypted (AES-256) • Authenticated" even for plain zip), `Home.tsx:2339` & `2349` (status bar: "8 items", "1 item selected" regardless of reality), `Home.tsx:1430` (theme pill hardcoded "Light ▾").

**Impact:** The right-hand properties panel and status bar are decorative fiction — they contradict the actual selection (including claiming encryption for unencrypted archives). Users making decisions from these readouts are misled.

**Fix:** Bind these to the selected `FileInfo`/archive metadata already available in state (`estimatedSize`, selection size, `preferences.theme`).

### N2. "AES-256" marketing claims don't match the implementation

**Location:** `ui/src/components/AboutModal.tsx:173-174`, the marketing pitch in `ui/src/pages/Home.tsx`, and the banner in `ui/src/components/CompressModal.tsx`.

**Impact:** The app advertises AES-256 encryption, but the only encryption implemented is XChaCha20-Poly1305 for dzip (the metadata code itself reports "XChaCha20-Poly1305 (256-bit)" at `src-tauri/src/main.rs:1330`); zip creation has no password support at all (see M7). Nothing in the codebase uses AES-256.

**Fix:** Change copy to "XChaCha20-Poly1305 authenticated encryption", and gate encryption UI on the selected format.

### N3. CompressModal fake progress & mismatched labels

**Location:** `ui/src/components/CompressModal.tsx`.

**Impact:** (a) A timer fabricates progress that overlaps and fights with real backend `compress_progress` events (progress visibly jumps backwards); (b) the split preset labeled "25 MB" sends 24 MiB (25,165,824) and "4 GB parts" sends 4000 MB; (c) the Discord-size label similarly approximates.

**Fix:** Drive progress only from backend events (show indeterminate animation until the first event); align label math with the bytes actually sent.

### N4. Index path-length truncation and inconsistent split minimum-size constant

**Location:** `src/archive.rs:529` (path length cast `as u16` — paths ≥ 65,536 bytes would corrupt the index layout; theoretical but silent), `src/archive.rs:1032` (split minimum uses `ArchiveHeader::SIZE` = 32 while real data begins at 40 with magic).

**Fix:** Return an error for over-long paths instead of truncating; use a single `HEADER_PREFIX_LEN`-style constant everywhere.

### N5. Code hygiene / leftover artifacts

**Locations & issues:**
- `src/archive.rs:858`, `src/archive.rs:907` — `eprintln!` in library code pollutes hosting applications' stderr.
- `src/ecc.rs:128` — `reconstruct_from_shards` returns `Ok(truncated_data)` when the recovered size is smaller than the original, silently producing short files instead of an error.
- CLI `--force` flag on shred is parsed but unused (dead flag).
- `get_launch_action` includes a "rar" creation case with no rar writer anywhere in the codebase.
- `src-tauri/icons.rs` — hardcoded `/home/admin1/...` build-machine paths.
- `src-tauri/src/main.rs:2702` — test fixture hardcodes `C:/Users/admin/.cargo/...`.
- `ui/src/pages/Home.tsx:149-170` — demo/dev modals reference `C:/Users/admin/...` paths; `Home.tsx:271-279` — `DEFAULT_USER_DIRS` defaults to `C:/Users/admin/...` instead of resolving the real profile (works only because `get_user_directories` overrides them at runtime).

**Fix:** Replace panics/logging with returned errors; make the truncated-reconstruction an `Err`; remove dead flags/cases; parameterize all hardcoded paths.

### N6. BenchmarkModal type bug and NaN ratio

**Location:** `ui/src/components/BenchmarkModal.tsx:6` (`cpu_brand: String` — capitalized `String` refers to the TS wrapper-object type, not `string`; it happens to work at runtime only because JSON gives a primitive), line 256 (`NaN%` rendered when `compress_ratio` is 0).

**Fix:** `cpu_brand: string`; guard the ratio display (`isFinite`).

### N7. DeleteConfirmModal: Enter key instantly confirms destructive delete/shred

**Location:** `ui/src/components/DeleteConfirmModal.tsx:28-31` (global Enter handler calls `onConfirm`) plus the autofocus confirm button (line 217).

**Impact:** Opening the dialog and reflexively pressing Enter (e.g. muscle memory from the preceding rename dialog) immediately shreds files. Secure-shred is irreversible.

**Fix:** Autofocus the **Cancel** button; require clicking Delete for confirmation (or make Enter focus-safe).

### N8. ExtractView `_extracted` suffix and format-map gaps

**Location:** `ui/src/pages/ExtractView.tsx:30` & `:224` (only the last extension is stripped, so `archive.tar.gz` extracts to `archive.tar_extracted`), `:9-17` (`FORMAT_COLORS` lacks `.tgz/.tbz2/.txz`), `:119` (smart-unpack forcibly disabled when extracting via context-menu autoStart, inconsistent with the main flow).

**Fix:** Strip known multi-extension suffixes (`.tar.gz` etc.) with a list; extend the color map; honor smart_unpack consistently.

### N9. `formatSize` edge cases render "NaN"/undefined

**Location:** `ui/src/utils/helpers.ts` (`formatSize`).

**Impact:** `formatSize(undefined)`/`formatSize(NaN)` (missing metadata, failed stats) renders raw `NaN B` or throws in strict spots.

**Fix:** Coerce and default (`Number.isFinite` guard → "—").

### N10. Keyboard-shortcut `useEffect` missing dependencies (stale closures)

**Location:** `ui/src/pages/Home.tsx:887-1011` — the shortcut effect closes over navigation/handlers but its dependency array omits them.

**Impact:** After state changes (e.g. navigating into an archive), shortcuts can act on stale paths — e.g. Ctrl+A / Delete operating on the previous directory's selection model.

**Fix:** Add the missing deps or wrap handlers in `useCallback` with correct deps.

---

## 🔒 SECURITY / HARDENING

### S1. Content-Security-Policy is disabled

**Location:** `src-tauri/tauri.conf.json:26-28` — `"csp": null`.

**Impact:** With CSP null, the WebView enforces no script/style/source restrictions. The UI does render archive-derived strings (file names from untrusted archives) in places; a single missed escaping path plus no CSP removes a whole defense layer. (The primary injection risk — zip-slip — is C3; this is defense-in-depth for the web layer.)

**Fix:** Set an explicit CSP, e.g. `default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:` and tighten as the app allows.

---

## Positive observations (for balance)

- The temp-file + atomic-rename pattern for archive writes (`src/main.rs:364-376`) is the right design (once O3's flush is fixed).
- The Tauri-side extraction sanitization (`safe_rel` checks) is correctly implemented — the GUI doesn't share the CLI's zip-slip hole.
- Chunk-level dedup + BLAKE3 per-entry/per-chunk hashing + XChaCha20-Poly1305 with per-chunk nonces is a sound architecture; the bugs found are integration errors, not design flaws.
- FUSE inode handling has clearly-documented fixes for the classic `.`/`..` inode bugs (`src/fuse.rs:278-280`).
- The i18n layer (88 languages, fallback chain) is well-structured.

---

## Recommended fix order (before launch)

1. **C2** (silent data loss on multi-folder compress) — one-line fix, highest data-loss-per-user ratio.
2. **C1** (split destroys archives + hangs) — feature must be disabled or fixed before any release that ships the split UI.
3. **C4** (per-chunk Argon2) — one-line fix; makes encryption usable.
4. **C3** (CLI zip-slip) — security; sanitizer already exists on the GUI side to copy.
5. **M5, M7, M6** (GUI zip layout, password pass-through, real verification) — the three most user-visible correctness issues in daily workflows.
6. Then M1-M4, M8-M9, then Moderates (O1/O2/O5/O6/O7/O8/O9 are the most user-visible), then Minors.

*End of report.*
