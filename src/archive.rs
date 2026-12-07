use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Read, Write, Seek, SeekFrom, Cursor};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicU32, AtomicBool, Ordering};

use rayon::prelude::*;

use crate::format::{
    ArchiveHeader, ChunkHeader, ChunkTableEntry, Codec, CompressionLevel, DEFAULT_CHUNK_SIZE,
    MAX_CHUNK_SIZE, FileEntry, INDEX_MAGIC, META_MAGIC, ECC_PARITY_MAGIC, CHUNK_TABLE_MAGIC, MAGIC_BYTES,
    FLAG_ENCRYPTED, FLAG_HAS_ECC, FLAG_HAS_CHUNK_TABLE,
};
use crate::chunk::*;
use crate::crypto::{
    decrypt, encrypt, derive_key, EncryptionParams, EncryptionError, KEY_LEN, NONCE_LEN,
};
use crate::ecc::{EccLevel, create_ecc_shards, reconstruct_from_shards, EccParams, EccError};
use reed_solomon_novelpoly::wrapped_shard::WrappedShard;

#[derive(Debug, thiserror::Error)]
pub enum ArchiveError {
    #[error("IO error: {0}")]
    Io(#[from] io::Error),
    #[error("Walkdir error: {0}")]
    Walkdir(#[from] walkdir::Error),
    #[error("Compression error: {0}")]
    Compression(String),
    #[error("Invalid archive format: {0}")]
    InvalidFormat(String),
    #[error("Data corruption detected: BLAKE3 checksum mismatch")]
    HashMismatch,
    #[error("Encryption error: {0}")]
    Encryption(String),
    #[error("Archive is encrypted - password required")]
    PasswordRequired,
    #[error("Incorrect password. Please verify and try again.")]
    IncorrectPassword,
    #[error("Archive data is corrupted on disk (cryptographic integrity check failed)")]
    CorruptedData,
    #[error("Decryption failed - wrong password or corrupted data")]
    DecryptionFailed,
    #[error("ECC error: {0}")]
    Ecc(String),
}

impl From<EncryptionError> for ArchiveError {
    fn from(e: EncryptionError) -> Self {
        match e {
            EncryptionError::DecryptionFailed => ArchiveError::CorruptedData,
            other => ArchiveError::Encryption(other.to_string()),
        }
    }
}

impl From<EccError> for ArchiveError {
    fn from(e: EccError) -> Self {
        ArchiveError::Ecc(e.to_string())
    }
}

pub struct ArchiveBuilder {
    codec: Codec,
    level: CompressionLevel,
    chunk_size: usize,
    deduplicate: bool,
    password: Option<String>,
    ecc_level: Option<EccLevel>,
    chunk_hashes: Arc<Mutex<HashMap<[u8; 32], u32>>>,
    chunks: Arc<Mutex<Vec<EncryptedChunk>>>,
    next_chunk_idx: Arc<AtomicU32>,
    entries: Vec<FileEntry>,
    cancel_flag: Option<Arc<AtomicBool>>,
    progress_callback: Option<Arc<dyn Fn(u32, &str) + Send + Sync>>,
}

pub struct EncryptedChunk {
    pub header: ChunkHeader,
    pub data: Vec<u8>,
    pub ecc_params: Option<EccParams>,
    pub parity_shards: Vec<Vec<u8>>,
}

impl Default for ArchiveBuilder {
    fn default() -> Self {
        ArchiveBuilder {
            codec: Codec::Zstd,
            level: CompressionLevel::Balanced,
            chunk_size: DEFAULT_CHUNK_SIZE,
            deduplicate: true,
            password: None,
            ecc_level: None,
            chunk_hashes: Arc::new(Mutex::new(HashMap::new())),
            chunks: Arc::new(Mutex::new(Vec::new())),
            next_chunk_idx: Arc::new(AtomicU32::new(0)),
            entries: Vec::new(),
            cancel_flag: None,
            progress_callback: None,
        }
    }
}

impl ArchiveBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_codec(mut self, codec: Codec) -> Self {
        self.codec = codec;
        self
    }

    pub fn with_level(mut self, level: CompressionLevel) -> Self {
        self.level = level;
        self.chunk_size = match level {
            CompressionLevel::Fast     => 256 * 1024,
            CompressionLevel::Balanced => 1024 * 1024,
            CompressionLevel::Maximum  => 4 * 1024 * 1024,
        };
        self
    }

    pub fn with_chunk_size(mut self, size: usize) -> Self {
        self.chunk_size = size.min(MAX_CHUNK_SIZE).max(4096);
        self
    }

    pub fn with_deduplication(mut self, enabled: bool) -> Self {
        self.deduplicate = enabled;
        self
    }

    pub fn with_password(mut self, password: Option<String>) -> Self {
        self.password = password;
        self
    }

    pub fn with_ecc(mut self, level: Option<EccLevel>) -> Self {
        self.ecc_level = level;
        self
    }

    pub fn with_cancellation(mut self, flag: Arc<AtomicBool>) -> Self {
        self.cancel_flag = Some(flag);
        self
    }

    pub fn with_progress<F: Fn(u32, &str) + Send + Sync + 'static>(mut self, cb: F) -> Self {
        self.progress_callback = Some(Arc::new(cb));
        self
    }

    pub fn check_cancelled(&self) -> Result<(), ArchiveError> {
        if let Some(ref flag) = self.cancel_flag {
            if flag.load(Ordering::Relaxed) {
                return Err(ArchiveError::Io(io::Error::new(
                    io::ErrorKind::Interrupted,
                    "Compression cancelled by user",
                )));
            }
        }
        Ok(())
    }

    pub fn report_progress(&self, pct: u32, msg: &str) {
        if let Some(ref cb) = self.progress_callback {
            cb(pct.min(100), msg);
        }
    }

    pub fn add_file<P: AsRef<Path>>(&mut self, path: P, archive_path: Option<&str>) -> Result<(), ArchiveError> {
        self.check_cancelled()?;
        let path = path.as_ref();
        let metadata = fs::metadata(path)?;

        if !metadata.is_file() {
            return Err(ArchiveError::InvalidFormat(format!("Not a file: {:?}", path)));
        }

        let archive_path = archive_path
            .map(|s| s.to_string())
            .unwrap_or_else(|| {
                path.file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| path.to_string_lossy().to_string())
            });

