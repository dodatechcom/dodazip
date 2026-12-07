import React, { useState, useEffect, useRef } from 'react'
import { safeInvoke as invoke, safeListen as listen, safePickDirectory, safePickArchiveOrFile } from '../utils/tauriBridge'
import { Message } from './Message'
import { IconDzip, IconZip, IconSevenZ, IconVolume, IconShieldOk } from './Icons'
import { getPathBaseName, getParentPath, joinPath } from '../utils/helpers'

export interface CompressModalProps {
  isOpen: boolean
  onClose: () => void
  selectedFiles: string[]
  currentDir: string
  onSuccess?: (outputPath: string) => void
  vaultMode?: boolean
}

const FORMAT_OPTIONS = [
  { ext: '.dzip',    label: '.dzip',    badge: 'Vault', color: '#2563eb' },
  { ext: '.zip',     label: '.zip',     badge: 'Universal', color: '#0891b2' },
  { ext: '.7z',      label: '.7z',      badge: 'High Ratio', color: '#7c3aed' },
  { ext: '.tar.br',  label: '.tar.br',  badge: 'Brotli', color: '#ea580c' },
  { ext: '.tar.zst', label: '.tar.zst', badge: 'Zstd', color: '#0d9488' },
]

/** Computes an intuitive default archive file path based on selected target(s) and current directory */
function computeDefaultArchivePath(selectedFiles: string[], currentDir: string, ext: string = '.dzip'): string {
  if (selectedFiles && selectedFiles.length > 0) {
    const rawPath = selectedFiles[0]
    const base = getPathBaseName(rawPath)
    const stem = base
      .replace(/\.tar\.(gz|bz2|xz|br|zst|lz4)$/i, '')
      .replace(/\.(dzip|zip|7z|rar|tar|gz|bz2|xz|br|zst|lz4)$/i, '')
      .replace(/\.[a-zA-Z0-9_-]+$/i, '') || base
    const parent = getParentPath(rawPath) || currentDir
    return parent ? joinPath(parent, `${stem}${ext}`) : `${stem}${ext}`
  }

  if (currentDir) {
    return joinPath(currentDir, `archive${ext}`)
  }

  return `archive${ext}`
}

