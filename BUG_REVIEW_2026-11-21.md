# DodaZIP — Full Source Code Bug Review (2026-11-21)

## Scope and method

Every source file in the repository was read line by line in five independent passes:

| Pass | Files |
|---|---|
| Core library | `src/format.rs`, `src/crypto.rs`, `src/ecc.rs`, `src/chunk.rs`, `src/lib.rs`, `src/fuse.rs`, `src/archive.rs` |
| CLI / SFX | `src/main.rs`, `src/sfx_stub.rs` |
| Tauri backend | `src-tauri/src/main.rs` (all 3118 lines), `src-tauri/build.rs`, `src-tauri/icons.rs`, `src-tauri/tauri.conf.json`, manifests and generated capability schema |
| UI | `ui/src/pages/*.tsx`, `ui/src/components/*.tsx`, `ui/src/utils/*.ts`, `ui/src/App.tsx`, `ui/src/index.css`, `ui/viteFsPlugin.ts`, `ui/package.json` |
| Build / release / docs | `scripts/*.ps1`, `scripts/*.py`, `scripts/*.reg`, `scripts/*.nsi`, `scripts/cloudflare-r2/*`, both update manifests, `website/index.html`, `Cargo.toml`, `.cargo/config.toml`, `README.md`, distribution docs |

Validation performed:

- `cargo check --workspace --all-targets --offline` → **exit 0, no warnings or errors**.
- `tsc --noEmit -p ui/tsconfig.json` → **no errors**.
- Cross-checked every UI `invoke`/`safeInvoke` name against Tauri's `generate_handler!` list (`src-tauri/src/main.rs:2923–2951`).
- Cross-checked dependency behaviour against installed crate sources where a claim depended on it (notably `xz2 0.1.7`, `tauri 2.11.2`, `sevenz-rust 0.6.1`).

**No source file was modified.** Per the request, “fix bugs” is interpreted as *document* the bugs with suggested fixes; this file is the only artifact created in the project tree.

Severity scale: **Critical** = exploitable / data-losing in normal use; **High** = major correctness, security, or advertised-feature failure; **Medium** = user-visible defect or resource risk; **Low** = edge case, cosmetic, or dead code.

**Totals after de-duplication:** 2 Critical, 15 High, 45 Medium, 51 Low — 113 unique findings, plus 4 cross-cutting items listed once with pointers.

---

# 0. Cross-cutting findings (shared by multiple subsystems)

## X-1 — Critical — No Tauri capabilities defined: all WebView event listeners are denied

**Files:** `src-tauri/tauri.conf.json:26–29`; `src-tauri/gen/schemas/capabilities.json:1` (contains exactly `{}`); no `src-tauri/capabilities/` directory exists.

**Evidence:** The `app.security` block contains only `csp`; there is no `capabilities` field and no capability file. Tauri 2 enforces ACLs for plugin commands unconditionally (`tauri-2.11.2/src/webview/mod.rs:1823`); `@tauri-apps/api/event` calls `plugin:event|listen` (`ui/node_modules/@tauri-apps/api/event.js:76`).

**Impact:** Every `safeListen()` call — `ui/src/components/CompressModal.tsx:86` and `ui/src/pages/ExtractView.tsx:42` — is rejected at runtime with “event not allowed”. The backend still emits `compress_progress` / `extract_progress`, but nothing receives them: progress bars and stages never update. Any direct plugin invoke from the UI (dialog/shell/fs fallbacks) is also denied. This affects the two core workflows of the app.

**Suggested fix:** Add `src-tauri/capabilities/default.json` with at least `core:default` (or explicitly `core:event:allow-listen`) scoped to window `"main"`, and reference it from `tauri.conf.json` if needed.

## X-2 — High — CSP blocks all HTTPS: update checker cannot work in packaged app

**Files:** `src-tauri/tauri.conf.json:27`; `ui/src/utils/updateChecker.ts:2–3, 56, 101`.

**Evidence:** `connect-src 'self' ipc: http://ipc.localhost tauri:;` while the checker fetches `https://updates.dodatech.com/...` and `https://api.github.com/...`. `img-src` likewise omits `https:`.

**Impact:** Both the primary R2 manifest and the GitHub fallback are blocked by the WebView CSP; update checks always land in the catch path and report a connection error even when the servers are healthy.

**Suggested fix:** Add the exact origins to `connect-src` (e.g. `https://updates.dodatech.com https://api.github.com`), add `https:` to `img-src` if remote artwork is used, or move network checks into a Rust/Tauri command using `tauri-plugin-http`.

## X-3 — High — `.cargo/config.toml` hardcodes one developer machine and drive

**File:** `.cargo/config.toml:2–3`.

**Evidence:**
```toml
target-dir = "D:/temp/dodazip/cargo-target"
rustflags = ["-L", "C:/Users/admin/scoop/apps/gcc/current/x86_64-w64-mingw32/lib"]
```

**Impact:** On any other Windows machine without `D:\temp` or `C:\Users\admin\scoop\...`, builds fail or use a nonexistent library path; on Linux/macOS CI the paths are invalid. It also contradicts `README.md:170` (which says binaries appear in `target/release/`) and breaks the NSIS script's artifact lookup (see B-4).

**Suggested fix:** Remove the file from version control or replace with relative defaults (`target-dir = "target"`); keep machine-specific overrides in an untracked local config or CI variables.

## X-4 — Medium — `start_drag` UI command is not registered in the backend

**Files:** `ui/src/utils/tauriBridge.ts:416–424`; `src-tauri/src/main.rs:2923–2951`.

**Evidence:** `safeStartDrag` invokes `tauriInvoke('start_drag', { paths, icon: iconPath || '' })`, but no `start_drag` function exists in `main.rs` and it is absent from `generate_handler!`. The error is caught and only logged (`console.info('… waiting for backend handler:', e)`).

**Impact:** Native drag-out from the file list never works; the UI presents the failure as a pending feature rather than a missing implementation.

**Suggested fix:** Implement and register a `start_drag` command, or remove the dead call and document the HTML5 `dataTransfer` path as the only drag mechanism.

---

# A. Core Rust library (`src/*.rs`)

## A-1 — High / Security — Unbounded allocations from attacker-controlled archive fields (OOM / abort)

**Files:** `src/archive.rs:733, 1026, 976, 1238–1245, 1544, 1561–1563`.

**Evidence:** Sizes taken directly from archive headers/index/parity blobs are passed to allocation without any bound or file-length check:
- `:733` `let encrypted_len = (index_end - current_pos) as usize; let mut encrypted_index = vec![0u8; encrypted_len];`
- `:1026` `vec![0u8; header.compressed_size as usize]`
- `:976` `Vec::with_capacity(entry.file_size as usize)`
- `:1238–1245` `shard_size` → `vec![0u8; shard_size]`
- `:1544` `Vec::with_capacity(entry_count)`
- `:1561–1563` `Vec::with_capacity(chunk_refs_count)`

**Impact:** A malformed archive can request multi-gigabyte allocations and abort the process with an allocation failure. Reachable from open/list/verify/repair paths on untrusted files.

**Suggested fix:** Validate every size against the actual file length and a sane maximum before allocating; stream large fields instead of materialising them.

## A-2 — High / Security — Decompression bombs: `original_size` ignored for Zstd and LZMA2

**Files:** `src/chunk.rs:42–55`; callers `src/archive.rs:1047–1051, 1077–1081, 1192–1196`.

**Evidence:** `Codec::Zstd` uses `zstd::decode_all(data)` and `Codec::Lzma2` uses `read_to_end` without passing or checking `original_size`; only LZ4 uses it. The archive layer passes `original_size` but it is ignored for those two codecs.

**Impact:** A crafted chunk can expand to many gigabytes in memory before the BLAKE3 check, freezing or OOM-killing the process.

**Suggested fix:** Use bounded decoders (`zstd::stream::read::Decoder` with a limit; bounded LZMA2 reader), abort when output exceeds `original_size`, and reject a final length that differs from it.

## A-3 — High — Extraction ignores file write errors; reports success on disk-full

**File:** `src/archive.rs:875–880`.

**Evidence:** `let _ = file.write_all(&chunk_data);` discards the `io::Result`; there is no `flush()`/`sync_all()`. The code proceeds to the hash check and may count the file in `succeeded`.

**Impact:** Partial or failed writes are reported as successful extraction; data loss with no warning on full disks, permission errors, or failing media.

**Suggested fix:** Propagate write errors into `file_err` and add affected files to `damaged_files`; flush and sync before marking success.

## A-4 — High — `repair_and_rebuild` silently drops encryption and changes format settings

**File:** `src/archive.rs:936–966`.

**Evidence:** The method builds a fresh `ArchiveBuilder::new()` with no password, codec, level, chunk size, or dedup settings, and hardcodes `EccLevel::Medium` when `self.has_ecc`. Recovered data is written unencrypted.

**Impact:** Repairing an encrypted ECC archive produces a plain archive with different settings. The user reasonably expects protection to be preserved; confidential data can be left in plaintext.

**Suggested fix:** Carry the original format settings and password into the new builder, or reconstruct chunks in place so metadata is retained.

## A-5 — High — `join_volumes` never verifies magic despite its comment; silently accepts gaps