        let file_size = metadata.len();
        let mtime = metadata.modified()
            .map(|t| t.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0))
            .unwrap_or(0);

        #[cfg(unix)]
        let mode = {
            use std::os::unix::fs::PermissionsExt;
            metadata.permissions().mode()
        };
        #[cfg(not(unix))]
        let mode = 0o644;

        let file = File::open(path)?;
        let (chunk_refs, file_hash) = self.process_file_stream(file)?;

        self.entries.push(FileEntry {
            path: archive_path,
            file_size,
            chunk_refs,
            blake3_hash: file_hash,
            mtime,
            mode,
        });

        Ok(())
    }

    pub fn add_data(&mut self, data: &[u8], archive_path: &str, mtime: u64, mode: u32) -> Result<(), ArchiveError> {
        self.check_cancelled()?;
        let (chunk_refs, file_hash) = self.process_file_stream(std::io::Cursor::new(data))?;
        self.entries.push(FileEntry {
            path: archive_path.to_string(),
            file_size: data.len() as u64,
            chunk_refs,
            blake3_hash: file_hash,
            mtime,
            mode,
        });
        Ok(())
    }

    pub fn add_directory<P: AsRef<Path>>(&mut self, dir: P, base_path: Option<&Path>) -> Result<(), ArchiveError> {
        let dir = dir.as_ref();
        let base = base_path.unwrap_or_else(|| dir.parent().unwrap_or(dir));

        let files: Vec<_> = walkdir::WalkDir::new(dir)
            .into_iter()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_type().is_file())
            .map(|e| {
                let rel_path = e.path().strip_prefix(base)
                    .unwrap_or(e.path())
                    .to_string_lossy()
                    .replace('\\', "/");
                (e.path().to_path_buf(), rel_path)
            })
            .collect();

        let errors = std::sync::Mutex::new(Vec::new());
        let entries_lock = std::sync::Mutex::new(Vec::new());

        let chunk_hashes = self.chunk_hashes.clone();
        let chunks = self.chunks.clone();
        let next_chunk_idx = self.next_chunk_idx.clone();
        let codec = self.codec;
        let level = self.level;
        let chunk_size = self.chunk_size;
        let deduplicate = self.deduplicate;
        let ecc_level = self.ecc_level;
        let is_encrypted = self.password.is_some();
        let cancel_flag = self.cancel_flag.clone();

        files.par_iter().for_each(|(path, rel_path)| {
            if let Some(ref flag) = cancel_flag {
                if flag.load(Ordering::Relaxed) {
                    return;
                }
            }

            let metadata = match fs::metadata(path) {
                Ok(m) => m,
                Err(e) => {
                    errors.lock().unwrap().push(ArchiveError::Io(e));
                    return;
                }
            };

            let file_size = metadata.len();
            let mtime = metadata.modified()
                .map(|t| t.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0))
                .unwrap_or(0);

            #[cfg(unix)]
            let mode = {
                use std::os::unix::fs::PermissionsExt;
                metadata.permissions().mode()
            };
            #[cfg(not(unix))]
            let mode = 0o644;

            let file = match File::open(path) {
                Ok(f) => f,
                Err(e) => {
                    errors.lock().unwrap().push(ArchiveError::Io(e));
                    return;
                }
            };

            match Self::process_file_stream_par(
                file, chunk_size, codec, level, deduplicate, ecc_level, is_encrypted,
                &chunk_hashes, &chunks, &next_chunk_idx, cancel_flag.as_ref(),
            ) {
                Ok((chunk_refs, file_hash)) => {
                    let entry = FileEntry {
                        path: rel_path.clone(),
                        file_size,
                        chunk_refs,
                        blake3_hash: file_hash,
                        mtime,
                        mode,
                    };
                    entries_lock.lock().unwrap().push(entry);
                }
                Err(e) => {
                    errors.lock().unwrap().push(e);
                }
            }
        });

        let mut errors_guard = errors.lock().unwrap();
        if !errors_guard.is_empty() {
            return Err(errors_guard.remove(0));
        }
        drop(errors_guard);

        let new_entries = std::mem::take(&mut *entries_lock.lock().unwrap());
        self.entries.extend(new_entries);
        self.entries.sort_by(|a, b| a.path.cmp(&b.path));

        Ok(())
    }

    fn process_file_stream<R: Read>(&mut self, reader: R) -> Result<(Vec<(u32, u64)>, [u8; 32]), ArchiveError> {
        let is_encrypted = self.password.is_some();
        Self::process_file_stream_par(
            reader,
            self.chunk_size,
            self.codec,
            self.level,
            self.deduplicate,
            self.ecc_level,
            is_encrypted,
            &self.chunk_hashes,
            &self.chunks,
            &self.next_chunk_idx,
            self.cancel_flag.as_ref(),
        )
    }

    fn process_file_stream_par<R: Read>(
        mut reader: R,
        chunk_size: usize,
        codec: Codec,
        level: CompressionLevel,
        deduplicate: bool,
        ecc_level: Option<EccLevel>,
        is_encrypted: bool,
        chunk_hashes: &Arc<Mutex<HashMap<[u8; 32], u32>>>,
        chunks: &Arc<Mutex<Vec<EncryptedChunk>>>,
        _next_chunk_idx: &Arc<AtomicU32>,
        cancel_flag: Option<&Arc<AtomicBool>>,
    ) -> Result<(Vec<(u32, u64)>, [u8; 32]), ArchiveError> {
        let mut chunker = FastCDCIterator::new(&mut reader, chunk_size);
        let mut file_hasher = blake3::Hasher::new();
        let mut chunk_refs = Vec::new();
        let mut offset: u64 = 0;

        while let Some(chunk_data) = chunker.next_chunk()? {
            if let Some(flag) = cancel_flag {
                if flag.load(Ordering::Relaxed) {
                    return Err(ArchiveError::Io(io::Error::new(
                        io::ErrorKind::Interrupted,
                        "Compression cancelled by user",
                    )));
                }
            }
            file_hasher.update(&chunk_data);
            let hash = blake3_hash(&chunk_data);

            // Fast path if deduplicating and already seen:
            let existing_idx = if deduplicate {
                chunk_hashes.lock().unwrap().get(&hash).copied()
            } else {
                None
            };

            let chunk_idx = if let Some(idx) = existing_idx {
                idx
            } else {
                // Compress outside the lock for multi-threaded performance
                let compressed = compress(&chunk_data, codec, level)
                    .map_err(|e| ArchiveError::Compression(e.to_string()))?;

                // Only compute ECC here if not encrypted. If encrypted, Reed-Solomon must
                // be computed on full_data (nonce + ciphertext) during build().
                let (ecc_params_local, parity_shards) = if !is_encrypted {
                    if let Some(ecc_lvl) = ecc_level {
                        let params = EccParams::new(ecc_lvl, compressed.len() as u64);
                        let shards = create_ecc_shards(&compressed, ecc_lvl)?;
                        let parity: Vec<Vec<u8>> = shards.iter()
                            .skip(ecc_lvl.data_shards())
                            .map(|s| <WrappedShard as AsRef<[u8]>>::as_ref(s).to_vec())
                            .collect();
                        (Some(params), parity)
                    } else {
                        (None, vec![])
                    }
                } else {
                    (None, vec![])
                };

                let header = ChunkHeader {
                    compressed_size: compressed.len() as u32,
                    original_size: chunk_data.len() as u32,
                    codec,
                    flags: 0,
                    blake3_hash: hash,
                };

                // Atomically assign index and push into chunks so chunks[idx] is guaranteed
                let mut hashes = chunk_hashes.lock().unwrap();
                let mut chunks_guard = chunks.lock().unwrap();

                if deduplicate {
                    if let Some(&idx) = hashes.get(&hash) {
                        idx
                    } else {
                        let idx = chunks_guard.len() as u32;
                        hashes.insert(hash, idx);
                        chunks_guard.push(EncryptedChunk {
                            header,
                            data: compressed,
                            ecc_params: ecc_params_local,
                            parity_shards,
                        });
                        idx
                    }
                } else {
                    let idx = chunks_guard.len() as u32;
                    chunks_guard.push(EncryptedChunk {
                        header,
                        data: compressed,
                        ecc_params: ecc_params_local,
                        parity_shards,
                    });
                    idx
                }
            };

            chunk_refs.push((chunk_idx, offset));
            offset += chunk_data.len() as u64;
        }

        Ok((chunk_refs, *file_hasher.finalize().as_bytes()))
    }

    pub fn build<W: Write + Seek>(&mut self, writer: &mut W) -> Result<(), ArchiveError> {
        self.check_cancelled()?;

        let is_encrypted = self.password.is_some();
        let has_ecc = self.ecc_level.is_some();
        
        let mut flags = 0u32;
        if is_encrypted { flags |= FLAG_ENCRYPTED; }
        if has_ecc { flags |= FLAG_HAS_ECC; }

        let mut chunks = std::mem::take(&mut *self.chunks.lock().unwrap());

        let header = ArchiveHeader {
            flags: flags,
            chunk_count: chunks.len() as u32,
            index_offset: 0,
            metadata_offset: 0,
            chunk_table_offset: 0,
        };

        header.write(writer)?;

        let derived_key = if let Some(ref password) = self.password {
            self.report_progress(50, "Deriving encryption key with Argon2id...");
            let params = EncryptionParams::default();
            params.write(writer)?;
            let key = derive_key(password, &params)?;
            Some(key)
        } else {
            None
        };

        self.check_cancelled()?;

        // Parallel processing of chunks (Encryption and Reed-Solomon Parity)
        // Multi-threaded across all CPU cores - massively boosts performance on large archives!
        let total_chunks = chunks.len();
        self.report_progress(55, &format!("Encrypting and computing parity for {} chunks in parallel...", total_chunks));

        let ecc_level = self.ecc_level;
        let cancel_flag = self.cancel_flag.clone();

        chunks.par_iter_mut().try_for_each(|chunk| -> Result<(), ArchiveError> {
            if let Some(ref flag) = cancel_flag {
                if flag.load(Ordering::Relaxed) {
                    return Err(ArchiveError::Io(io::Error::new(
                        io::ErrorKind::Interrupted,
                        "Compression cancelled by user",
                    )));
                }
            }

            if is_encrypted {
                let key = derived_key.as_ref().unwrap();
                let nonce = crate::crypto::random_nonce();
                let encrypted = encrypt(&chunk.data, key, &nonce)?;

                let mut full_data = Vec::with_capacity(NONCE_LEN + encrypted.len());
                full_data.extend_from_slice(&nonce);
                full_data.extend_from_slice(&encrypted);

                chunk.header.compressed_size = full_data.len() as u32;

                if let Some(ecc_lvl) = ecc_level {
                    let ecc_p = EccParams::new(ecc_lvl, full_data.len() as u64);
                    let shards = create_ecc_shards(&full_data, ecc_lvl)?;
                    let parity: Vec<Vec<u8>> = shards.iter()
                        .skip(ecc_lvl.data_shards())
                        .map(|s| <WrappedShard as AsRef<[u8]>>::as_ref(s).to_vec())
                        .collect();
                    chunk.ecc_params = Some(ecc_p);
                    chunk.parity_shards = parity;
                }

                chunk.data = full_data;
            } else if let Some(ecc_lvl) = ecc_level {
                if chunk.parity_shards.is_empty() {
                    let ecc_p = EccParams::new(ecc_lvl, chunk.data.len() as u64);
                    let shards = create_ecc_shards(&chunk.data, ecc_lvl)?;
                    let parity: Vec<Vec<u8>> = shards.iter()
                        .skip(ecc_lvl.data_shards())
                        .map(|s| <WrappedShard as AsRef<[u8]>>::as_ref(s).to_vec())
                        .collect();
                    chunk.ecc_params = Some(ecc_p);
                    chunk.parity_shards = parity;
                }
            }

            Ok(())
        })?;

        self.check_cancelled()?;

        let mut chunk_table: Vec<ChunkTableEntry> = Vec::with_capacity(chunks.len());
        let report_stride = (total_chunks / 25).max(1);

        for (i, chunk) in chunks.iter_mut().enumerate() {
            if i % report_stride == 0 {
                self.check_cancelled()?;
                let pct = 70 + ((i as u32 * 25) / (total_chunks.max(1) as u32));
                self.report_progress(pct, &format!("Writing archive package ({}/{} chunks)...", i + 1, total_chunks));
            }

            let chunk_offset = writer.stream_position()?;

            // Write chunk header + data immediately
            chunk.header.write(writer)?;
            writer.write_all(&chunk.data)?;

            if let Some(ref ecc_params) = chunk.ecc_params {
                writer.write_all(ECC_PARITY_MAGIC)?;
                ecc_params.write(writer)?;
                writer.write_all(&(chunk.parity_shards.len() as u32).to_le_bytes())?;
                for parity in &chunk.parity_shards {
                    writer.write_all(&(parity.len() as u32).to_le_bytes())?;
                    writer.write_all(parity)?;
                }
            }

            chunk_table.push(ChunkTableEntry {
                chunk_offset,
                compressed_size: chunk.header.compressed_size,
                original_size: chunk.header.original_size,
            });

            // Free chunk data early for streaming memory efficiency
            chunk.data = Vec::new();
            chunk.parity_shards.clear();
        }

        self.report_progress(96, "Writing chunk index & metadata...");
        let chunk_table_offset = writer.stream_position()?;
        flags |= FLAG_HAS_CHUNK_TABLE;

        writer.write_all(CHUNK_TABLE_MAGIC)?;
        writer.write_all(&(chunk_table.len() as u32).to_le_bytes())?;
        for entry in &chunk_table {
            entry.write(writer)?;
        }

        let index_offset = writer.stream_position()?;
        
        let mut index_bytes = Vec::new();
        Self::write_index_to_buffer(&self.entries, &mut index_bytes)?;
        
        if is_encrypted {
            let key = derived_key.as_ref().unwrap();
            let nonce = crate::crypto::random_nonce();
            let encrypted = encrypt(&index_bytes, key, &nonce)?;
            
            let mut full_index = Vec::with_capacity(NONCE_LEN + encrypted.len());
            full_index.extend_from_slice(&nonce);
            full_index.extend_from_slice(&encrypted);
            
            writer.write_all(&full_index)?;
        } else {
            writer.write_all(&index_bytes)?;
        }

        let metadata_offset = writer.stream_position()?;
        self.write_metadata(writer)?;

        writer.seek(SeekFrom::Start(0))?;
        let final_header = ArchiveHeader {
            flags,
            chunk_count: chunks.len() as u32,
            index_offset,
            metadata_offset,
            chunk_table_offset,
        };
        final_header.write(writer)?;

        Ok(())
    }

    fn write_index_to_buffer(entries: &[FileEntry], buf: &mut Vec<u8>) -> io::Result<()> {
        buf.extend_from_slice(INDEX_MAGIC);
        buf.extend_from_slice(&(entries.len() as u32).to_le_bytes());

        for entry in entries {
            if entry.path.len() > u16::MAX as usize {
                return Err(io::Error::new(io::ErrorKind::InvalidInput, format!("Entry path too long for index: {}", entry.path)));
            }
            buf.extend_from_slice(&(entry.path.len() as u16).to_le_bytes());
            buf.extend_from_slice(entry.path.as_bytes());
            buf.extend_from_slice(&entry.file_size.to_le_bytes());
            buf.extend_from_slice(&(entry.chunk_refs.len() as u32).to_le_bytes());
            
            for &(chunk_idx, offset) in &entry.chunk_refs {
                buf.extend_from_slice(&chunk_idx.to_le_bytes());
                buf.extend_from_slice(&offset.to_le_bytes());
            }

            buf.extend_from_slice(&entry.blake3_hash);
            buf.extend_from_slice(&entry.mtime.to_le_bytes());
            buf.extend_from_slice(&entry.mode.to_le_bytes());
        }

        Ok(())
    }

    fn write_metadata<W: Write>(&self, writer: &mut W) -> io::Result<()> {
        writer.write_all(META_MAGIC)?;
        let created_by = format!("dodazip-{}", env!("CARGO_PKG_VERSION"));
        writer.write_all(&(created_by.len() as u16).to_le_bytes())?;
        writer.write_all(created_by.as_bytes())?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ExtractionSummary {
    pub total: usize,
    pub succeeded: usize,
    pub failed: usize,
    pub damaged_files: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RepairSummary {
    pub total_files: usize,
    pub repaired_files: usize,
    pub unrecoverable_files: Vec<String>,
}

/// Sanitizes an archive relative entry path to prevent directory traversal,
/// Windows device name hijacking (CON, PRN, AUX, NUL, COM1-9, LPT1-9),
/// alternate data streams (:), invalid characters, and trailing spaces/dots.
/// Returns `None` if the path resolves to an empty or unsafe path.
pub fn sanitize_relative_path(raw: &str) -> Option<PathBuf> {
    if raw.contains('\0') {
        return None;
    }

    let mut result = PathBuf::new();

    for raw_part in raw.replace('\\', "/").split('/') {
        let trimmed = raw_part.trim().trim_end_matches('.');
        if trimmed.is_empty() || trimmed == "." || trimmed == ".." {
            continue;
        }

        let mut sanitized: String = trimmed.chars().map(|c| {
            if c < ' ' || c == '<' || c == '>' || c == ':' || c == '"' || c == '/' || c == '\\' || c == '|' || c == '?' || c == '*' {
                '_'
            } else {
                c
            }
        }).collect();

        let stem = sanitized.split('.').next().unwrap_or("").to_ascii_uppercase();
        let is_reserved = matches!(
            stem.as_str(),
            "CON" | "PRN" | "AUX" | "NUL" |
            "COM1" | "COM2" | "COM3" | "COM4" | "COM5" | "COM6" | "COM7" | "COM8" | "COM9" |
            "LPT1" | "LPT2" | "LPT3" | "LPT4" | "LPT5" | "LPT6" | "LPT7" | "LPT8" | "LPT9"
        );

        if is_reserved {
            sanitized = format!("_{}", sanitized);
        }

        if !sanitized.is_empty() && sanitized != "." && sanitized != ".." {
            result.push(sanitized);
        }
    }

    if result.as_os_str().is_empty() {
        None
    } else {
        Some(result)
    }
}

pub struct ArchiveReader<R: Read + Seek> {
    inner: R,
    pub(crate) _header: ArchiveHeader,
    enc_params: Option<EncryptionParams>,
    key: Option<zeroize::Zeroizing<[u8; KEY_LEN]>>,
    password: Option<String>,
    entries: Vec<FileEntry>,
    has_ecc: bool,
    chunk_table: Vec<ChunkTableEntry>,
    cancel_flag: Option<Arc<AtomicBool>>,
}

impl<R: Read + Seek> ArchiveReader<R> {
    pub fn new(mut inner: R, password: Option<&str>) -> Result<Self, ArchiveError> {
        let header = ArchiveHeader::read(&mut inner)?;
        
        let is_encrypted = (header.flags & FLAG_ENCRYPTED) != 0;
        let has_ecc = (header.flags & FLAG_HAS_ECC) != 0;
        
        let (enc_params, key) = if is_encrypted {
            let params = EncryptionParams::read(&mut inner)?;
            
            if let Some(pw) = password {
                let k = derive_key(pw, &params)?;
                (Some(params), Some(k))
            } else {
                return Err(ArchiveError::PasswordRequired);
            }
        } else {
            (None, None)
        };

        let chunk_table = Self::read_chunk_table(&mut inner, header.chunk_table_offset)?;

        inner.seek(SeekFrom::Start(header.index_offset))?;
        
        let entries = if let Some(ref k) = key {
            let mut nonce_bytes = [0u8; NONCE_LEN];
            inner.read_exact(&mut nonce_bytes)?;
            
            let index_end = header.metadata_offset;
            let current_pos = inner.stream_position()?;
            if index_end < current_pos {
                return Err(ArchiveError::InvalidFormat("Invalid metadata offset before index position".into()));
            }
            let encrypted_len = (index_end - current_pos) as usize;
            if encrypted_len > 128 * 1024 * 1024 {
                return Err(ArchiveError::InvalidFormat("Encrypted index length exceeds 128MB limit".into()));
            }
            
            let mut encrypted_index = vec![0u8; encrypted_len];
            inner.read_exact(&mut encrypted_index)?;
            
            let decrypted = decrypt(&encrypted_index, k, &nonce_bytes)
                .map_err(|_| ArchiveError::IncorrectPassword)?;
            
            Self::read_index_from_buffer(&decrypted)?
        } else {
            Self::read_index(&mut inner)?
        };

        Ok(ArchiveReader {
            inner,
            _header: header,
            enc_params,
            key,
            password: password.map(|s| s.to_string()),
            entries,
            has_ecc,
            chunk_table,
            cancel_flag: None,
        })
    }

    pub fn with_cancellation(mut self, flag: Arc<AtomicBool>) -> Self {
        self.cancel_flag = Some(flag);
        self
    }

    fn read_chunk_table(reader: &mut R, table_offset: u64) -> Result<Vec<ChunkTableEntry>, ArchiveError> {
        if table_offset == 0 {
            return Ok(vec![]);
        }

        reader.seek(SeekFrom::Start(table_offset))?;
        
        let mut magic = [0u8; 4];
        reader.read_exact(&mut magic)?;
        if &magic != CHUNK_TABLE_MAGIC {
            return Ok(vec![]);
        }

        let mut buf4 = [0u8; 4];
        reader.read_exact(&mut buf4)?;
        let entry_count = u32::from_le_bytes(buf4) as usize;

        let mut chunk_table = Vec::with_capacity(entry_count);
        for _ in 0..entry_count {
            let entry = ChunkTableEntry::read(reader)?;
            chunk_table.push(entry);
        }

        Ok(chunk_table)
    }

    fn read_index_from_buffer(data: &[u8]) -> Result<Vec<FileEntry>, ArchiveError> {
        let mut cursor = Cursor::new(data);
        read_index_from_reader(&mut cursor)
    }

    fn read_index(reader: &mut R) -> Result<Vec<FileEntry>, ArchiveError> {
        read_index_from_reader(reader)
    }

    pub fn is_encrypted(&self) -> bool {
        self.enc_params.is_some()
    }

    pub fn has_ecc(&self) -> bool {
        self.has_ecc
    }

    pub fn entries(&self) -> &[FileEntry] {
        &self.entries
    }

    pub fn read_file_by_path<P: AsRef<Path>>(&mut self, path: P) -> Result<Vec<u8>, ArchiveError> {
        let path_str = path.as_ref().to_string_lossy();
        let entries_cloned: Vec<FileEntry> = self.entries.iter().cloned().collect();
        for entry in &entries_cloned {
            if entry.path == path_str {
                return self.read_entry_data(entry);
            }
        }
        Err(ArchiveError::InvalidFormat(format!("File not found: {:?}", path.as_ref())))
    }

    pub fn read_file_by_index(&mut self, index: usize) -> Result<Vec<u8>, ArchiveError> {
        if index >= self.entries.len() {
            return Err(ArchiveError::InvalidFormat("File index out of bounds".into()));
        }
        let entry = self.entries[index].clone();
        self.read_entry_data(&entry)
    }

    pub fn extract_all<P: AsRef<Path>>(&mut self, output_dir: P) -> Result<(), ArchiveError> {
        let summary = self.extract_selected_with_progress(output_dir, None, |_, _| {})?;
        if summary.succeeded == 0 && summary.total > 0 {
            return Err(ArchiveError::CorruptedData);
        }
        Ok(())
    }

    pub fn extract_all_with_progress<P: AsRef<Path>, F: FnMut(u32, &str)>(
        &mut self,
        output_dir: P,
        on_progress: F,
    ) -> Result<ExtractionSummary, ArchiveError> {
        self.extract_selected_with_progress(output_dir, None, on_progress)
    }

    pub fn extract_selected_with_progress<P: AsRef<Path>, F: FnMut(u32, &str)>(
        &mut self,
        output_dir: P,
        selected_files: Option<&[String]>,
        mut on_progress: F,
    ) -> Result<ExtractionSummary, ArchiveError> {
        let output_dir = output_dir.as_ref();
        fs::create_dir_all(output_dir)?;

        let mut entries_cloned: Vec<FileEntry> = self.entries.iter().cloned().collect();
        if let Some(selected) = selected_files {
            if !selected.is_empty() {
                entries_cloned.retain(|entry| {
                    let entry_p = entry.path.replace('\\', "/");
                    selected.iter().any(|sel| {
                        let sel_p = sel.replace('\\', "/").trim_end_matches('/').to_string();
                        entry_p == sel_p || entry_p.starts_with(&format!("{}/", sel_p))
                    })
                });
            }
        }

        let total_chunks: usize = entries_cloned.iter().map(|e| e.chunk_refs.len()).sum();
        let mut chunks_done: usize = 0;
        let mut succeeded: usize = 0;
        let mut damaged_files: Vec<String> = Vec::new();

        for entry in &entries_cloned {
            if let Some(ref cancel) = self.cancel_flag {
                if cancel.load(Ordering::Relaxed) {
                    return Err(ArchiveError::Io(io::Error::new(
                        io::ErrorKind::Interrupted,
                        "Extraction cancelled by user",
                    )));
                }
            }

            let clean_rel = match sanitize_relative_path(&entry.path) {
                Some(p) => p,
                None => continue, // Skip illegal or unsafe entries
            };

            let out_path = output_dir.join(&clean_rel);
            
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent)?;
            }

            let file_name = clean_rel.to_string_lossy().to_string();
            let mut file = match File::create(&out_path) {
                Ok(f) => f,
                Err(e) => {
                    damaged_files.push(format!("{} (File create error: {})", file_name, e));
                    continue;
                }
            };
            let mut file_hasher = blake3::Hasher::new();
            let mut file_err: Option<String> = None;

            for &(chunk_idx, _) in &entry.chunk_refs {
                if let Some(ref cancel) = self.cancel_flag {
                    if cancel.load(Ordering::Relaxed) {
                        return Err(ArchiveError::Io(io::Error::new(
                            io::ErrorKind::Interrupted,
                            "Extraction cancelled by user",
                        )));
                    }
                }

                match self.read_and_decompress_chunk(chunk_idx) {
                    Ok(chunk_data) => {
                        file_hasher.update(&chunk_data);
                        if let Err(e) = file.write_all(&chunk_data) {
                            file_err = Some(format!("Disk write error: {}", e));
                            break;
                        }
                    }
                    Err(e) => {
                        file_err = Some(e.to_string());
                        break;
                    }
                }

                chunks_done += 1;
                let pct = if total_chunks > 0 {
                    ((chunks_done as u64 * 100) / total_chunks as u64) as u32
                } else {
                    100
                };
                on_progress(pct.min(99), &format!("Extracting {} ({}/{} chunks)...", file_name, chunks_done, total_chunks));
            }

            if file_err.is_none() {
                if let Err(e) = file.flush() {
                    file_err = Some(format!("Flush error: {}", e));
                }
            }

            if let Some(err) = file_err {
                damaged_files.push(format!("{} (Damage: {})", file_name, err));
            } else {
                let actual_hash = *file_hasher.finalize().as_bytes();
                if actual_hash != entry.blake3_hash {
                    damaged_files.push(format!("{} (Checksum mismatch)", file_name));
                } else {
                    succeeded += 1;
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::PermissionsExt;
                        let _ = fs::set_permissions(&out_path, fs::Permissions::from_mode(entry.mode));
                    }
                    let mtime = std::time::UNIX_EPOCH.checked_add(std::time::Duration::from_nanos(entry.mtime)).unwrap_or(std::time::UNIX_EPOCH);
                    let _ = filetime::set_file_mtime(&out_path, filetime::FileTime::from_system_time(mtime));
                }
            }
        }

        if succeeded == 0 && !damaged_files.is_empty() {
            return Err(ArchiveError::CorruptedData);
        }

        let total = entries_cloned.len();
        if damaged_files.is_empty() {
            on_progress(100, "Extraction complete! All files verified.");
        } else {
            on_progress(100, &format!("Recovery complete: {}/{} files salvaged.", succeeded, total));
        }

        Ok(ExtractionSummary {
            total,
            succeeded,
            failed: damaged_files.len(),
            damaged_files,
        })
    }

    /// Attempt to repair any corrupted chunks in the archive using Reed-Solomon parity
    /// and build a newly reconstructed, healthy archive into `output_writer`.
    pub fn repair_and_rebuild<W: Write + Seek>(
        &mut self,
        output_writer: &mut W,
    ) -> Result<RepairSummary, ArchiveError> {
        let mut builder = ArchiveBuilder::new()
            .with_deduplication(true)
            .with_password(self.password.clone());
        if self.has_ecc {
            builder = builder.with_ecc(Some(EccLevel::Medium));
        }

        let entries_cloned: Vec<FileEntry> = self.entries.iter().cloned().collect();
        let total_files = entries_cloned.len();
        let mut repaired_files = 0;
        let mut unrecoverable_files = Vec::new();

        for entry in &entries_cloned {
            match self.read_entry_data(entry) {
                Ok(data) => {
                    builder.add_data(&data, &entry.path, entry.mtime, entry.mode)?;
                    repaired_files += 1;
                }
                Err(e) => {
                    unrecoverable_files.push(format!("{} ({})", entry.path, e));
                }
            }
        }

        if repaired_files == 0 && total_files > 0 {
            return Err(ArchiveError::CorruptedData);
        }

        builder.build(output_writer)?;

        Ok(RepairSummary {
            total_files,
            repaired_files,
            unrecoverable_files,
        })
    }

    fn read_entry_data(&mut self, entry: &FileEntry) -> Result<Vec<u8>, ArchiveError> {
        let mut result = Vec::with_capacity(std::cmp::min(entry.file_size as usize, 64 * 1024 * 1024));

        let mut chunk_cache: HashMap<u32, Vec<u8>> = HashMap::new();

        for &(chunk_idx, _) in &entry.chunk_refs {
            if !chunk_cache.contains_key(&chunk_idx) {
                let chunk_data = self.read_and_decompress_chunk(chunk_idx)?;
                chunk_cache.insert(chunk_idx, chunk_data);
            }
        }

        for &(chunk_idx, _) in &entry.chunk_refs {
            if let Some(data) = chunk_cache.get(&chunk_idx) {
                result.extend_from_slice(data);
            }
        }

        let actual_hash = blake3_hash(&result);
        if actual_hash != entry.blake3_hash {
            return Err(ArchiveError::HashMismatch);
        }

        Ok(result)
    }

    fn read_and_decompress_chunk(&mut self, chunk_idx: u32) -> Result<Vec<u8>, ArchiveError> {
        let chunk_idx_usize = chunk_idx as usize;

        if chunk_idx_usize < self.chunk_table.len() && self.chunk_table[chunk_idx_usize].chunk_offset > 0 {
            self.inner.seek(SeekFrom::Start(self.chunk_table[chunk_idx_usize].chunk_offset))?;
        } else {
            if chunk_idx >= self._header.chunk_count {
                return Err(ArchiveError::InvalidFormat(format!(
                    "Requested chunk index {} exceeds total chunk count {}",
                    chunk_idx, self._header.chunk_count
                )));
            }
            let first_chunk_offset = (MAGIC_BYTES.len() + ArchiveHeader::SIZE) as u64 + if self.is_encrypted() {
                EncryptionParams::SIZE as u64
            } else {
                0
            };

            self.inner.seek(SeekFrom::Start(first_chunk_offset))?;

            for _ in 0..chunk_idx {
                let header = ChunkHeader::read(&mut self.inner)?;
                self.inner.seek(SeekFrom::Current(header.compressed_size as i64))?;
                if self.has_ecc {
                    Self::skip_ecc_parity(&mut self.inner)?;
                }
            }
        }

        let header = ChunkHeader::read(&mut self.inner)?;
        if header.compressed_size as usize > 32 * 1024 * 1024 {
            return Err(ArchiveError::InvalidFormat(format!("Chunk size {} exceeds 32MB limit", header.compressed_size)));
        }
        if header.original_size as usize > 32 * 1024 * 1024 {
            return Err(ArchiveError::InvalidFormat(format!("Decompressed chunk size {} exceeds 32MB limit", header.original_size)));
        }
        
        let mut stored_data = vec![0u8; header.compressed_size as usize];
        self.inner.read_exact(&mut stored_data)?;

        let (ecc_params, parity_shards) = if self.has_ecc {
            Self::read_ecc_parity(&mut self.inner)?
        } else {
            (None, vec![])
        };

        if self.key.is_some() {
            if stored_data.len() < NONCE_LEN {
                return Err(ArchiveError::InvalidFormat("Encrypted chunk too short".into()));
            }
            let (nonce_bytes, ciphertext) = stored_data.split_at(NONCE_LEN);
            let mut nonce = [0u8; NONCE_LEN];
            nonce.copy_from_slice(nonce_bytes);
            
            let decrypted = decrypt(ciphertext, self.key.as_ref().unwrap(), &nonce);
            
            match decrypted {
                Ok(compressed) => {
                    let decompressed = decompress(
                        &compressed,
                        header.original_size as usize,
                        header.codec,
                    ).map_err(|e| ArchiveError::Compression(e.to_string()));
                    
                    match decompressed {
                        Ok(data) => {
                            let actual_hash = blake3_hash(&data);
                            if actual_hash == header.blake3_hash {
                                return Ok(data);
                            }
                            if ecc_params.is_none() || parity_shards.is_empty() {
                                return Err(ArchiveError::HashMismatch);
                            }
                        }
                        Err(_) => {
                            if ecc_params.is_none() || parity_shards.is_empty() {
                                return Err(ArchiveError::CorruptedData);
                            }
                        }
                    }
                }
                Err(_) => {
                    if ecc_params.is_none() || parity_shards.is_empty() {
                        return Err(ArchiveError::CorruptedData);
                    }
                }
            }
        } else {
            let decompressed = decompress(
                &stored_data,
                header.original_size as usize,
                header.codec,
            ).map_err(|e| ArchiveError::Compression(e.to_string()));
            
            match decompressed {
                Ok(data) => {
                    let actual_hash = blake3_hash(&data);
                    if actual_hash == header.blake3_hash {
                        return Ok(data);
                    }
                    if ecc_params.is_none() || parity_shards.is_empty() {
                        return Err(ArchiveError::HashMismatch);
                    }
                }
                Err(_) => {
                    if ecc_params.is_none() || parity_shards.is_empty() {
                        return Err(ArchiveError::CorruptedData);
                    }
                }
            }
        }

        if ecc_params.is_none() || parity_shards.is_empty() {
            return Err(ArchiveError::CorruptedData);
        }

        let ecc_p = ecc_params.unwrap();
        let level = ecc_p.level;
        let data_shards_count = level.data_shards();
        let parity_shards_count = level.parity_shards();
        let total_shards = level.total_shards();

        let all_shards_from_stored = create_ecc_shards(&stored_data, level)?;
        let regenerated_data_shards: Vec<Vec<u8>> = all_shards_from_stored.iter()
            .take(data_shards_count)
            .map(|s| <WrappedShard as AsRef<[u8]>>::as_ref(s).to_vec())
            .collect();

        let expected_size = header.compressed_size as usize;
        
        for erasure_count in 1..=parity_shards_count.min(data_shards_count) {
            let mut indices_to_erase: Vec<usize> = (0..erasure_count).collect();
            
            'outer: loop {
                let mut shards_for_recovery: Vec<Option<WrappedShard>> = Vec::with_capacity(total_shards);
                
                for i in 0..data_shards_count {
                    if indices_to_erase.contains(&i) {
                        shards_for_recovery.push(None);
                    } else {
                        shards_for_recovery.push(Some(WrappedShard::from(regenerated_data_shards[i].clone())));
                    }
                }
                
                for ps in &parity_shards {
                    shards_for_recovery.push(Some(WrappedShard::from(ps.clone())));
                }
                
                match reconstruct_from_shards(shards_for_recovery, level, expected_size) {
                    Ok(recovered) => {
                        let result = Self::try_decrypt_and_decompress(
                            &recovered,
                            self.key.as_ref().map(|k| &**k),
                            &header,
                        );
                        
                        if let Ok(data) = result {
                            let actual_hash = blake3_hash(&data);
                            if actual_hash == header.blake3_hash {
                                return Ok(data);
                            }
                        }
                    }
                    Err(_) => {}
                }
                
                let mut i = erasure_count - 1;
                loop {
                    if indices_to_erase[i] < data_shards_count - (erasure_count - 1 - i) {
                        indices_to_erase[i] += 1;
                        for j in i + 1..erasure_count {
                            indices_to_erase[j] = indices_to_erase[j - 1] + 1;
                        }
                        break;
                    }
                    if i == 0 {
                        break 'outer;
                    }
                    i -= 1;
                }
            }
        }

        Err(ArchiveError::HashMismatch)
    }

    fn try_decrypt_and_decompress(
        data: &[u8],
        key: Option<&[u8; KEY_LEN]>,
        header: &ChunkHeader,
    ) -> Result<Vec<u8>, ArchiveError> {
        let to_decompress = if let Some(k) = key {
            if data.len() < NONCE_LEN {
                return Err(ArchiveError::InvalidFormat("Encrypted chunk too short".into()));
            }
            let (nonce_bytes, ciphertext) = data.split_at(NONCE_LEN);
            let mut nonce = [0u8; NONCE_LEN];
            nonce.copy_from_slice(nonce_bytes);
            decrypt(ciphertext, k, &nonce)?
        } else {
            data.to_vec()
        };

        decompress(
            &to_decompress,
            header.original_size as usize,
            header.codec,
        ).map_err(|e| ArchiveError::Compression(e.to_string()))
    }

    fn skip_ecc_parity<S: Read + Seek>(reader: &mut S) -> Result<(), ArchiveError> {
        let mut magic = [0u8; 4];
        reader.read_exact(&mut magic)?;
        if &magic != ECC_PARITY_MAGIC {
            return Err(ArchiveError::InvalidFormat("Expected ECC parity magic".into()));
        }
        
        let _ecc_params = EccParams::read(reader)?;
        
        let mut buf4 = [0u8; 4];
        reader.read_exact(&mut buf4)?;
        let num_parity = u32::from_le_bytes(buf4) as usize;
        
        for _ in 0..num_parity {
            reader.read_exact(&mut buf4)?;
            let shard_size = u32::from_le_bytes(buf4) as i64;
            reader.seek(SeekFrom::Current(shard_size))?;
        }
        
        Ok(())
    }

    fn read_ecc_parity<S: Read + Seek>(reader: &mut S) -> Result<(Option<EccParams>, Vec<Vec<u8>>), ArchiveError> {
        let mut magic = [0u8; 4];
        match reader.read_exact(&mut magic) {
            Ok(_) => {}
            Err(_) => return Ok((None, vec![])),
        }
        
        if &magic != ECC_PARITY_MAGIC {
            return Ok((None, vec![]));
        }
        
        let ecc_params = EccParams::read(reader)?;
        
        let mut buf4 = [0u8; 4];
        reader.read_exact(&mut buf4)?;
        let num_parity = u32::from_le_bytes(buf4) as usize;
        if num_parity > 1024 {
            return Err(ArchiveError::InvalidFormat("Number of parity shards exceeds limit".into()));
        }
        
        let mut parity_shards = Vec::with_capacity(num_parity);
        
        for _ in 0..num_parity {
            reader.read_exact(&mut buf4)?;
            let shard_size = u32::from_le_bytes(buf4) as usize;
            if shard_size > 32 * 1024 * 1024 {
                return Err(ArchiveError::InvalidFormat("Parity shard size exceeds limit".into()));
            }
            
            let mut shard = vec![0u8; shard_size];
            reader.read_exact(&mut shard)?;
            
            parity_shards.push(shard);
        }
        
        Ok((Some(ecc_params), parity_shards))
    }

    pub fn list_files(&self) {
        println!("{:<60} {:>12} {:>10}", "Path", "Size", "Chunks");
        println!("{}", "-".repeat(85));
        
        for entry in &self.entries {
            println!(
                "{:<60} {:>12} {:>10}",
                entry.path,
                entry.file_size,
                entry.chunk_refs.len()
            );
        }
    }
}