export const CompressModal: React.FC<CompressModalProps> = ({
  isOpen,
  onClose,
  selectedFiles,
  currentDir,
  onSuccess,
  vaultMode = false,
}) => {
  const [targets, setTargets] = useState<string[]>(selectedFiles)
  const [outputPath, setOutputPath] = useState('')
  const [compression, setCompression] = useState('balanced')
  const [password, setPassword] = useState('')
  const [showPassword, setShowPassword] = useState(false)
  const [usePassword, setUsePassword] = useState(false)

  // Self-Healing is ON by default for .dzip as requested!
  const [useEcc, setUseEcc] = useState(true)
  const [eccLevel, setEccLevel] = useState<'low' | 'high'>('low')

  const [splitPreset, setSplitPreset] = useState<string>('none')
  const [respectGitignore, setRespectGitignore] = useState<boolean>(false)
  const [pwStrength, setPwStrength] = useState<{ score: number; crack_time: string; warning?: string | null } | null>(null)
  const [busy, setBusy] = useState(false)
  const [message, setMessage] = useState('')
  const [msgType, setMsgType] = useState<'info' | 'success' | 'error'>('info')
  const [progress, setProgress] = useState(0)
  const [statusStage, setStatusStage] = useState('')

  // Reset or initialize state whenever modal opens or targets change
  useEffect(() => {
    if (isOpen) {
      setTargets(selectedFiles)
      setOutputPath(computeDefaultArchivePath(selectedFiles, currentDir, '.dzip'))
      setBusy(false)
      setMessage('')
      setProgress(0)
      setStatusStage('')
      setUsePassword(Boolean(vaultMode))
      setPassword('')
      setPwStrength(null)
      setRespectGitignore(false)
      setUseEcc(true) // Default ON for .dzip!
      setEccLevel('low')
    }
  }, [isOpen, selectedFiles, currentDir, vaultMode])

  useEffect(() => {
    if (!isOpen) return
    const unlisten = listen<any>('compress_progress', (e) => {
      if (typeof e.payload === 'number') {
        setProgress(e.payload)
      } else if (e.payload && typeof e.payload === 'object') {
        if (typeof e.payload.percent === 'number') {
          setProgress(e.payload.percent)
        }
        if (typeof e.payload.stage === 'string') {
          setStatusStage(e.payload.stage)
        }
      }
    })
    return () => { unlisten.then(fn => fn()) }
  }, [isOpen])

  const handleCancelOperation = async () => {
    if (busy) {
      try {
        await invoke('cancel_compression')
        showMsg('Cancelling compression...', 'info')
        setStatusStage('Cancelling...')
      } catch (e) {
        console.warn('Cancel error:', e)
      }
    } else {
      onClose()
    }
  }

  const timerRef = useRef<number | null>(null)
  useEffect(() => {
    return () => {
      if (timerRef.current) {
        window.clearTimeout(timerRef.current)
      }
    }
  }, [])

  // Keyboard navigation: Enter to compress, Escape to close or cancel
  useEffect(() => {
    if (!isOpen) return
    const handleKey = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null
      const isPasswordInput = target instanceof HTMLInputElement && target.name === 'password'
      const isOtherInteractive = Boolean(target && (
        target.tagName === 'BUTTON' ||
        target.tagName === 'TEXTAREA' ||
        target.tagName === 'SELECT'
      ))
      if (e.key === 'Escape') {
        e.preventDefault()
        handleCancelOperation()
      } else if (e.key === 'Enter' && !busy && !isPasswordInput && !isOtherInteractive) {
        if (target instanceof HTMLInputElement || target === document.body) {
          e.preventDefault()
          handleCompress()
        }
      }
    }
    window.addEventListener('keydown', handleKey)
    return () => window.removeEventListener('keydown', handleKey)
  }, [isOpen, outputPath, compression, usePassword, password, useEcc, eccLevel, splitPreset, busy, targets, vaultMode, onClose])

  useEffect(() => {
    if (!usePassword || !password) {
      setPwStrength(null)
      return
    }
    let cancelled = false
    invoke<{ score: number; crack_time: string; warning?: string | null }>('check_password_strength', { password })
      .then((res) => { if (!cancelled) setPwStrength(res) })
      .catch(() => {})
    return () => { cancelled = true }
  }, [password, usePassword])

  if (!isOpen) return null

  const showMsg = (text: string, type: 'info' | 'success' | 'error' = 'info') => {
    setMessage(text); setMsgType(type)
  }

  const getSplitBytes = (): number | null => {
    switch (splitPreset) {
      case 'discord': return 24 * 1024 * 1024
      case 'email': return 20 * 1024 * 1024
      case 'fat32': return 4000 * 1024 * 1024
      default: return null
    }
  }

  const currentFmt = outputPath.match(/\.(dzip|zip|7z|rar|tar\.gz|tar\.bz2|tar\.xz|tar\.br|tar\.zst|tar\.lz4|tar|gz|bz2|xz|br|zst|lz4)$/i)?.[0]?.toLowerCase() || '.dzip'
  const isDzip = currentFmt === '.dzip'

  const handleFormatChange = (fmt: string) => {
    let base = outputPath
      .replace(/\.tar\.(gz|bz2|xz|br|zst|lz4)$/i, '')
      .replace(/\.(dzip|zip|7z|rar|tar|gz|bz2|xz|br|zst|lz4)$/i, '')
    if (!base.trim()) {
      base = computeDefaultArchivePath(targets, currentDir, '').replace(/\.(dzip|zip|7z|rar|tar|gz|bz2|xz|br|zst|lz4)$/i, '')
    }
    setOutputPath(base + fmt)
    if (fmt !== '.dzip' && fmt !== '.zip') {
      setUsePassword(false)
      setPassword('')
    }
  }

  const handleBrowseFolder = async () => {
    const parent = outputPath.includes('/') || outputPath.includes('\\')
      ? getParentPath(outputPath) || currentDir
      : currentDir
    const dir = await safePickDirectory(parent)
    if (dir) {
      const fileName = getPathBaseName(outputPath) || (`archive${currentFmt}`)
      setOutputPath(joinPath(dir, fileName))
    }
  }

  const handleCompress = async () => {
    if (!outputPath.trim()) { showMsg('Specify an output file path', 'error'); return }
    if (targets.length === 0) {
      showMsg('Please select or choose at least one file or folder to compress.', 'error')
      return
    }
    if (vaultMode && (!usePassword || !password.trim())) {
      showMsg('Please specify a master password to seal your DodaZIP Vault.', 'error')
      return
    }
    setBusy(true); setProgress(0); setStatusStage('Preparing compression engine...')
    try {
      await invoke('compress_files', {
        inputs: targets,
        output: outputPath,
        options: {
          codec: compression === 'max' ? 'lzma2' : compression === 'fast' ? 'lz4' : 'zstd',
          level: compression === 'max' ? 'maximum' : compression === 'fast' ? 'fast' : 'balanced',
          dedup: true,
          password: usePassword && password.trim() ? password : null,
          ecc_level: useEcc && isDzip ? eccLevel : null,
          split_size: getSplitBytes(),
          respect_gitignore: respectGitignore,
        },
      })
      setProgress(100)
      setStatusStage('Archive created successfully!')
      showMsg('Archive created successfully!', 'success')
      timerRef.current = window.setTimeout(() => {
        if (onSuccess) onSuccess(outputPath)
        onClose()
      }, 500)
    } catch (error) {
      const errStr = String(error)
      if (errStr.toLowerCase().includes('cancel')) {
        showMsg('Compression cancelled by user.', 'info')
      } else {
        showMsg(`Compression failed: ${error}`, 'error')
      }
      setBusy(false)
    }
  }

  return (
    <div className="modal-backdrop-acrylic" onClick={handleCancelOperation}>
      <div className="modal-window-modern" onClick={e => e.stopPropagation()}>
        {/* Modal Window Header */}
        <div className="modal-win-header">
          <div className="modal-win-title">
            <div className="modal-win-icon-badge">
              <img src="/icons/cg_header_logo.png" alt="DodaZIP" style={{ width: 24, height: 24, objectFit: 'contain' }} />
            </div>
            <div>
              <span className="modal-win-title-text">{vaultMode ? 'Create DodaZIP Vault' : 'Create Archive'}</span>
              <span className="modal-win-subtitle">
                {vaultMode
                  ? 'Encrypted container with Zero-Knowledge metadata shield & Argon2id'
                  : 'Pack files with modern compression & security'}
              </span>
            </div>
          </div>
          <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
            {targets.length > 0 && (
              <span className="modal-win-count-chip">
                {targets.length} item{targets.length !== 1 ? 's' : ''} selected
              </span>
            )}
            <button
              type="button"
              className="modal-win-close-btn"
              onClick={handleCancelOperation}
              title="Close (Esc)"
            >
              ✕
            </button>
          </div>
        </div>

        {/* Modal Window Body */}
        <div className="modal-win-body">
          {targets.length === 0 && (
            <div style={{
              margin: '0 0 16px 0',
              padding: '10px 14px',
              background: 'rgba(245, 158, 11, 0.1)',
              border: '1px solid rgba(245, 158, 11, 0.3)',
              borderRadius: '8px',
              fontSize: '12px',
              color: 'var(--text-primary)',
              display: 'flex',
              alignItems: 'center',
              justifyContent: 'space-between',
              gap: 12
            }}>
              <span>⚠️ No files selected yet. Pick a file or folder to compress:</span>
              <button
                type="button"
                className="modern-btn-browse"
                style={{ height: '28px', fontSize: '11px', padding: '0 10px', whiteSpace: 'nowrap' }}
                onClick={async () => {
                  const picked = await safePickArchiveOrFile(currentDir)
                  if (picked) {
                    setTargets([picked])
                    setOutputPath(computeDefaultArchivePath([picked], currentDir, currentFmt))
                  }
                }}
              >
                <span>📁 Select File...</span>
              </button>
            </div>
          )}
          {vaultMode && (
            <div style={{
              margin: '0 0 16px 0',
              padding: '10px 14px',
              background: 'rgba(37, 99, 235, 0.12)',
              border: '1px solid rgba(59, 130, 246, 0.35)',
              borderRadius: '8px',
              display: 'flex',
              alignItems: 'center',
              gap: '12px',
              fontSize: '12px',
              color: 'var(--text-primary)',
              lineHeight: '1.45'
            }}>
              <span style={{ fontSize: '20px', flexShrink: 0 }}>🛡️</span>
              <div>
                <strong style={{ color: '#38bdf8' }}>DodaZIP Secure Vault Mode:</strong> Filenames, directory hierarchy, and file contents will be completely encrypted using <strong>Argon2id + XChaCha20-Poly1305</strong> with self-healing parity. Please set a Master Password below.
              </div>
            </div>
          )}

          {/* 1. Destination & Filename Row */}
          <div className="modern-form-group">
            <div className="modern-group-label">
              <span>Archive Name & Location</span>
              <span className="modern-group-hint">Where the compressed archive will be saved</span>
            </div>
            <div className="modern-input-row">
              <input
                type="text"
                value={outputPath}
                onChange={e => setOutputPath(e.target.value)}
                placeholder="archive.dzip"
                className="modern-text-input"
                autoFocus
              />
              <button
                type="button"
                className="modern-btn-browse"
                onClick={handleBrowseFolder}
                title="Browse destination folder"
              >
                <span>📁</span>
                <span>Browse...</span>
              </button>
            </div>
          </div>

          {/* 2. Format Segmented Control */}
          <div className="modern-form-group">
            <div className="modern-group-label">
              <span>Archive Format</span>
              <span className="modern-group-hint">Choose vault protection or universal compatibility</span>
            </div>
            <div className="format-segmented-bar">
              {FORMAT_OPTIONS.map(f => {
                const active = currentFmt === f.ext
                return (
                  <button
                    key={f.ext}
                    type="button"
                    onClick={() => handleFormatChange(f.ext)}
                    className={`format-segment-btn ${active ? 'active' : ''}`}
                    style={active ? { '--active-accent': f.color } as React.CSSProperties : {}}
                  >
                    <span className="format-segment-icon">
                      {f.ext === '.dzip' ? <IconDzip size={14} /> : f.ext === '.zip' ? <IconZip size={14} /> : <IconSevenZ size={14} />}
                    </span>
                    <span className="format-segment-label">{f.label}</span>
                    <span className="format-segment-badge">{f.badge}</span>
                  </button>
                )
              })}
            </div>
          </div>

          {/* 3. High-Converting 1-2 Line Pitch (Compact & Impactful) */}
          {isDzip && (
            <div className="format-pitch-banner format-pitch-dzip">
              <div className="format-pitch-tag">NEXT-GEN VAULT</div>
              <div className="format-pitch-text">
                <strong>30% tighter compression</strong> with <strong>autonomous self-healing</strong> that automatically repairs damaged files if your drive degrades, locked by <strong>XChaCha20-Poly1305 encryption</strong>.
              </div>
            </div>
          )}

          {currentFmt === '.zip' && (
            <div className="format-pitch-banner format-pitch-zip">
              <div className="format-pitch-tag">UNIVERSAL</div>
              <div className="format-pitch-text">
                <strong>Universal Compatibility:</strong> Opens natively on all Windows, macOS, iPhone, and Android devices without installing any software.
              </div>
            </div>
          )}

          {currentFmt === '.7z' && (
            <div className="format-pitch-banner format-pitch-7z">
              <div className="format-pitch-tag">MAX ARCHIVE</div>
              <div className="format-pitch-text">
                <strong>Extreme LZMA2 Ratio:</strong> Compresses large files and source code into the smallest possible file footprint.
              </div>
            </div>
          )}

          {(currentFmt === '.tar.br' || currentFmt === '.br') && (
            <div className="format-pitch-banner format-pitch-zip">
              <div className="format-pitch-tag">BROTLI STREAM</div>
              <div className="format-pitch-text">
                <strong>High-Density Brotli:</strong> Modern web-grade compression ideal for source trees, text, and assets.
              </div>
            </div>
          )}

          {(currentFmt === '.tar.zst' || currentFmt === '.zst') && (
            <div className="format-pitch-banner format-pitch-zip">
              <div className="format-pitch-tag">ZSTANDARD</div>
              <div className="format-pitch-text">
                <strong>Ultra-Fast Zstd:</strong> Multi-platform Linux/macOS standard combining high compression with blazing decompression speed.
              </div>
            </div>
          )}

          {/* 4. Two-Column Options Panel */}
          <div className="modal-win-grid-2col">
            {/* Left Box: Compression & Volumes */}
            <div className="modern-card-panel">
              <div className="card-panel-title">
                <span>⚡ Compression Level</span>
              </div>

              {/* Compression Pills */}
              <div className="compression-tiles">
                {[
                  { id: 'fast', label: 'Fast', desc: 'LZ4 Speed' },
                  { id: 'balanced', label: 'Optimal', desc: 'Zstd (Recommended)' },
                  { id: 'max', label: 'Ultra', desc: 'LZMA2 Max' },
                ].map(opt => (
                  <button
                    key={opt.id}
                    type="button"
                    onClick={() => setCompression(opt.id)}
                    className={`compression-tile ${compression === opt.id ? 'active' : ''}`}
                  >
                    <span className="compression-tile-label">{opt.label}</span>
                    <span className="compression-tile-desc">{opt.desc}</span>
                  </button>
                ))}
              </div>

              {/* Split Presets */}
              <div style={{ marginTop: 10 }}>
                <div className="modern-sublabel">
                  <IconVolume size={13} />
                  <span>Split into Volumes</span>
                </div>
                <select
                  value={splitPreset}
                  onChange={e => setSplitPreset(e.target.value)}
                  className="modern-select-input"
                >
                  <option value="none">Single Archive (No split)</option>
                  <option value="discord">Discord Free (25 MB parts)</option>
                  <option value="email">Email Attachment (20 MB parts)</option>
                  <option value="fat32">FAT32 Drive (4 GB parts)</option>
                </select>
              </div>

              <label
                style={{
                  display: 'flex',
                  alignItems: 'center',
                  gap: 8,
                  marginTop: 12,
                  fontSize: 12,
                  color: 'var(--text-secondary)',
                  cursor: 'pointer',
                }}
              >
                <input
                  type="checkbox"
                  checked={respectGitignore}
                  onChange={e => setRespectGitignore(e.target.checked)}
                />
                <span>Respect <code>.gitignore</code> (skip build/temp files)</span>
              </label>
            </div>

            {/* Right Box: Auto-Repair & Security */}
            <div className="modern-card-panel">
              <div className="card-panel-title" style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
                <IconShieldOk size={13} />
                <span>Security & Protection</span>
              </div>

              {/* Auto-Repair Self-Healing Protection */}
              <div className="protection-row">
                <div className="protection-row-header">
                  <label className="modern-toggle">
                    <input
                      type="checkbox"
                      checked={useEcc && isDzip}
                      disabled={!isDzip}
                      onChange={e => setUseEcc(e.target.checked)}
                    />
                    <span className="toggle-slider" />
                  </label>
                  <div className="protection-label-block">
                    <div style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
                      <span className="protection-title">Auto-Repair Protection (Reed-Solomon Parity)</span>
                      {isDzip && useEcc && (
                        <span className="protection-badge-active">ACTIVE ({eccLevel === 'high' ? '+50%' : '+25%'})</span>
                      )}
                    </div>
                    <span className="protection-desc">
                      {isDzip
                        ? useEcc
                          ? `Self-healing error correction shards allow full file recovery if corrupted on disk (+${eccLevel === 'high' ? '50%' : '25%'} parity size).`
                          : 'Disabled: pure compression with zero parity overhead (smallest archive size).'
                        : 'Self-healing is exclusive to .dzip format (standard ZIP does not support recovery).'}
                    </span>
                  </div>
                </div>

                {isDzip && useEcc && (
                  <div className="ecc-selector-row">
                    <button
                      type="button"
                      className={`ecc-pill-btn ${eccLevel === 'low' ? 'active' : ''}`}
                      onClick={() => setEccLevel('low')}
                      title="Standard Shield adds 25% Reed-Solomon parity records (e.g. 254 MB -> ~318 MB)"
                    >
                      ✓ Standard Shield (+25% Parity)
                    </button>
                    <button
                      type="button"
                      className={`ecc-pill-btn ${eccLevel === 'high' ? 'active' : ''}`}
                      onClick={() => setEccLevel('high')}
                      title="Maximum Armor adds 50% Reed-Solomon parity records for mission-critical archiving (e.g. 254 MB -> ~381 MB)"
                    >
                      Maximum Armor (+50% Parity)
                    </button>
                  </div>
                )}
              </div>

              {/* Password Protection */}
              <div className="protection-row" style={{ marginTop: 10, opacity: (isDzip || currentFmt === '.zip') ? 1 : 0.6 }}>
                <div className="protection-row-header">
                  <label className="modern-toggle">
                    <input
                      type="checkbox"
                      disabled={!isDzip && currentFmt !== '.zip'}
                      checked={(isDzip || currentFmt === '.zip') && usePassword}
                      onChange={e => {
                        setUsePassword(e.target.checked)
                        if (!e.target.checked) setPassword('')
                      }}
                    />
                    <span className="toggle-slider" />
                  </label>
                  <div className="protection-label-block">
                    <span className="protection-title">Password Encryption</span>
                    <span className="protection-desc">
                      {isDzip
                        ? 'Shield files & metadata with Argon2id + XChaCha20-Poly1305'
                        : currentFmt === '.zip'
                        ? 'Standard AES-256 ZIP encryption'
                        : 'Password protection is supported for .dzip and .zip archives'}
                    </span>
                  </div>
                </div>

                {(isDzip || currentFmt === '.zip') && usePassword && (
                  <>
                    <div className="password-input-group">
                      <input
                        type={showPassword ? 'text' : 'password'}
                        value={password}
                        name="password"
                        onChange={e => setPassword(e.target.value)}
                        placeholder={vaultMode ? 'Set a strong vault master password...' : 'Enter strong password...'}
                        className="modern-text-input"
                        autoFocus
                      />
                      <button
                        type="button"
                        onClick={() => setShowPassword(!showPassword)}
                        className="modern-btn-pill"
                      >
                        {showPassword ? 'Hide' : 'Show'}
                      </button>
                    </div>
                    {pwStrength && (
                      <div style={{ marginTop: 6, fontSize: 11 }}>
                        <div style={{ display: 'flex', gap: 4, marginBottom: 4 }}>
                          {[0, 1, 2, 3].map((idx) => {
                            const colors = ['#ef4444', '#f97316', '#eab308', '#22c55e']
                            const active = pwStrength.score > idx
                            return (
                              <div
                                key={idx}
                                style={{
                                  flex: 1,
                                  height: 4,
                                  borderRadius: 2,
                                  background: active ? colors[Math.min(pwStrength.score - 1, 3)] : 'rgba(148,163,184,0.25)',
                                }}
                              />
                            )
                          })}
                        </div>
                        <span style={{ color: 'var(--text-muted)' }}>
                          Strength: <strong>{['Very Weak', 'Weak', 'Fair', 'Strong', 'Very Strong'][pwStrength.score]}</strong> (crack time: {pwStrength.crack_time})
                        </span>
                      </div>
                    )}
                  </>
                )}
              </div>
            </div>
          </div>

          {/* Status Messages */}
          {message && <Message text={message} type={msgType} />}
        </div>

        {/* Pinned Active Progress Banner (Always visible above footer when compressing) */}
        {busy && (
          <div style={{
            padding: '12px 20px',
            background: 'var(--bg-header, #f1f5f9)',
            borderTop: '1px solid var(--border-light, #e2e8f0)',
            display: 'flex',
            flexDirection: 'column',
            gap: 6,
          }}>
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', fontSize: 12 }}>
              <span style={{ fontWeight: 600, color: 'var(--text-primary)' }}>
                {statusStage || 'Compressing archive package...'}
              </span>
              <span style={{ fontWeight: 700, color: 'var(--accent, #2563eb)' }}>
                {Math.round(progress)}%
              </span>
            </div>
            <div className="progress-bar" style={{ height: 8, borderRadius: 4, background: 'var(--border-light, #e2e8f0)', overflow: 'hidden' }}>
              <div
                className="progress-bar-fill"
                style={{
                  width: `${Math.min(100, Math.max(0, progress))}%`,
                  height: '100%',
                  background: 'linear-gradient(90deg, #2563eb, #38bdf8)',
                  transition: 'width 0.25s ease',
                }}
              />
            </div>
          </div>
        )}

        {/* Modal Window Footer */}
        <div className="modal-win-footer">
          <div className="modal-win-footer-note">
            {busy ? (
              <span style={{ color: 'var(--text-secondary)', fontSize: 11.5 }}>{statusStage || 'Working...'}</span>
            ) : vaultMode ? (
              <span>Sealing <strong>{targets.length || 0}</strong> file{targets.length !== 1 ? 's' : ''} inside <strong>DodaZIP Secure Vault</strong></span>
            ) : targets.length > 0 ? (
              <span>Ready to compress <strong>{targets.length}</strong> file{targets.length !== 1 ? 's' : ''} into <strong>{currentFmt}</strong></span>
            ) : (
              <span>Select files to compress above</span>
            )}
          </div>
          <div className="modal-win-footer-actions">
            <button
              type="button"
              className="modal-btn-cancel"
              onClick={handleCancelOperation}
            >
              {busy ? 'Cancel Operation' : <>Cancel <span className="modal-key-hint">Esc</span></>}
            </button>
            <button
              type="button"
              className="modal-btn-primary"
              onClick={handleCompress}
              disabled={busy}
            >
              <span>{busy ? 'Compressing...' : (vaultMode ? 'Create Secure Vault' : 'Create Archive')}</span>
              {!busy && <span className="modal-key-hint">↵ Enter</span>}
            </button>
          </div>
        </div>
      </div>
    </div>
  )
}