**File:** `src/archive.rs:1398–1407` (whole function `:1353–1410`).

**Evidence:** It reads 8 bytes only to check `n >= 8`; it never compares them to `MAGIC_BYTES`. It stops at the first missing volume, and the final `fs::rename` can fail if the output already exists.

**Impact:** Joining an incomplete or unrelated volume set produces a truncated/corrupt archive that is presented as valid; a gap in the middle yields silent data loss.

**Suggested fix:** Compare magic on every volume, require a contiguous sequence, validate header/index/chunk-table consistency before rename, and handle existing-output collision explicitly.

## A-6 — Medium — Panic on attacker-controlled `mtime`

**Files:** `src/archive.rs:909`; `src/fuse.rs:18–20`.

**Evidence:** `UNIX_EPOCH + Duration::from_nanos(entry.mtime)` and `secs_to_system_time` on `entry.mtime / 1e9` can overflow `SystemTime` for huge values.

**Impact:** Opening an archive with a crafted timestamp panics the extraction/mount path.

**Suggested fix:** Use `checked_add` and clamp to a safe range (or fall back to `UNIX_EPOCH`) on overflow.

## A-7 — Medium — `secure_delete` ignores final rename/unlink failures and truncates before overwrite

**File:** `src/archive.rs:1444–1445` (function `:1415–1461`).

**Evidence:** `fs::rename(...).ok(); fs::remove_file(...).ok();` — both errors are swallowed while the function returns `Ok(())`. `overwrite_file` uses `File::create` (truncate) rather than opening the existing file in place. `path.parent().unwrap()` is also panic-prone.

**Impact:** The original file can remain intact after the “shred” is reported successful; read-only files may fail on Windows.

**Suggested fix:** Return errors (or retry) and verify the path no longer exists; open the existing file with write access instead of truncating; handle parentless paths without `unwrap`.

## A-8 — Medium — Decryption key is kept in a plain `[u8; 32]` field

**File:** `src/archive.rs:697, 715`.

**Evidence:** `key: Option<[u8; KEY_LEN]>` is not zeroized, unlike the derived key in `build()`.

**Impact:** Key material can remain in heap memory after the reader is dropped and may appear in core dumps or memory disclosure.

**Suggested fix:** Store `Option<Zeroizing<[u8; KEY_LEN]>>`.

## A-9 — Medium — FUSE fully decompresses a whole file on cache miss; caches only one inode

**File:** `src/fuse.rs:314–399` (cache logic `:342–389`).

**Evidence:** A single-entry `decompressed_cache` keyed by inode forces a full `ArchiveReader::new` + `read_file_by_index` on any interleaved access to a second file; large files are fully materialised in memory.

**Impact:** Reading a large file through the mount can exhaust memory; alternating two files makes every read re-parse and re-decompress the entire file.

**Suggested fix:** Implement range-based reads via the chunk table and a bounded LRU cache.

## A-10 — Medium — FUSE access control ignored

**File:** `src/fuse.rs:401–408`.

**Evidence:** The `access` callback ignores the requested `mask` and unconditionally returns success.

**Impact:** Incorrect permission semantics; executability/read-only checks by callers are not honoured.

**Suggested fix:** Evaluate the mask against the inode's mode and return `ENOACCES`/`EPERM` appropriately.

## A-11 — Medium — FUSE `statfs` returns all zeros

**File:** `src/fuse.rs:410–412`.

**Evidence:** Every field of the returned statvfs is zero.

**Impact:** Tools that pre-allocate or display free space misbehave (division by zero, misleading capacity).

**Suggested fix:** Populate block size, block counts, and available space from the underlying filesystem or archive size.

## A-12 — Medium — FUSE tree built from unvalidated archive paths

**File:** `src/fuse.rs:73–217`.

**Evidence:** Entry names from the archive are inserted into the mount tree without the `sanitize_relative_path` validation applied elsewhere.

**Impact:** Crafted entries such as `../` or absolute paths can escape the intended directory view or create confusing/duplicated nodes.

**Suggested fix:** Reuse the library's path sanitizer for all FUSE node creation and reject invalid entries.

## A-13 — Low — `MAX_CHUNK_SIZE` invariant is unenforced

**Files:** `src/format.rs:11`; `src/archive.rs:117–121`; `src/chunk.rs:162`.

**Evidence:** The declared 8 MiB maximum is not checked when building chunks; Maximum/FastCDC profiles can produce chunks larger than the constant.

**Impact:** Format invariant violation; readers or other implementations relying on the documented bound can misbehave.

**Suggested fix:** Clamp chunk sizes at creation and validate at read time.

## A-14 — Low — `ChunkedReader::buffer` is dead; a fresh `Vec` is allocated per chunk

**File:** `src/chunk.rs:94–121`.

**Evidence:** The `buffer` field is never used; `next_chunk()` allocates `vec![0u8; chunk_size]` on each call.

**Impact:** Unnecessary allocation churn when streaming many chunks.

**Suggested fix:** Reuse `self.buffer` via `resize()`.

## A-15 — Low — `benchmark_compression` divides by zero for empty input

**File:** `src/archive.rs:1520–1521` (CLI entry `src/main.rs:1015–1020`).

**Evidence:** `ratio = data.len() / compressed.len()` and `space_saving` yield `inf`/`NaN` for empty data; the CLI permits `bench --file <empty>`.

**Suggested fix:** Guard zero lengths and report defined values.

## A-16 — Low — ECC `create_parity_shards` returns empty shards for empty data

**File:** `src/ecc.rs:113–126`.

**Evidence:** No special case for empty input; the function returns a vector of empty shards.

**Impact:** Downstream code may treat an archive as protected when no parity data exists.

**Suggested fix:** Return an explicit error or a clearly-defined empty-shard representation and handle it at call sites.

---

# B. CLI and SFX stub (`src/main.rs`, `src/sfx_stub.rs`)

## B-1 — Medium — CLI ignores `--password` / `--ecc` for non-dzip output

**File:** `src/main.rs:298–301`.

**Evidence:** For any non-dzip extension, `compress_command` calls `compress_foreign(output, fmt, inputs)` without password or ECC parameters, while the CLI accepts `--password` and `--ecc`.

**Impact:** `zip`/`7z`/`tar` outputs are silently created unencrypted and without parity although the user requested protection.

**Suggested fix:** Reject unsupported option/format combinations with a clear error.

## B-2 — Medium — CLI `list` ignores password for 7z

**File:** `src/main.rs:969–973`.

**Evidence:** `SevenZReader::open(archive, Password::empty())` despite `list_command` accepting a password. (Extraction at `:795–800` was already fixed to use it.)

**Impact:** Password-protected 7z archives cannot be listed from the CLI.

**Suggested fix:** Thread the password through to `SevenZReader::open`.

## B-3 — Medium — `split_archive_into_volumes` can fail on Windows and ignores removal errors

**File:** `src/archive.rs:1342–1347`.

**Evidence:** `fs::rename(temp_p, final_p)?` fails when source and destination are on different volumes; `let _ = fs::remove_file(archive_path);` swallows removal failure.

**Impact:** Split can fail after writing all volumes, or leave both the original and volumes behind with a success status.

**Suggested fix:** Use copy+remove fallback for cross-volume renames and propagate removal errors.

## B-4 — Medium — NSIS installer cannot be produced from a clean checkout (see also X-3)

**Files:** `scripts/installer.nsi:45, 199–201`; `README.md:166–170`; `.cargo/config.toml:2`.

**Evidence:** The installer writes to `..\dist\...` but no step creates `dist/`; it packages binaries from `..\target\release\...` while Cargo emits to `D:/temp/dodazip/cargo-target`.

**Impact:** `makensis` fails on a clean checkout; even with `dist/` created manually, the `File` commands cannot find the binaries. The documented build workflow is not reproducible.

**Suggested fix:** Create `dist/` in the build script and derive artifact paths from `CARGO_TARGET_DIR`/`cargo metadata`, or remove the custom `target-dir`.

## B-5 — Low — CLI shred `--force` is parsed but unused

**Files:** `src/main.rs:106–115, 249–251, 1101`.

**Evidence:** `shred_command(_force, ...)` ignores the flag entirely.

**Suggested fix:** Implement the flag's semantics or remove the option.

## B-6 — Low — SFX extraction runs on the UI thread

**File:** `src/sfx_stub.rs:374–482`.

**Evidence:** The whole extraction runs synchronously inside the `WM_COMMAND` handler; no worker thread or progress messages.

**Impact:** The progress window cannot repaint and shows “Not responding” during extraction.

**Suggested fix:** Move extraction to a worker thread and post progress updates to the window.

## B-7 — Low — SFX stub does not support `-o <path>` (two-argument form)

**File:** `src/sfx_stub.rs:723–735`.

**Evidence:** Only `-o<path>` and `-o=<path>` are recognised.

**Impact:** The conventional spaced form is ignored and the default destination is used instead.

**Suggested fix:** Accept both forms.

## B-8 — Low — SFX stub has dead `payload_len` and ignores `WM_COMMAND` notification code

**Files:** `src/sfx_stub.rs:82, 126, 382`.