/// Split an existing archive into volume files (.001, .002, ...).
/// Each volume is at most `max_bytes` bytes.
/// Volumes are named sequentially: `<filename>.001`, `<filename>.002`, etc.
/// Temporary files are used to avoid data loss, and the original file is safely removed
/// only after all volumes have been fully written and flushed.
pub fn split_archive_into_volumes(archive_path: &Path, max_bytes: u64) -> Result<Vec<PathBuf>, ArchiveError> {
    let min_allowed = (ArchiveHeader::SIZE + 8) as u64 + 1024;
    if max_bytes < min_allowed {
        return Err(ArchiveError::InvalidFormat(
            format!("Volume size {} too small (minimum {} bytes)", max_bytes, min_allowed),
        ));
    }

    let mut source = File::open(archive_path)?;
    let source_len = source.metadata()?.len();

    if source_len == 0 {
        return Err(ArchiveError::InvalidFormat("Source archive is empty".to_string()));
    }

    // If source file already fits in one volume, nothing to split
    if source_len <= max_bytes {
        return Ok(vec![archive_path.to_path_buf()]);
    }

    let parent_dir = archive_path.parent().unwrap_or_else(|| Path::new("."));
    let file_name = archive_path.file_name().unwrap_or_default().to_string_lossy();

    let mut volume_paths = Vec::new();
    let mut temp_paths = Vec::new();
    let mut volume_index = 1u32;
    let mut offset = 0u64;

    let mut chunk = vec![0u8; 64 * 1024];

    while offset < source_len {
        let vol_name = format!("{}.{:03}", file_name, volume_index);
        let vol_path = parent_dir.join(&vol_name);
        let temp_vol_path = parent_dir.join(format!("{}.{:03}.tmp", file_name, volume_index));

        let remaining = source_len - offset;
        let vol_size = remaining.min(max_bytes);

        let mut out = File::create(&temp_vol_path)?;
        let mut written = 0u64;
        while written < vol_size {
            let to_read = chunk.len().min((vol_size - written) as usize);
            let n = source.read(&mut chunk[..to_read])?;
            if n == 0 {
                drop(out);
                let _ = fs::remove_file(&temp_vol_path);
                for p in &temp_paths {
                    let _ = fs::remove_file(p);
                }
                return Err(ArchiveError::Io(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    format!("Premature EOF while reading source at offset {}", offset),
                )));
            }
            out.write_all(&chunk[..n])?;
            written += n as u64;
            offset += n as u64;
        }
        out.flush()?;
        drop(out);

        temp_paths.push(temp_vol_path);
        volume_paths.push(vol_path);
        volume_index += 1;
    }

    drop(source);

    // Atomically rename temp files to final volume paths (with copy fallback)
    for (temp_p, final_p) in temp_paths.iter().zip(volume_paths.iter()) {
        if let Err(_) = fs::rename(temp_p, final_p) {
            fs::copy(temp_p, final_p)?;
            let _ = fs::remove_file(temp_p);
        }
    }

    // Once all volumes are safely on disk, remove the original monolithic archive
    let _ = fs::remove_file(archive_path);

    Ok(volume_paths)
}