**Evidence:** `SfxPayloadInfo.payload_len` is computed but never used; the handler checks only `wparam & 0xFFFF` and ignores the HIWORD notification code, so any `WM_COMMAND` with that control ID can trigger extraction.

**Suggested fix:** Remove the dead field and require `HIWORD(wparam) == BN_CLICKED`.

## B-9 — Low — `join_volumes` leaves a temp file behind on read error

**File:** `src/archive.rs:1386–1389`.

**Evidence:** A read error aborts with `?` without removing the partially written temp file.

**Suggested fix:** Use an RAII guard that deletes the temp file on any error.

---

# C. Tauri backend (`src-tauri/src/main.rs`, config)

## C-1 — Critical / Security — `open_in_browser` passes user-controlled URL to `cmd /c start` (command injection)

**File:** `src-tauri/src/main.rs:2356–2367`.

**Evidence:**
```rust
std::process::Command::new("cmd")
    .args(&["/c", "start", "", &url])
    .creation_flags(CREATE_NO_WINDOW)
    .spawn()
```
Rust's Windows `Command` does not escape `&`, `|`, `<`, `>`; `cmd` parses them as separators/redirections.

**Impact:** Any renderer capable of invoking the command (XSS, malicious IPC payload) can execute arbitrary programs — e.g. `url = "https://x & calc.exe"` launches `calc.exe`; `url = "calc.exe"` is executed directly by `start`.

**Suggested fix:** Use `tauri-plugin-shell`'s `open` / `AppHandle::shell().open(url)`, or strictly validate that `url` is a syntactically valid `http:`/`https:` URL and never pass it through `cmd`.

## C-2 — High / Security — `convert_archive` silently discards the source password

**File:** `src-tauri/src/main.rs:1813, 1824–1831`.

**Evidence:** Extraction uses `ExtractionOptions { password, smart_unpack: Some(false) }`, but the new archive is built with `CompressionOptions { …, password: None, … }`.

**Impact:** Converting an encrypted `.dzip`/ZIP/7z to another format produces a completely unencrypted archive — including when the destination is `.dzip`. Confidential data is written in plaintext with no warning.

**Suggested fix:** Pass the password through for formats that support encryption, or refuse to convert encrypted sources to unencrypted targets without explicit confirmation.

## C-3 — High / Security — Password ignored for ZIP/7z output despite UI offering it

**Files:** `src-tauri/src/main.rs:1455–1465, 365–395, 397–418`; `ui/src/components/CompressModal.tsx:491–522`.

**Evidence:** `compress_files` passes `options` only to `compress_dzip`; `compress_zip`/`compress_sevenz` take no password. The UI renders a “Password Encryption” toggle for non-dzip formats and sends `options.password`.

**Impact:** Users enabling a password on `.zip`/`.7z` get an unencrypted archive. The 7z backend has an AES-capable API that is not used.

**Suggested fix:** Wire password into ZIP (ZipCrypto/AES) and 7z (`Password`/encryption), or disable the toggle for unsupported formats.

## C-4 — High — Compression cancellation only works for `.dzip`

**Files:** `src-tauri/src/main.rs:17–33, 420–422, 451, 491, 502, 1455–1466`; UI `ui/src/components/CompressModal.tsx:101–109`.

**Evidence:** `cancel_compression()` only sets `CANCEL_COMPRESSION`; `compress_dzip` checks it, but `zip`/`7z`/`tar*`/`gz`/`bz2`/`xz` dispatch to synchronous helpers that never read the flag. The UI shows a cancel button for all formats.

**Impact:** Cancelling a ZIP/7z/TAR compression shows “Cancelling…” but the operation runs to completion and reports success.

**Suggested fix:** Propagate an `Arc<AtomicBool>` into all helpers and check it in their loops, or disable cancel for formats that cannot be interrupted and explain why.

## C-5 — High — Splitting deletes the original but UI reports the original path as output

**Files:** `src-tauri/src/main.rs:1467–1475`; `src/archive.rs:1347`; `ui/src/components/CompressModal.tsx:197–202`.

**Evidence:** `compress_files` calls `split_archive_into_volumes`, which ends with `let _ = fs::remove_file(archive_path);`, while the UI calls `onSuccess(outputPath)` with that deleted path.

**Impact:** The success/open action points to a nonexistent file; users believe the archive was lost.

**Suggested fix:** Return the generated volume paths from `compress_files` and point the UI at the first volume, or make splitting non-destructive.

## C-6 — High — SFX archives mark every file executable on Unix

**File:** `src-tauri/src/main.rs:2839–2841` (applied at `:2858, 2865, 2876`).

**Evidence:** `.unix_permissions(0o755)` is applied to every `start_file`/`add_directory`.

**Impact:** All extracted files become world-executable regardless of original mode, including `.txt`, `.pdf`, `.docx` — unnecessary attack-surface broadening.

**Suggested fix:** Preserve source permissions via `PermissionsExt::mode()` or omit `unix_permissions`.

## C-7 — Medium — Global cancellation flag is reset by every new compression (race)

**File:** `src-tauri/src/main.rs:17–21, 30–32, 421–422`.

**Evidence:** One `OnceLock<Arc<AtomicBool>>` is shared by all operations; `compress_dzip` stores `false` at start.

**Impact:** A second compression makes the first uncancellable; a cancel intended for one operation can cancel another; cancelling before start is silently undone.

**Suggested fix:** Use a per-operation flag in managed state keyed by an operation ID.

## C-8 — Medium — `compress_dzip` and `repair_archive` never flush their `BufWriter`

**File:** `src-tauri/src/main.rs:499–506, 1421–1426`.

**Evidence:** Success is returned while the `BufWriter` is merely dropped; implicit flush errors are ignored.

**Impact:** On disk-full or write errors surfacing during final flush, the archive/repaired file is truncated but the command reports success.

**Suggested fix:** Call `flush()?` or `into_inner()` + flush, and delete partial output on failure.

## C-9 — Medium — SFX compression level is effectively ignored

**Files:** `src-tauri/src/main.rs:2833–2837`; `ui/src/components/SfxModal.tsx:97`.

**Evidence:** `0 => Stored`, `1..=3 => Deflated`, `_ => Deflated`. The UI sends 1, 6, 9 — all map to `Deflated` with default settings.

**Impact:** “Fast”, “Balanced”, and “Max” produce identical archives.

**Suggested fix:** Use `SimpleFileOptions::compression_level(Some(n))`.

## C-10 — Medium — SFX creation buffers the entire ZIP payload in memory

**File:** `src-tauri/src/main.rs:2826–2832, 2884–2893`.

**Evidence:** `let mut zip_buf = Vec::new();` with `ZipWriter::new(Cursor::new(&mut zip_buf))`, then `out_file.write_all(&zip_buf)`.

**Impact:** Creating an SFX from a multi-gigabyte folder needs as much RAM as the archive; OOM risk.

**Suggested fix:** Stream the ZIP directly into the output file after writing the stub, patching offsets by seeking if needed.

## C-11 — Medium — Decompression-bomb / OOM in single-stream listing helpers

**File:** `src-tauri/src/main.rs:619–631, 645–652, 668–675`.

**Evidence:** `decoder.read_to_end(&mut data)` fully expands `.gz`/`.bz2`/`.xz` just to compute a size for `list_archive`/`verify_archive`.

**Impact:** Listing a 1 MB gzip of zeros (~1 GB expanded) freezes or crashes the app with an untrusted file.

**Suggested fix:** Do not decompress to compute size; report unknown/zero or stream with a hard cap.

## C-12 — Medium — `extract_rar` loads each archived file fully into memory

**File:** `src-tauri/src/main.rs:1249–1261`.

**Evidence:** `let (data, next) = header.read()?; std::fs::write(&out_path, &data)?;`

**Impact:** A RAR containing one large file can exhaust memory, unlike the streaming ZIP/7z paths.

**Suggested fix:** Use a streaming reader or cap file size with a clear error.

## C-13 — Medium — `extract_dmg` ignores partition extraction errors

**File:** `src-tauri/src/main.rs:919–938` (specifically `:936`).

**Evidence:** `let _ = archive.extract_partition_to(p.id, &mut file);` discards the error.

**Impact:** Failed extraction leaves empty/partial `.img` files but the command reports success.

**Suggested fix:** Propagate the error with `map_err`.

## C-14 — Medium — `get_archive_metadata` opens encrypted 7z with an empty password

**File:** `src-tauri/src/main.rs:1731–1733`.

**Evidence:** `SevenZReader::open(&path, Password::empty())` while the command's `password` argument is available and unused in this branch.

**Impact:** Metadata for password-protected 7z archives always fails, though dzip and ZIP paths handle passwords.

**Suggested fix:** Build `Password` from `password.as_deref()` as `list_sevenz_entries` does (`:548–551`).

## C-15 — Medium — `get_archive_metadata` reports misleading health/encryption values

**Files:** `src-tauri/src/main.rs:1659–1662, 1674–1685, 1725–1728, 1750–1756, 1759–1783`.

**Evidence:** `authenticated: true` and `is_healthy: Some(true)` are hardcoded for any dzip that merely opens; `file_count: header.chunk_count` in the fallback; other branches hardcode health; the `_` branch uses `list_archive(...).unwrap_or_default()` and still returns healthy.