/// Rejoin sequential volume files (.001, .002, ...) into a single archive.
pub fn join_volumes(first_volume: &Path, output_path: &Path) -> Result<PathBuf, ArchiveError> {
    let parent_dir = first_volume.parent().unwrap_or_else(|| Path::new("."));
    let first_name = first_volume.file_name().unwrap_or_default().to_string_lossy();

    // Determine the base prefix: e.g. "archive.dzip.001" -> "archive.dzip"
    let base_prefix = if let Some(stripped) = first_name.strip_suffix(".001") {
        stripped
    } else {
        return Err(ArchiveError::InvalidFormat(
            format!("First volume must end in .001, got: {}", first_name),
        ));
    };

    let temp_output = parent_dir.join(format!("{}.join.tmp", base_prefix));
    let mut out = File::create(&temp_output)?;
    let mut volume_index = 1u32;
    let mut buf = vec![0u8; 64 * 1024];

    loop {
        let vol_name = format!("{}.{:03}", base_prefix, volume_index);
        let vol_path = parent_dir.join(&vol_name);

        if !vol_path.exists() {
            if volume_index == 1 {
                drop(out);
                let _ = fs::remove_file(&temp_output);
                return Err(ArchiveError::InvalidFormat(format!("First volume not found: {}", vol_path.display())));
            }
            // Reached end of consecutive volumes
            break;
        }

        let mut vol_file = match File::open(&vol_path) {
            Ok(f) => f,
            Err(e) => {
                drop(out);
                let _ = fs::remove_file(&temp_output);
                return Err(ArchiveError::Io(e));
            }
        };

        loop {
            let n = match vol_file.read(&mut buf) {
                Ok(n) => n,
                Err(e) => {
                    drop(out);
                    let _ = fs::remove_file(&temp_output);
                    return Err(ArchiveError::Io(e));
                }
            };
            if n == 0 { break; }
            if let Err(e) = out.write_all(&buf[..n]) {
                drop(out);
                let _ = fs::remove_file(&temp_output);
                return Err(ArchiveError::Io(e));
            }
        }

        volume_index += 1;
    }

    if let Err(e) = out.flush() {
        drop(out);
        let _ = fs::remove_file(&temp_output);
        return Err(ArchiveError::Io(e));
    }
    drop(out);

    // Verify reconstructed file starts with DodaZIP magic or valid archive data
    let mut check_file = match File::open(&temp_output) {
        Ok(f) => f,
        Err(e) => {
            let _ = fs::remove_file(&temp_output);
            return Err(ArchiveError::Io(e));
        }
    };
    let mut magic = [0u8; 8];
    let n = check_file.read(&mut magic)?;
    drop(check_file);

    if n < 8 {
        let _ = fs::remove_file(&temp_output);
        return Err(ArchiveError::InvalidFormat("Reconstructed archive too short".into()));
    }
    if base_prefix.to_lowercase().ends_with(".dzip") && &magic != MAGIC_BYTES {
        let _ = fs::remove_file(&temp_output);
        return Err(ArchiveError::InvalidFormat("Reconstructed file does not have valid DodaZip header magic".into()));
    }

    if let Err(_) = fs::rename(&temp_output, output_path) {
        fs::copy(&temp_output, output_path)?;
        let _ = fs::remove_file(&temp_output);
    }
    Ok(output_path.to_path_buf())
}

/// Securely delete a file by overwriting it before unlinking.
/// Performs 3 passes: zeros, ones, random.
pub fn secure_delete(path: &Path) -> Result<(), ArchiveError> {
    use rand::RngCore;

    let len = fs::metadata(path)?.len();
    if len == 0 {
        fs::remove_file(path)?;
        return Ok(());
    }

    // Pass 1: zeros
    overwrite_file(path, &vec![0u8; 4096])?;
    // Pass 2: ones
    overwrite_file(path, &vec![0xFFu8; 4096])?;
    // Pass 3: random
    let mut random_buf = vec![0u8; 4096];
    rand::thread_rng().fill_bytes(&mut random_buf);
    overwrite_file(path, &random_buf)?;

    // Rename to a random name before unlinking
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let mut rng = rand::thread_rng();
    let mut random_name: String = (0..12).map(|_| {
        const CHARS: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";
        CHARS[(rng.next_u32() as usize) % CHARS.len()] as char
    }).collect();
    let mut random_path = parent.join(&random_name);
    while random_path.exists() {
        random_name.push('_');
        random_path = parent.join(&random_name);
    }
    if let Err(e) = fs::rename(path, &random_path) {
        fs::remove_file(path).map_err(|del_err| {
            ArchiveError::Io(std::io::Error::new(
                std::io::ErrorKind::Other,
                format!("Failed to delete shred target: {} (rename failed: {})", del_err, e),
            ))
        })?;
    } else {
        fs::remove_file(&random_path).map_err(|e| {
            ArchiveError::Io(std::io::Error::new(
                std::io::ErrorKind::Other,
                format!("Failed to delete shredded temp file {}: {}", random_path.display(), e),
            ))
        })?;
    }

    Ok(())
}