**Impact:** UI shows “healthy” for corrupt or wrong-password archives — actively misleading in a security-focused product.

**Suggested fix:** Run real integrity checks, set `is_healthy: None` when unknown, and never map a listing failure to a healthy result.

## C-16 — Medium — `repair_archive` leaves a partial repaired file behind on failure

**File:** `src-tauri/src/main.rs:1421–1426`.

**Evidence:** `File::create(&rep_clone)` is called before `repair_and_rebuild`, which can fail via `?`.

**Impact:** Empty/partial `*._repaired.dzip` files accumulate and can be mistaken for valid results.

**Suggested fix:** Write to a temp file and rename on success; delete on any error (combine with C-8).

## C-17 — Medium — `set_file_associations` accepts unvalidated extension strings for registry writes/deletes

**File:** `src-tauri/src/main.rs:2448–2613` (notably `:2486, 2522, 2600, 2606, 2610`).

**Evidence:** `ext` from the IPC payload is formatted verbatim into registry keys such as `HKCU\Software\Classes\.{}`; no allowlist check.

**Impact:** A compromised renderer can write/delete arbitrary `HKCU\Software\Classes\...` keys and hijack other file types or shell verbs.

**Suggested fix:** Validate `ext` against `SUPPORTED_ASSOCIATIONS` before any registry operation.

## C-18 — Medium — Predictable temp directory in `convert_archive` (race / symlink risk)

**File:** `src-tauri/src/main.rs:1806`.

**Evidence:** `temp_dir().join(format!("dzip_convert_{}", process::id()))`, followed by blind `remove_dir_all` if it exists.

**Impact:** Two concurrent conversions delete each other's files; a pre-created directory/symlink at that path is recursed into with app privileges.

**Suggested fix:** Use a unique random directory per operation (`tempfile::Builder`) and avoid blindly removing pre-existing paths.

## C-19 — Medium — `convert_archive` leaks its temp directory on any error

**File:** `src-tauri/src/main.rs:1814, 1832, 1835`.

**Evidence:** Cleanup is a single `let _ = remove_dir_all(&tmp_dir);` at the end, but both awaited calls can return early with `?`.

**Impact:** Failed conversions leave a full copy of the extracted archive data in the system temp folder.

**Suggested fix:** Use an RAII guard or explicit cleanup on all error paths.

## C-20 — Medium — Blocking compression runs on the Tokio async runtime thread

**Files:** `src-tauri/src/main.rs:420–514, 1455–1466`.

**Evidence:** `compress_files` is `async fn` but calls synchronous helpers, and `compress_dzip` calls `builder.build()` directly. Extraction and repair correctly use `spawn_blocking` (`:1332, :1414`).

**Impact:** CPU/disk-heavy compression blocks an async worker, delaying progress listeners, dialogs, and other IPC.

**Suggested fix:** Move compression work into `spawn_blocking`.

## C-21 — Medium — `convert_archive` health/format mismatch and missing cleanup (summary)

Several of C-14…C-19 combine during a single conversion: wrong password handling, temp_dir race, temp leak, and password drop (C-2). Treat conversion as a high-risk path requiring end-to-end hardening.

## C-22 — Low — `SetErrorMode` process state is never restored

**File:** `src-tauri/src/main.rs:2697`.

**Evidence:** `let _old_err_mode = unsafe { SetErrorMode(0x0001 | 0x8000) };` — old value never passed back.

**Impact:** Global Windows error-mode flags are permanently changed, suppressing critical system dialogs elsewhere.

**Suggested fix:** Restore the previous mode, ideally via an RAII guard.

## C-23 — Low — `icons.rs` is dead, non-portable, and references missing files

**File:** `src-tauri/icons.rs:56–74`.

**Evidence:** Hardcoded path `/home/admin1/projects/dodazip/src-tauri/icons/{}x{}.png`; `include_bytes!("placeholder.icns")` / `("placeholder.ico")` reference files that do not exist; no `mod icons;` in `main.rs`.

**Impact:** Confusing dead code that fails to compile/panic if ever wired in on another machine.

**Suggested fix:** Delete the file or rewrite with `CARGO_MANIFEST_DIR`-relative paths and ship the assets.

## C-24 — Low — Repeated `path.file_name().unwrap()` panic risks

**Files:** `src-tauri/src/main.rs:407, 625, 634, 646, 656, 669, 679, 972, 989, 1007, 1025`.

**Evidence:** Paths such as `/`, `C:\`, or crafted IPC paths have no file name; `compress_zip` already handles this correctly at `:382`.

**Impact:** Malformed paths panic the handler (opaque Tauri error) or abort headless `--extract-here`, leaving partial output.

**Suggested fix:** Use `unwrap_or_default()` / a fallback name consistently.

## C-25 — Low — `close_app` exits twice and skips cleanup

**File:** `src-tauri/src/main.rs:2054–2058`.

**Evidence:** `let _ = app.exit(0); std::process::exit(0);`

**Impact:** `process::exit` bypasses destructors and pending flushes; the first call is redundant.

**Suggested fix:** Call only `app.exit(0)` (plus a graceful-shutdown signal if needed).

## C-26 — Low — `register_windows_association` is dead code: legacy cleanup never runs

**File:** `src-tauri/src/main.rs:2215–2354` (cleanup at `:2265–2273, 2284–2296`).

**Evidence:** `#[allow(dead_code)]` hides that nothing calls the function; the documented legacy-key cleanup never executes.

**Suggested fix:** Call it from `setup()` with an idempotence guard, or delete it and rely solely on `set_file_associations`.

## C-27 — Low — `get_file_associations` lies on non-Windows

**File:** `src-tauri/src/main.rs:2438–2443`.

**Evidence:** `map.insert(ext.to_string(), ext == "dzip" || ext == "zip");` unconditionally.

**Impact:** Settings shows dzip/zip as associated on Linux/macOS when no association exists.

**Suggested fix:** Return `false` on non-Windows or implement real detection.

## C-28 — Low — `get_archive_metadata` dzip fallback mislabels chunk count as file count

**File:** `src-tauri/src/main.rs:1674`.

**Evidence:** `file_count: header.chunk_count as usize` in the wrong-password fallback path.

**Impact:** Encrypted archive details show a meaningless file count.

**Suggested fix:** Report 0/unknown when metadata is unavailable.

## C-29 — Low — `detect_format` defaults unknown extensions to `.dzip`

**Files:** `src-tauri/src/main.rs:39–61` (fallback `:59`), `:63–77`.

**Evidence:** `_ => "dzip"` is used by list/extract/verify/metadata and headless extraction; `.rpm` (advertised at `:159`) and `.zst` are missing.

**Impact:** Typo'd or extensionless files produce confusing decryption/format errors instead of “unsupported format”.

**Suggested fix:** Return an explicit `"unknown"` variant and add the missing formats.

## C-30 — Low — XZ finalization errors are silently swallowed (corrected finding)

**File:** `src-tauri/src/main.rs:1063–1073`.

**Evidence:** `compress_xz` omits `encoder.finish()`, unlike `compress_gz` (`:1046`) and `compress_bz2` (`:1059`). **Correction after verification:** `xz2 0.1.7`'s `XzEncoder` implements `Drop` calling `try_finish()` (`write.rs:170–176`), so the stream *is* finalized and files are normally valid — but all finalization/write errors are discarded.

**Impact:** On disk-full or late write failure, a truncated `.xz` can be reported as successfully created.

**Suggested fix:** Add `encoder.finish().map_err(|e| e.to_string())?;` before `Ok(())`.

---

# D. UI pages and CSS

## D-1 — High — Restored tab IDs collide with newly generated IDs

**Files:** `ui/src/pages/Home.tsx:40–41, 47–60, 535–550`.

**Evidence:** `tabCounter` starts at 0 each launch; restored tabs keep their old IDs via `s.id || nextTabId()` without advancing the counter, so a new tab can get `tab-1` again.

**Impact:** Duplicate React keys and IDs; `switchTab`, `closeTab`, `duplicateTab`, and active-tab mapping affect two tabs at once and write state to the wrong tab.

**Suggested fix:** Seed `tabCounter` from the maximum restored numeric ID, or use `crypto.randomUUID()` for all tabs.

## D-2 — High — Asynchronous `loadDirectory` resolves against the wrong tab (stale-response race)

**Files:** `ui/src/pages/Home.tsx:355–377, 488–526`.

**Evidence:** After `await invoke('list_directory', { path })`, the code reads `activeTabIdRef.current` rather than the tab that initiated the request, and also sets global `currentPath`/`preferences.lastDir`.

**Impact:** Switching tabs during a slow listing writes the wrong path/label into the newly active tab and persists the wrong `lastDir`.

**Suggested fix:** Capture the target tab ID at call time or use a monotonic request ID and ignore stale responses; guard updates with an `isMounted` ref.

## D-3 — High — `window.prompt()` used for conversion (unsupported in Tauri v2); no overwrite confirmation

**File:** `ui/src/pages/Home.tsx:1132–1158` (`:1136`).

**Evidence:** Fallback `const re = prompt('Save as:', base + '.zip')` and `invoke('convert_archive', { …, dest: re, password: null })`; the regex-derived `dest` is used with no overwrite check.