fn overwrite_file(path: &Path, pattern: &[u8]) -> Result<(), ArchiveError> {
    let len = fs::metadata(path)?.len();
    let mut file = fs::OpenOptions::new().write(true).open(path)?;
    let mut remaining = len;
    while remaining > 0 {
        let to_write = pattern.len().min(remaining as usize);
        file.write_all(&pattern[..to_write])?;
        remaining -= to_write as u64;
    }
    file.sync_all()?;
    Ok(())
}

/// Check if we're in portable mode (marker file exists or running from removable media).
pub fn is_portable_mode() -> bool {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            if parent.join("portable.flag").exists()
                || parent.join("portable.dat").exists()
                || parent.join("portable").exists()
            {
                return true;
            }
        }
        let path_str = exe.to_string_lossy().to_lowercase();
        // Check for common removable media paths on Unix
        if path_str.contains("/media/") || path_str.contains("/mnt/")
            || path_str.contains("/run/media/") || path_str.contains("/volumes/")
        {
            return true;
        }
    }
    false
}

/// Get config directory respecting portable mode.
pub fn get_config_dir() -> PathBuf {
    if is_portable_mode() {
        if let Ok(exe) = std::env::current_exe() {
            if let Some(parent) = exe.parent() {
                return parent.join("config");
            }
        }
    }
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("dodazip")
}