**Impact:** Conversion silently does nothing for names that do not match the regex or when the webview blocks `prompt`; an existing `.zip` can be silently overwritten.

**Suggested fix:** Use a React/native dialog and confirm destination overwrite.

## D-4 — High — Hardcoded fake “healthy / cryptographically sound” security statuses

**Files:** `ui/src/pages/Home.tsx:2443–2466, 2648–2659`; related backend issue C-15.

**Evidence:** “Archive is Healthy / No errors found” is shown whenever an archive is selected, before verification. The success modal claims BLAKE3 and Reed–Solomon integrity “for every archive type”, including plain ZIP/TAR.

**Impact:** Corrupt or unsupported archives are presented as verified and cryptographically sound; users may rely on this for integrity decisions.

**Suggested fix:** Drive the panel from real verification state and make the text format-aware (BLAKE3/parity only for dzip with ECC; CRC-32 or “not verified” otherwise).

## D-5 — High — “Attempt Parity Repair” repairs the wrong archive or none

**Files:** `ui/src/pages/Home.tsx:2673–2681, 227–260, 1386–1393`.

**Evidence:** The repair button calls `handleRepairAction()` which uses only `selectedArchive`, but `selectedArchive` is null whenever `archiveContext` is set — exactly the state when verification is triggered from archive mode.

**Impact:** The prominent repair action tells users to select an archive that is already open, or repairs a different file.

**Suggested fix:** Pass the verified archive path into `handleRepairAction(archivePath?)`.

## D-6 — High — Drag-and-drop from Explorer is broken under Tauri v2

**File:** `ui/src/pages/Home.tsx:1451–1462`.

**Evidence:** The drop handler reads `(f as any).path` from HTML5 `File` objects. Tauri v2 deliberately withholds `File.path`; native drops arrive via `TAURI_EVENT_PLUGIN_DROP`, and no `safeListen` for it exists anywhere in `ui/src`.

**Impact:** The documented “drop files here to compress” workflow does nothing in the packaged app; it only works in the browser mock.

**Suggested fix:** Listen for `TAURI_EVENT_PLUGIN_DROP`, read `payload.paths`, and keep the HTML5 fallback only for browser mode.

## D-7 — Medium — Split / Join actions are complete no-ops (also X-4 area)

**Files:** `ui/src/pages/Home.tsx:215–225` (wired `:1593–1594`); backend `split_archive` exists at `src-tauri/src/main.rs:1934`, no `join_archive` exists.

**Evidence:** Both handlers only call `showMsg(...)`; no command invoked, no picker opened.

**Impact:** Two visible “functional” ribbon features never do anything; users are told the operation is “ready”.

**Suggested fix:** Wire `split_archive` and add a real `join_archive` command + picker, or disable the buttons.

## D-8 — Medium — `isArchive()` diverges from the shared helper

**Files:** `ui/src/pages/Home.tsx:352`; `ui/src/utils/helpers.ts:21–22`; `ui/src/pages/ExtractView.tsx:193`.

**Evidence:** Home omits `.tgz/.tbz2/.txz` and includes `.cab/.deb/.ar/.iso/.dmg` that ExtractView's format map does not recognise.

**Impact:** `backup.tgz` double-click does nothing; `backup.cab` opens an archive view that cannot detect its format.

**Suggested fix:** Use the single `isArchiveFile()` helper everywhere and extend ExtractView's map.

## D-9 — Medium — Launch-action effect reruns on every path change

**Files:** `ui/src/pages/Home.tsx:431–473, 281–289`.

**Evidence:** The effect depends on `openCompressModal`, a `useCallback` depending on `currentPath`, so every navigation re-invokes `get_launch_action`.

**Impact:** Redundant IPC on every navigation; misleading effect intent (backend is one-shot, so no repeated launch).

**Suggested fix:** Read `currentPath` from a ref to make the callback stable.

## D-10 — Medium — Two competing initial-load effects cause a startup race

**Files:** `ui/src/pages/Home.tsx:379–394, 684–687`.

**Evidence:** `loadDirectory(tabs[0]?.path)` and potentially `loadDirectory(dirs.downloads, false)` run in parallel with no ordering guard.

**Impact:** Whichever listing resolves last wins; the restored path can be silently replaced by Downloads.

**Suggested fix:** Set the initial tab path from the directory lookup and perform one load.

## D-11 — Medium — Saved `lastDir` is discarded by a substring heuristic

**File:** `ui/src/pages/Home.tsx:384–388`.

**Evidence:** `if (!last || last.toLowerCase().includes('projects') || last.toLowerCase().includes('dodazip')) loadDirectory(dirs.downloads, false)`.

**Impact:** Legitimate folders such as `D:\MyProjects\Invoices` are never restored; the app always opens Downloads.

**Suggested fix:** Fall back only when the saved path is missing or no longer exists.

## D-12 — Medium — `addTab` / `duplicateTab` do not snapshot the outgoing tab's state

**Files:** `ui/src/pages/Home.tsx:535–580` (compare `switchTab` at `:493–508`).

**Evidence:** `switchTab` saves filter/sort/selection/archive context/scroll; `addTab` and `duplicateTab` switch tabs without doing so.

**Impact:** Opening a new tab permanently loses the previous tab's filter, selection, sort order, archive mode, and scroll position.

**Suggested fix:** Extract the snapshot logic and call it from every active-tab switch.

## D-13 — Medium — Filter toolbar button is a no-op

**File:** `ui/src/pages/Home.tsx:2043–2045`.

**Evidence:** `<button className="header-tool-btn" title="Filter" onClick={() => {}}>`.

**Impact:** A visible, focusable button does nothing with no disabled state or explanation.

**Suggested fix:** Implement the filter popover or remove/disable the button.

## D-14 — Medium — “Recent Archives” sidebar entry just reloads the current folder

**File:** `ui/src/pages/Home.tsx:1692–1699`.

**Evidence:** `onClick={() => goToPath(currentPath)}` labelled “Recent Archives”.

**Impact:** No recent list is ever shown; the control is misleading.

**Suggested fix:** Track recent archives in preferences and render a real list.

## D-15 — Medium — Sidebar “Cloud Integration” and “Password Manager” cards are fake

**File:** `ui/src/pages/Home.tsx:1833–1846`.

**Evidence:** They open the About dialog and the vault-compression modal respectively.

**Impact:** Users are led to believe features exist that do not.

**Suggested fix:** Mark as “coming soon” (disabled) or implement/link real functionality.

## D-16 — Medium — Refresh button silently exits archive browsing mode

**Files:** `ui/src/pages/Home.tsx:2060–2062, 357`.

**Evidence:** Refresh calls `loadDirectory(currentPath, false)`, which always executes `setArchiveContext(null)`. F5 has an archive-aware branch (`:1025–1033`).

**Impact:** Refreshing inside an archive drops the user into the host folder without warning; inconsistent with F5.

**Suggested fix:** Mirror the F5 logic in the button handler.

## D-17 — Medium — `showMsg` timeout can clear a newer message

**File:** `ui/src/pages/Home.tsx:341–344` (duplicate of UI F-05).

**Evidence:** Each call schedules an independent 5 s `setTimeout(() => setMessage(''), 5000)`; earlier timers are never cleared.

**Impact:** A success message followed quickly by an error can disappear before being read; timers fire after unmount.

**Suggested fix:** Keep the timeout ID in a ref, clear before setting a new message, and clear on unmount.

## D-18 — Medium — F1 opens documentation twice

**Files:** `ui/src/pages/Home.tsx:1013–1017`; `ui/src/App.tsx:14–22`.

**Evidence:** Both handlers call `preventDefault()` and `safeOpenUrl(...)` for the same keypress; App's version has no input/modal guard.

**Impact:** Two tabs/windows open per F1; F1 can open docs while typing or in a modal.

**Suggested fix:** Keep one owner with input/modal guards.

## D-19 — Medium — Global Enter handler hijacks keyboard activation of focused buttons

**File:** `ui/src/pages/Home.tsx:1035–1041`.

**Evidence:** `if (e.key === 'Enter' && selectedFiles.size > 0) { … handleRowDoubleClick(first); return }`; `isInput` does not cover `BUTTON`/`A`/`[role=button]`.

**Impact:** Tabbing to any toolbar button and pressing Enter also opens the first selected item.

**Suggested fix:** Extend the interactive-target check or restrict the shortcut to the file list.

## D-20 — Medium — Rename can be committed twice (Enter + blur)

**Files:** `ui/src/pages/Home.tsx:2141–2147, 1082–1095`.

**Evidence:** `onKeyDown` Enter calls `commitRename()`; `onBlur={commitRename}` fires again as the input unmounts. No empty/invalid-name validation.

**Impact:** Two `rename_file` invokes, duplicate toasts/reloads, and possible invalid names.

**Suggested fix:** Single commit path with a `committedRef` guard and name validation.

## D-21 — Medium — Context-menu item closures are stale for bookmarks

**Files:** `ui/src/pages/Home.tsx:1226–1329` (dependency array `:1329`).

**Evidence:** `ctxItems` closes over `bookmarks` and many handlers, none of which are in the dependency array.

**Impact:** The right-click menu can keep showing “Add to Favorites” for an already-favourited folder until an unrelated state change.