pub fn benchmark_compression(data: &[u8]) {
    use std::time::Instant;

    println!("=== Compression Benchmark ===");
    println!("Data size: {} bytes\n", data.len());

    let levels = [
        (CompressionLevel::Fast, "Fast"),
        (CompressionLevel::Balanced, "Balanced"),
        (CompressionLevel::Maximum, "Maximum"),
    ];

    for &(level, name) in &levels {
        let start = Instant::now();
        let compressed = compress(data, Codec::Zstd, level).unwrap();
        let compress_time = start.elapsed();

        let start = Instant::now();
        let _decompressed = decompress(&compressed, data.len(), Codec::Zstd).unwrap();
        let decompress_time = start.elapsed();

        let ratio = if compressed.is_empty() {
            1.0
        } else {
            data.len() as f64 / compressed.len() as f64
        };
        let space_saving = if data.is_empty() {
            0.0
        } else {
            100.0 - (compressed.len() as f64 / data.len() as f64 * 100.0)
        };

        println!("{} (Zstd):", name);
        println!("  Compressed: {} bytes", compressed.len());
        println!("  Ratio: {:.2}x", ratio);
        println!("  Space saving: {:.1}%", space_saving);
        println!("  Compress time: {:?}", compress_time);
        println!("  Decompress time: {:?}", decompress_time);
        println!();
    }
}