**Suggested fix:** Add the missing dependencies or compute bookmark state inline.

## D-22 — Medium — Dark theme is silently broken for major shell regions

**File:** `ui/src/index.css:2371–2374, 2675–2678, 3284, 4133–4151, 4569–4583, 4751–4759, 4829, 4883–4899`.

**Evidence:** Four to five successive full definitions of the same selectors; early dark overrides are replaced by later unscoped light rules with no matching dark override for several properties.

**Impact:** In dark mode the title bar/sidebar/header keep light gradients while later text colours are dark — low-contrast or unreadable UI.

**Suggested fix:** Consolidate to one rule per selector and place dark overrides last, or use CSS custom properties.

## D-23 — Medium — "Extract Selected" state is completely ignored

**File:** `ui/src/pages/ExtractView.tsx:24`; senders `ui/src/pages/Home.tsx:854–859, 1232–1238, 2097–2102`.

**Evidence:** Home passes `selectedItems: [file.path]` or the selection, but ExtractView reads only `archivePath`/`selectedFile`; `handleExtract` always extracts the entire archive.

**Impact:** Double-clicking a file inside an archive or choosing “Extract Selected” extracts everything instead.

**Suggested fix:** Read `selectedItems`, display them, and pass an entry filter through `options` (or add a dedicated command).

## D-24 — Medium — Enter key handler intercepts focused inputs and buttons in ExtractView

**File:** `ui/src/pages/ExtractView.tsx:82–94`.

**Evidence:** Only `HTMLTextAreaElement` is excluded; `preventDefault()` suppresses native button activation.

**Impact:** Enter in the destination/password input or on Browse/Cancel starts extraction instead.

**Suggested fix:** Ignore Enter for `INPUT`, `BUTTON`, `SELECT`, `A`, or contenteditable targets.

## D-25 — Medium — No way to cancel/close during extraction

**Files:** `ui/src/pages/ExtractView.tsx:84, 440`.

**Evidence:** Escape is ignored when `busy`; the Cancel button is `disabled={busy}`.

**Impact:** A long extraction traps the user with no abort, even though the backend has a cancel mechanism for compression.

**Suggested fix:** Allow Escape/Cancel to invoke a cancel command or close with a warning.

## D-26 — Medium — Success path never clears `busy` before delayed navigation

**File:** `ui/src/pages/ExtractView.tsx:153–165`.

**Evidence:** `setBusy(false)` only in the `failed > 0` branch and `catch`; a 500 ms/1000 ms timeout follows, and the callbacks run after potential unmount.

**Impact:** UI stays “Extracting…” at 100 % for ~1 s and can be stuck forever if navigation fails.

**Suggested fix:** Clear `busy` immediately on success and guard/clean up timers.

## D-27 — Medium — Enter in hidden password field starts compression

**Files:** `ui/src/components/CompressModal.tsx:116–132, 515–525`.

**Evidence:** The exemption checks `e.target.type === 'text' && e.target.name === 'password'`, but the input is `type="password"` whenever hidden (the default).

**Impact:** Pressing Enter while typing a hidden password can launch compression before the password is complete.

**Suggested fix:** Exempt by name regardless of display mode, or use an explicit form submit.

## D-28 — Medium — CompressModal keyboard effect has an incomplete dependency list

**Files:** `ui/src/components/CompressModal.tsx:68–82, 116–132, 271–276`.

**Evidence:** The listener closes over `handleCancelOperation`, `handleCompress`, `targets`, `vaultMode`, and `onClose`, none of which are dependencies; `targets` is mutated in-modal.

**Impact:** Enter/Escape can act on stale targets, mode, or callbacks.

**Suggested fix:** Wrap handlers in `useCallback` with correct dependencies and include them in the effect.

## D-29 — Medium — Success callbacks and route changes are scheduled without cleanup

**Files:** `ui/src/components/CompressModal.tsx:200–203`; `ui/src/components/SfxModal.tsx:115–118`; `ui/src/pages/ExtractView.tsx:155–165`.

**Evidence:** Three flows use `setTimeout` with no cleanup on unmount/navigation.

**Impact:** Stale success callbacks, navigation, or even `close_app` after the user has moved on.

**Suggested fix:** Store timer IDs in refs and clear them in effect cleanup.

## D-30 — Medium — Busy modals can still be closed, abandoning running operations

**Files:** `ui/src/components/BenchmarkModal.tsx:29–39, 50, 74`; `ui/src/components/SfxModal.tsx:92–128, 132`.

**Evidence:** Backdrop and close button call `onClose` unconditionally despite `running`/`busy`.

**Impact:** Backend work continues after the UI disappears; results/errors are lost and concurrent operations can start.

**Suggested fix:** Guard close handlers and offer explicit cancel.

## D-31 — Medium — File-association apply failures are silent to the user

**File:** `ui/src/components/SettingsModal.tsx:146–157`.

**Evidence:** Errors go only to `console.error`; the 4 s success-timeout is uncleaned.

**Impact:** Users believe associations were applied when they were not (e.g. Windows permission failure), and a later message can be cleared early.

**Suggested fix:** Render an `assocErrorMsg` and manage the timer with a ref.

## D-32 — Medium — Update fallback URL uses a Windows `.exe` for Linux and macOS

**File:** `ui/src/utils/updateChecker.ts:75–82` (also MISC-19).

**Evidence:** The fallback hardcodes `.../DodaZip-Setup-v${latestVersion}.exe` regardless of detected OS.

**Impact:** Linux/macOS users can be directed to an unusable Windows installer.

**Suggested fix:** Build per-platform fallback URLs or fall back to the releases page.

## D-33 — Low — Archive metadata from the previously selected archive flashes/sticks

**File:** `ui/src/pages/Home.tsx:1397–1411`.

**Evidence:** Old metadata remains rendered until the new lookup resolves and is cleared on failure.

**Suggested fix:** `setArchiveMetadata(null)` at the start of each effect run.

## D-34 — Low — Mockup-only auto-selection changes user state

**File:** `ui/src/pages/Home.tsx:1413–1422`.

**Evidence:** The first `.dzip` file is auto-selected on initial load “matching mockup”.

**Impact:** Details panel appears and Delete/Compress shortcuts can act on an item the user never selected.

**Suggested fix:** Remove the mockup behaviour.

## D-35 — Low — Breadcrumbs render duplicated chevrons

**File:** `ui/src/pages/Home.tsx:1921–1934`.

**Evidence:** Each button contains a `>` and a separate `>` separator is inserted between buttons.

**Impact:** Paths display as `C: > > Users > > admin`.

**Suggested fix:** Render the separator only between items.

## D-36 — Low — `lastClickedRef` is not reset when the directory/archive changes

**Files:** `ui/src/pages/Home.tsx:292, 1424–1448`.

**Impact:** Shift-click after navigating range-selects from an index belonging to the previous folder.

## D-37 — Low — Tab tooltip advertises shortcuts beyond 9

**Files:** `ui/src/pages/Home.tsx:1883`; handler `:986–993`.

**Evidence:** Tabs 10+ are labelled `Ctrl+10` etc., but only `1`–`9` are handled.

## D-38 — Low — Clickable status-bar badge is not keyboard accessible

**File:** `ui/src/pages/Home.tsx:2514–2516`.

**Evidence:** `div onClick` with no `role`, `tabIndex`, or key handler.

## D-39 — Low — Busy state for Convert is write-only

**Files:** `ui/src/pages/Home.tsx:108, 1138–1157`.

**Evidence:** `_busy` is never read during render.

## D-40 — Low — Drag-overlay flicker on child elements

**File:** `ui/src/pages/Home.tsx:1451–1457`.

**Evidence:** `onDragLeave` on the shell fires when moving between descendants.

## D-41 — Low — Virtual archive paths copied with normalized separators

**Files:** `ui/src/pages/Home.tsx:1246–1251`; `ui/src/utils/helpers.ts:133`.

**Impact:** “Copy Item Path” inside an archive yields `folder/file.txt` instead of a usable Windows path.

## D-42 — Low — Encrypt with no selection opens an empty vault dialog

**File:** `ui/src/pages/Home.tsx:1587`.

## D-43 — Low — `.rar` archives get the wrong icon/colour

**Files:** `ui/src/pages/ExtractView.tsx:8–19, 193–194`.

**Evidence:** `FORMAT_COLORS` has no `.rar` entry (nor `.cab/.deb/.ar/.iso/.dmg`), so a generic blue DodaZIP icon is used.

## D-44 — Low — `archivePath` is frozen for ExtractView's lifetime

**File:** `ui/src/pages/ExtractView.tsx:27`.

**Evidence:** `const [archivePath] = useState(selectedFile)`; React Router can reuse the component for `/extract → /extract` with new state.

## D-45 — Low — Unlisted password-protected archives offer no re-scan

**Files:** `ui/src/pages/ExtractView.tsx:58–62, 102–127`.

**Evidence:** On a password failure `usePassword` is set, but `handleList` is not re-run; entries stay empty unless the user presses Enter (which extracts).

## D-46 — Low — Unsupported `attr()` usage and duplicate CSS rule sets

**Files:** `ui/src/index.css:967` (dead `background: attr(data-color)`); duplicate selectors at `:119/2357/3277/4133`, `:141/2663/3589/4569`, `:466/1828/2837/3731/4751`, `:586/2914/3835/4890`, `:649/3187/4011/5389`.

**Impact:** Dead declarations and an unpredictable cascade (root cause of D-22).

## D-47 — Low — Invisible checkbox is still interactive

**File:** `ui/src/index.css:5531–5543`.

**Evidence:** `.file-grid-checkbox { opacity: 0 }` until hover/selected; `opacity: 0` still receives pointer events.

**Impact:** Clicking a card's top-left corner toggles selection with no visible control.

## D-48 — Low — Context menu can render above modals

**Files:** `ui/src/index.css:664–666` (`z-index: 1000`) vs `:1228–1232` (`.modal-overlay { z-index: 200 }`).

**Impact:** An open context menu paints over a newly opened modal backdrop; acrylic modals use 9999, so behaviour is inconsistent.

## D-49 — Low — Sticky table header may be clipped

**Files:** `ui/src/index.css:588` vs `:4890–4899`.

**Evidence:** `position: sticky` on `thead` combined with `overflow: hidden` on the table container.

---

# E. UI components and utilities

## E-1 — High — Browser fallback fabricates filesystem/archive data and hides bridge errors

**Files:** `ui/src/utils/tauriBridge.ts:148–168, 170–325`.

**Evidence:** `safeInvoke` swallows any `/api/invoke` error except the exact string `Web Preview Safe Mode`, then falls into a mock switch. Examples: `verify_archive → { valid: true, entries: 42, … }`, `extract_archive → { total: 42, succeeded: 42, failed: 0, … }`, `delete_file → null`, plus invented listings for `list_directory`, `list_archive`, `create_sfx_archive`, `repair_archive`, `get_archive_metadata`, `find_duplicate_files`, drives, directories, and associations.

**Impact:** In browser mode the UI shows real-looking files and reports successful compression, extraction, repair, verification, and deletion even though nothing happened; real dev-bridge failures are masked.

**Suggested fix:** Gate mocks behind an explicit `VITE_ENABLE_UI_MOCKS` flag, never mock mutating commands, and rethrow unexpected errors.

## E-2 — Medium — Success callbacks and route changes are scheduled without cleanup

Duplicated in D-29; see `ui/src/components/CompressModal.tsx:200–203`, `ui/src/components/SfxModal.tsx:115–118`, `ui/src/pages/ExtractView.tsx:155–165`.

## E-3 — Medium — HTML5 drag URIs are malformed for common Windows paths

**File:** `ui/src/pages/Home.tsx:2195–2200`.

**Evidence:** `text/uri-list` is built with `` `file://${p}` ``; spaces, `#`, and non-ASCII characters are not encoded and a drive letter is treated as a URI scheme/host.

**Impact:** External applications cannot open dragged files or interpret part of the path as host/fragment.

**Suggested fix:** Use a proper file-URL encoder or the native drag-out command (X-4).

## E-4 — Medium — `showMsg` timers are unmanaged

Duplicate of D-17 (`ui/src/pages/Home.tsx:341–344`).

## E-5 — Medium — Busy modals can still be closed

Duplicate of D-30 (`BenchmarkModal.tsx`, `SfxModal.tsx`).

## E-6 — Medium — File-association apply failures are silent

Duplicate of D-31 (`ui/src/components/SettingsModal.tsx:146–157`).

## E-7 — Low — Version comparison ignores pre-release/non-numeric components

**File:** `ui/src/utils/updateChecker.ts:37–52, 62, 121` (duplicate of MISC-13).

**Evidence:** `parseInt(p, 10) || 0` makes `1.0.0-beta.1` equal to `1.0.0` and turns malformed parts into `0`.

**Suggested fix:** Parse strict semver with prerelease precedence.

## E-8 — Low — About dialog shows the wrong version

**Files:** `ui/src/components/AboutModal.tsx:122`; `ui/src/utils/updateChecker.ts:1`; `ui/package.json:4`.

**Evidence:** Hardcoded `v2.0` vs actual `0.2.0`.

**Suggested fix:** Render `CURRENT_VERSION` or query the Tauri app version.

## E-9 — Low — Unix epoch `0` is rendered as missing

**File:** `ui/src/utils/helpers.ts:51–53`.

**Evidence:** `if (!epochSeconds) return '—'` treats valid epoch second 0 as absent.

**Suggested fix:** Check explicitly for `null`/`undefined`.

## E-10 — Low — Toolbar receives rename/delete handlers but never uses them

**Files:** `ui/src/components/Toolbar.tsx:51–52`; `ui/src/pages/Home.tsx:1617–1626`.

**Evidence:** `_onInspectArchive`, `_onRename`, `_onDelete`, `_onSecureDelete`, `_canSecureDelete` are destructured with `_` prefixes and never referenced.

**Impact:** Any toolbar action intended for those operations is dead; the API contract is misleading.

**Suggested fix:** Wire the callbacks or remove the unused props.

## E-11 — Low — Dev filesystem bridge allows arbitrary absolute-path listing

**File:** `ui/viteFsPlugin.ts:46–58, 163–175`.

**Evidence:** `path.resolve(targetPath …)` with no allowlist, then `fs.promises.readdir(resolvedPath)`; `list_directory` calls `handleListDirectory(args?.path)`.

**Impact:** In browser preview, a script on the same dev origin can enumerate readable paths on the developer's machine.

**Suggested fix:** Restrict paths to an allowlist and require an explicit opt-in dev flag.

## E-12 — Low — Global F1 handler is unguarded and duplicates Home's F1

Duplicate of D-18 (`ui/src/App.tsx:14–22`; `ui/src/pages/Home.tsx:961–966, 1013–1017`).

---

# F. Build, release, scripts, i18n and website

## F-1 — High — Update manifests and checker provide no integrity/signature verification

**Files:** `R2Bucket/latest.json:1–19`; `scripts/cloudflare-r2/latest.json:1–20`; `ui/src/utils/updateChecker.ts:7–15, 54–98, 100–152`.

**Evidence:** Neither manifest contains `signature`, `sha256`, or an artifact hash; `UpdateInfo` has no field for one. The UI opens/downloads the chosen URL without verification.

**Impact:** Compromise of the update bucket, GitHub assets, DNS, or a mirror can deliver an unsigned installer that is executed as a valid update — a supply-chain risk for an app handling encrypted archives.

**Suggested fix:** Publish a detached signature or per-artifact SHA-256, verify it in Rust before exposing the URL, and refuse unverified installers. Prefer Tauri's signed updater or minisign/ed25519 with a compiled-in public key.

## F-2 — High — Registry “Extract Here” command uses the archive file itself as the output directory

**Files:** `scripts/install-context-menu.reg:24–25`; `src/main.rs:66–77, 751–761`.

**Evidence:**
```reg
@="\"%PROGRAMFILES%\\DodaZIP\\dodazip.exe\" extract -o \"%1\" -- \"%1\""
```
The CLI treats `-o` as the destination directory and calls `create_dir_all(output)`; for `C:\foo\backup.dzip` it tries to create a directory where a file already exists.

**Impact:** The advertised “Extract Here (Smart Unpack)” context-menu action always fails. The GUI implements this correctly via `--extract-here` (`src-tauri/src/main.rs:2975–2988`).

**Suggested fix:** Pass the archive's parent directory as `-o`, or add a CLI flag that computes the parent internally.

## F-3 — Medium — Cascading context-menu registry syntax is invalid/incomplete

**Files:** `scripts/install-context-menu.reg:50–60, 78–88`.

**Evidence:** `"SubCommands"=""` with verbs placed under `...\shell\DodaZIP\shell\...`; Windows requires a semicolon-delimited verb list and implementations under `Explorer\CommandStore\shell`.

**Impact:** The advertised “Add to … (Extreme/Universal)” menus may not appear or appear empty.

**Suggested fix:** Set `"SubCommands"="DodaZip.CompressDzip;…"` and define the verbs in `CommandStore`, or use `ExtendedSubCommandsKey` as `installer.nsi:219–240` does.

## F-4 — Medium — Registry entries use the wrong install path, wrong ProgID, and unsupported GUI arguments

**Files:** `scripts/install-context-menu.reg:8–39, 50–74, 78–102`; `scripts/installer.nsi:46, 253, 261`; `src-tauri/src/main.rs:1962–2008, 2975–2988`.

**Evidence:** `.reg` hardcodes `%PROGRAMFILES%\DodaZIP\…` while NSIS installs to `$LOCALAPPDATA\Programs\DodaZip`; `.dzip` is registered to `DodaZIP.Archive` instead of `DodaZip.Vault`; GUI verbs pass `extract`/`compress` which the Tauri main does not understand.

**Impact:** Menu commands point to nonexistent executables; the GUI “extract” entry merely opens the archive in the UI; importing the `.reg` overwrites the installer's ProgID.

**Suggested fix:** Generate registry entries from the installed App Paths/`InstallDir`, use one canonical ProgID, and use `--extract-here`/`--extract-to` for GUI verbs.

## F-5 — Medium — Installer reads an executable path as the reinstall directory

**Files:** `scripts/installer.nsi:9, 47, 64, 314`.