fn read_index_from_reader<R: Read>(reader: &mut R) -> Result<Vec<FileEntry>, ArchiveError> {
    let mut magic = [0u8; 4];
    reader.read_exact(&mut magic)?;
    if &magic != INDEX_MAGIC {
        return Err(ArchiveError::InvalidFormat("Invalid index magic".into()));
    }

    let mut buf = [0u8; 4];
    reader.read_exact(&mut buf)?;
    let entry_count = u32::from_le_bytes(buf) as usize;

    let mut entries = Vec::with_capacity(entry_count.min(100_000));

    for _ in 0..entry_count {
        let mut buf2 = [0u8; 2];
        reader.read_exact(&mut buf2)?;
        let path_len = u16::from_le_bytes(buf2) as usize;
        if path_len > 4096 {
            return Err(ArchiveError::InvalidFormat("Excessive file path length in index".into()));
        }

        let mut path_bytes = vec![0u8; path_len];
        reader.read_exact(&mut path_bytes)?;
        let path = String::from_utf8_lossy(&path_bytes).to_string();

        let mut buf8 = [0u8; 8];
        reader.read_exact(&mut buf8)?;
        let file_size = u64::from_le_bytes(buf8);

        let mut buf4 = [0u8; 4];
        reader.read_exact(&mut buf4)?;
        let chunk_refs_count = u32::from_le_bytes(buf4) as usize;

        let mut chunk_refs = Vec::with_capacity(chunk_refs_count.min(100_000));
        for _ in 0..chunk_refs_count {
            reader.read_exact(&mut buf4)?;
            let chunk_idx = u32::from_le_bytes(buf4);

            reader.read_exact(&mut buf8)?;
            let offset = u64::from_le_bytes(buf8);

            chunk_refs.push((chunk_idx, offset));
        }

        let mut hash = [0u8; 32];
        reader.read_exact(&mut hash)?;

        reader.read_exact(&mut buf8)?;
        let mtime = u64::from_le_bytes(buf8);

        reader.read_exact(&mut buf4)?;
        let mode = u32::from_le_bytes(buf4);

        entries.push(FileEntry {
            path,
            file_size,
            chunk_refs,
            blake3_hash: hash,
            mtime,
            mode,
        });
    }

    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::RngCore;

    #[test]
    fn test_multi_directory_entries_preserved() {
        let temp_dir = tempfile::tempdir().unwrap();
        let dir_a = temp_dir.path().join("dir_a");
        let dir_b = temp_dir.path().join("dir_b");
        fs::create_dir(&dir_a).unwrap();
        fs::create_dir(&dir_b).unwrap();

        fs::write(dir_a.join("file1.txt"), b"Hello from A").unwrap();
        fs::write(dir_b.join("file2.txt"), b"Hello from B").unwrap();

        let mut builder = ArchiveBuilder::new();
        builder.add_directory(&dir_a, None).unwrap();
        builder.add_directory(&dir_b, None).unwrap();

        let paths: Vec<String> = builder.entries.iter().map(|e| e.path.clone()).collect();
        assert!(paths.iter().any(|p| p == "dir_a/file1.txt"), "dir_a/file1.txt should be present, got: {:?}", paths);
        assert!(paths.iter().any(|p| p == "dir_b/file2.txt"), "dir_b/file2.txt should be present, got: {:?}", paths);
        assert_eq!(builder.entries.len(), 2, "Both directory entries should be retained");

        // Verify extraction preserves directory hierarchy
        let archive_path = temp_dir.path().join("multi_dir.dzip");
        {
            let mut writer = io::BufWriter::new(File::create(&archive_path).unwrap());
            builder.build(&mut writer).unwrap();
        }

        let extract_out = temp_dir.path().join("extracted");
        {
            let file = File::open(&archive_path).unwrap();
            let mut reader = io::BufReader::new(file);
            let mut archive = ArchiveReader::new(&mut reader, None).unwrap();
            archive.extract_all(&extract_out).unwrap();
        }

        assert!(extract_out.join("dir_a").join("file1.txt").exists(), "dir_a/file1.txt should be extracted");
        assert!(extract_out.join("dir_b").join("file2.txt").exists(), "dir_b/file2.txt should be extracted");
    }

    #[test]
    fn test_split_and_join_volumes_roundtrip() {
        let temp_dir = tempfile::tempdir().unwrap();
        let source_file = temp_dir.path().join("test_data.bin");
        let mut test_payload = vec![0u8; 32 * 1024]; // 32 KB payload
        rand::thread_rng().fill_bytes(&mut test_payload);
        fs::write(&source_file, &test_payload).unwrap();

        let archive_path = temp_dir.path().join("test_archive.dzip");
        {
            let out_file = File::create(&archive_path).unwrap();
            let mut writer = io::BufWriter::new(out_file);
            let mut builder = ArchiveBuilder::new();
            builder.add_file(&source_file, Some("payload.bin")).unwrap();
            builder.build(&mut writer).unwrap();
        }

        assert!(archive_path.exists());
        let original_size = fs::metadata(&archive_path).unwrap().len();

        // Split into 5 KB chunks
        let volumes = split_archive_into_volumes(&archive_path, 5 * 1024).unwrap();
        assert!(volumes.len() >= 2, "Expected multiple split volumes, got {}", volumes.len());
        assert!(!archive_path.exists(), "Source archive should be replaced after split");

        // First volume is .001
        let first_vol = &volumes[0];
        assert!(first_vol.to_string_lossy().ends_with(".001"));

        // Join back
        let joined_path = temp_dir.path().join("joined.dzip");
        join_volumes(first_vol, &joined_path).unwrap();
        assert!(joined_path.exists());
        assert_eq!(fs::metadata(&joined_path).unwrap().len(), original_size);

        // Read and verify archive content
        let file = File::open(&joined_path).unwrap();
        let mut reader = io::BufReader::new(file);
        let mut archive = ArchiveReader::new(&mut reader, None).unwrap();
        assert_eq!(archive.entries().len(), 1);
        let data = archive.read_file_by_index(0).unwrap();
        assert_eq!(data, test_payload);
    }

    #[test]
    fn test_encrypted_archive_password_validation() {
        let temp_dir = tempfile::tempdir().unwrap();
        let source_file = temp_dir.path().join("secret.txt");
        fs::write(&source_file, b"top secret confidential information").unwrap();

        let archive_path = temp_dir.path().join("encrypted.dzip");
        {
            let out_file = File::create(&archive_path).unwrap();
            let mut writer = io::BufWriter::new(out_file);
            let mut builder = ArchiveBuilder::new()
                .with_password(Some("CorrectHorseBatteryStaple".to_string()));
            builder.add_file(&source_file, Some("secret.txt")).unwrap();
            builder.build(&mut writer).unwrap();
        }

        // Test 1: No password provided -> ArchiveError::PasswordRequired
        {
            let file = File::open(&archive_path).unwrap();
            let mut reader = io::BufReader::new(file);
            let err = ArchiveReader::new(&mut reader, None).err().unwrap();
            match err {
                ArchiveError::PasswordRequired => {}
                other => panic!("Expected PasswordRequired, got {:?}", other),
            }
        }

        // Test 2: Wrong password provided -> ArchiveError::IncorrectPassword
        {
            let file = File::open(&archive_path).unwrap();
            let mut reader = io::BufReader::new(file);
            let err = ArchiveReader::new(&mut reader, Some("WrongPassword123!")).err().unwrap();
            match err {
                ArchiveError::IncorrectPassword => {
                    assert_eq!(err.to_string(), "Incorrect password. Please verify and try again.");
                }
                other => panic!("Expected IncorrectPassword, got {:?}", other),
            }
        }

        // Test 3: Correct password -> Successfully opens & decrypts payload
        {
            let file = File::open(&archive_path).unwrap();
            let mut reader = io::BufReader::new(file);
            let mut archive = ArchiveReader::new(&mut reader, Some("CorrectHorseBatteryStaple")).unwrap();
            assert_eq!(archive.entries().len(), 1);
            let data = archive.read_file_by_index(0).unwrap();
            assert_eq!(data, b"top secret confidential information");
        }
    }

    #[test]
    fn test_salvage_and_repair_archive() {
        let temp_dir = tempfile::tempdir().unwrap();
        let file1 = temp_dir.path().join("doc1.txt");
        let file2 = temp_dir.path().join("doc2.txt");
        fs::write(&file1, b"Important business document 1").unwrap();
        fs::write(&file2, b"Important business document 2").unwrap();

        let archive_path = temp_dir.path().join("corrupted_demo.dzip");
        {
            let out_file = File::create(&archive_path).unwrap();
            let mut writer = io::BufWriter::new(out_file);
            let mut builder = ArchiveBuilder::new()
                .with_ecc(Some(EccLevel::Medium));
            builder.add_file(&file1, Some("doc1.txt")).unwrap();
            builder.add_file(&file2, Some("doc2.txt")).unwrap();
            builder.build(&mut writer).unwrap();
        }

        // Test repair_and_rebuild
        let repaired_path = temp_dir.path().join("repaired.dzip");
        {
            let file = File::open(&archive_path).unwrap();
            let mut reader = io::BufReader::new(file);
            let mut archive = ArchiveReader::new(&mut reader, None).unwrap();
            let mut rep_file = File::create(&repaired_path).unwrap();
            let summary = archive.repair_and_rebuild(&mut rep_file).unwrap();
            assert_eq!(summary.total_files, 2);
            assert_eq!(summary.repaired_files, 2);
            assert!(summary.unrecoverable_files.is_empty());
        }

        // Test extracting from repaired archive
        let extract_out = temp_dir.path().join("extracted_repaired");
        {
            let file = File::open(&repaired_path).unwrap();
            let mut reader = io::BufReader::new(file);
            let mut archive = ArchiveReader::new(&mut reader, None).unwrap();
            let summary = archive.extract_all_with_progress(&extract_out, |_, _| {}).unwrap();
            assert_eq!(summary.total, 2);
            assert_eq!(summary.succeeded, 2);
            assert_eq!(summary.failed, 0);
        }

        assert_eq!(fs::read(extract_out.join("doc1.txt")).unwrap(), b"Important business document 1");
        assert_eq!(fs::read(extract_out.join("doc2.txt")).unwrap(), b"Important business document 2");
    }

    #[test]
    fn test_sanitize_relative_path() {
        // Normal relative paths
        assert_eq!(sanitize_relative_path("foo/bar/baz.txt").unwrap(), PathBuf::from("foo/bar/baz.txt"));
        assert_eq!(sanitize_relative_path("foo\\bar\\baz.txt").unwrap(), PathBuf::from("foo/bar/baz.txt"));

        // Traversal attempts
        assert_eq!(sanitize_relative_path("../../etc/passwd").unwrap(), PathBuf::from("etc/passwd"));
        assert_eq!(sanitize_relative_path("..\\..\\windows\\system32").unwrap(), PathBuf::from("windows/system32"));
        assert!(sanitize_relative_path("..").is_none());
        assert!(sanitize_relative_path("../..").is_none());
        assert!(sanitize_relative_path("/").is_none());
        assert!(sanitize_relative_path("\\").is_none());

        // Windows reserved device names (CON, PRN, AUX, NUL, COM1-9, LPT1-9)
        assert_eq!(sanitize_relative_path("con.txt").unwrap(), PathBuf::from("_con.txt"));
        assert_eq!(sanitize_relative_path("PRN").unwrap(), PathBuf::from("_PRN"));
        assert_eq!(sanitize_relative_path("aux.c").unwrap(), PathBuf::from("_aux.c"));
        assert_eq!(sanitize_relative_path("nul").unwrap(), PathBuf::from("_nul"));
        assert_eq!(sanitize_relative_path("com1.log").unwrap(), PathBuf::from("_com1.log"));
        assert_eq!(sanitize_relative_path("dir/lpt9.bin").unwrap(), PathBuf::from("dir/_lpt9.bin"));

        // NTFS alternate data streams and invalid characters
        assert_eq!(sanitize_relative_path("file.txt:stream").unwrap(), PathBuf::from("file.txt_stream"));
        assert_eq!(sanitize_relative_path("foo<bar>?*").unwrap(), PathBuf::from("foo_bar___"));

        // Trailing dots and spaces
        assert_eq!(sanitize_relative_path("foo. /bar. ").unwrap(), PathBuf::from("foo/bar"));

        // Null bytes
        assert!(sanitize_relative_path("foo\0bar.txt").is_none());
    }
}