**Evidence:** `InstallDirRegKey` points at `App Paths\dodazip-ui.exe` whose default value is the full EXE path (`$INSTDIR\dodazip-ui.exe`).

**Impact:** On reinstall, `$INSTDIR` can become `...\DodaZip\dodazip-ui.exe`, installing into a directory named after the executable and breaking `MUI_FINISHPAGE_RUN`.

**Suggested fix:** Store the install directory in a separate registry value and point `InstallDirRegKey` at it.

## F-6 — Medium — Uninstaller leaves broken associations and omits `.deb`/`.dmg` cleanup

**Files:** `scripts/installer.nsi:233–239, 252–260, 294–307, 332–384`.

**Evidence:** Install writes `Software\Classes\.<ext>` defaults and `OpenWithProgids`, but uninstall deletes only ProgID keys and SFA verbs; `deb`/`dmg` SFA keys are registered but never unregistered.

**Impact:** Stale associations and context menus remain after uninstall, causing “file type not registered” behaviour.

**Suggested fix:** Mirror every install write in the uninstaller and add `UnregisterSFA "deb"` / `"dmg"`.

## F-7 — Medium — PowerShell R2 uploader hardcodes a personal credential path and hides failures

**File:** `scripts/upload_to_r2.ps1:5, 11–15, 32–35, 57–65`.

**Evidence:** `$envFile = "C:\projects\My-Files\cloudflare.env"`; `$SourceFile` is relative to CWD; the `catch` block prints an error but never sets a nonzero exit code.

**Impact:** The script fails on other machines or outside the repo root; CI cannot detect upload failure because the process exits 0.

**Suggested fix:** Add parameters for the env file and repo root, resolve defaults from `$PSScriptRoot`, and `exit 1` on failure.

## F-8 — Medium — Python R2 uploader has hardcoded personal paths and does not validate account ID

**File:** `scripts/r2_upload.py:26–36, 49–56, 61–62, 133`.

**Evidence:** Credential paths include `C:\projects\My-Files\cloudflare-r2.env` and `/mnt/c/...`; only access key/secret are validated; `host = f'{account_id}.r2.cloudflarestorage.com'` can become `https://None.r2...`; default source is `C:\projects\DodaZip\R2Bucket\latest.json`.

**Impact:** On other systems the script may build an invalid endpoint with confusing DNS/signature failures.

**Suggested fix:** Use `argparse`/env vars, resolve defaults relative to `Path(__file__)`, and validate `account_id` before constructing the host.

## F-9 — Medium — Stale v0.1.0 update manifest remains in the distribution folder

**Files:** `scripts/cloudflare-r2/latest.json:2–19`; `scripts/cloudflare-r2/README.md:14–21`; `R2Bucket/latest.json:2–18`; `Cargo.toml:9`; `src-tauri/tauri.conf.json:3`; `ui/package.json:4`.

**Evidence:** All canonical version constants are `0.2.0`, but the `scripts/cloudflare-r2/` copy still says `0.1.0` and lists v0.1.0 artifacts (including a `tar` field the checker ignores).

**Impact:** Uploading the wrong copy makes 0.2.0 clients see no update and points users at obsolete assets; two conflicting release sources.

**Suggested fix:** Delete or regenerate the stale copy from `R2Bucket/latest.json` during release; update the README layout.

## F-10 — Medium — Version comparison treats prerelease/build suffixes as zero

Duplicate of E-7 (`ui/src/utils/updateChecker.ts:37–52`).

## F-11 — Medium — Website FAQ toggles twice per click and never behaves correctly

**Files:** `website/index.html:530, 538, 546, 554, 562, 570, 578, 586, 594, 602, 610, 664–666`.

**Evidence:** Each question has both an inline `onclick="this.parentElement.classList.toggle('open')"` and a delegated `addEventListener('click', …)` doing the same toggle.

**Impact:** The class is toggled on then immediately off, so FAQ items appear unresponsive; no keyboard accessibility.

**Suggested fix:** Keep only one handler and use a `<button aria-expanded>`.

## F-12 — Medium — Website links to the wrong GitHub repository

**File:** `website/index.html:657`; compare `README.md:13, 155`, `ui/src/utils/updateChecker.ts:3`, `DISTRIBUTION_GUIDE.md:33`.

**Evidence:** `https://github.com/anomalyco/dodazip` vs canonical `dodatechcom/dodazip`.

**Impact:** Visitors are sent to an unrelated or nonexistent project; breaks trust and contribution flow.

**Suggested fix:** Change the footer link.

## F-13 — Medium — Website documents a nonexistent `.dodaz` native format

**Files:** `website/index.html:242, 254, 464, 531, 534, 574, 587, 590`; `src/main.rs:638–647`; `src-tauri/src/main.rs:2397–2399`; `scripts/installer.nsi:253`.

**Evidence:** The site says “What is the .dodaz format?” and gives `dodazip mount --archive archive.dodaz …`, while every implementation uses `.dzip`.

**Impact:** Users follow documentation that no other part of the product recognises; works only by accident because `detect_format` defaults unknown extensions to `dzip` (C-29).

**Suggested fix:** Replace all `.dodaz` occurrences with `.dzip`.

## F-14 — Medium — UI translation keys that do not exist in any language dictionary

**Files:** `scripts/build_i18n.py:98–157`; `ui/src/utils/i18n.ts:5401–5410`; `ui/src/components/Toolbar.tsx:134, 190, 203, 308, 348`; `ui/src/components/SettingsModal.tsx:311, 350, 389, 428, 923`.

**Evidence:** Nine keys are always unresolved: `menu.file`, `menu.home`, `menu.tools`, `menu.help`, `toolbar.back`, `settings.associationsTab`, `settings.languageTab`, `settings.updatesTab`, `settings.appearanceTab`. `settings.appearanceTab` even has two different English defaults.

**Impact:** Menu labels, Back, and Settings tabs never localise; inconsistent English wording.

**Suggested fix:** Add the keys to `EN` and `VOCAB`, regenerate `i18n.ts`, and use one default string per key.

## F-15 — Medium — “88 languages” is mostly English fallback

**Files:** `scripts/build_i18n.py:6–95, 159–164, 165–400, 402–449`; `ui/src/utils/i18n.ts:1, 5375–5385`; `R2Bucket/latest.json:18`.

**Evidence:** `make_lang_dict()` does `dict(EN)` when no vocabulary exists; only 18 of 88 languages have `VOCAB` entries, and many keys are unmapped even in those. The manifest advertises “Expanded 88-language localization suite.”

**Impact:** Selecting most languages yields an English UI — misleading and generates false localization bug reports.

**Suggested fix:** Complete translations, reduce the advertised list, or clearly label untranslated locales as “English fallback”.

## F-16 — Low — Cross-platform update fallback can return a Windows installer for Linux/macOS

Duplicate of D-32 (`ui/src/utils/updateChecker.ts:65–82`).

---

# G. Previously reported issues verified as fixed in current source

These were listed in the older `CODE_REVIEW_BUGS.md` and are **not** bugs in this revision:

- Multi-directory entries are merged and sorted (`src/archive.rs:326–328`).
- Key is derived once and reused; chunks encrypted in parallel (`src/archive.rs:479–484, 509–518`).
- CLI zip-slip: `sanitize_relative_path` used in zip/7z/rar/tar extraction (`src/main.rs:736–749, 783, 804, 832, 925`).
- First-chunk fallback offset includes `MAGIC_BYTES.len()` (`src/archive.rs:1007`).
- ECC erasure loop is no longer capped at 2 (`src/archive.rs:1119`).
- ECC computed once per chunk (`src/archive.rs:394–410, 538–549`).
- Split writes `.tmp` volumes then renames; single-volume case handled (`src/archive.rs:1273–1349`).
- Portable mode marker / removable detection on Windows (`src/archive.rs:1464–1483`).
- CLI backslash paths normalised (`src/main.rs:568, 591, 618`).
- Over-long entry paths return an error (`src/archive.rs:648–650`).
- CLI `BufWriter` explicitly flushed + synced (`src/main.rs:374–377`).
- Pre-1970 mtime uses `unwrap_or(0)` (`src/archive.rs:192, 280`).
- Unknown ECC level and short reconstruction handled (`src/ecc.rs:87–97, 145–153`).
- 7z CLI extraction uses the supplied password (`src/main.rs:795–800`); CLI extraction path uses it too.
- Language counts, theme persistence, and plugin command argument casing were verified correct (see agent verification notes for UI pages/components).

---

## Recommended priority

1. **X-1** (capabilities) — blocks all progress UI and plugin commands; trivial fix.
2. **C-1** (command injection), **C-2/C-3** (password silently dropped) — security/confidentiality.
3. **X-2**, **F-1** — update mechanism is both blocked and unsigned.
4. **A-1/A-2**, **C-11/C-12** — untrusted-archive OOM/decompression bombs.
5. **A-3/A-4/A-5**, **C-5/C-8** — silent data loss on write/repair/join/split.
6. **D-4/D-5/D-6**, **C-15** — misleading security UI and broken core interactions.
7. **X-3/F-2/B-4** — non-reproducible build and broken primary context-menu action.
8. Remaining Medium/Low items as scheduled maintenance; consolidate duplicated CSS and remove fake/no-op UI controls.
