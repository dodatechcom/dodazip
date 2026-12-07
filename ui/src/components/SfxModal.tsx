import React, { useState, useEffect, useRef } from 'react'
import { safeInvoke as invoke, safePickDirectory } from '../utils/tauriBridge'
import { Message } from './Message'
import { getPathBaseName, getParentPath, joinPath, isWindowsRoot } from '../utils/helpers'

export interface SfxModalProps {
  isOpen: boolean
  onClose: () => void
  selectedFiles: string[]
  currentDir: string
  onSuccess?: (outputPath: string) => void
}

function computeDefaultSfxPath(selectedFiles: string[], currentDir: string): string {
  if (selectedFiles && selectedFiles.length === 1) {
    const rawPath = selectedFiles[0]
    const base = getPathBaseName(rawPath)
    const stem = base.replace(/\.[a-zA-Z0-9_-]+$/i, '') || base
    const parent = getParentPath(rawPath) || currentDir
    return parent ? joinPath(parent, `${stem}.exe`) : `${stem}.exe`
  }

  if (selectedFiles && selectedFiles.length > 1) {
    if (currentDir) {
      const dirBase = getPathBaseName(currentDir)
      if (dirBase && !isWindowsRoot(dirBase) && dirBase !== '/' && dirBase !== '\\') {
        return joinPath(currentDir, `${dirBase}.exe`)
      }
    }
    const firstPath = selectedFiles[0]
    const firstBase = getPathBaseName(firstPath)
    const firstStem = firstBase.replace(/\.[a-zA-Z0-9_-]+$/i, '') || firstBase
    const parent = currentDir || getParentPath(firstPath) || ''
    return parent ? joinPath(parent, `${firstStem}.exe`) : `${firstStem}.exe`
  }

  if (currentDir) {
    const dirBase = getPathBaseName(currentDir)
    if (dirBase && !isWindowsRoot(dirBase) && dirBase !== '/' && dirBase !== '\\') {
      return joinPath(currentDir, `${dirBase}.exe`)
    }
    return joinPath(currentDir, `Archive.exe`)
  }

  return `Archive.exe`
}

export const SfxModal: React.FC<SfxModalProps> = ({
  isOpen,
  onClose,
  selectedFiles,
  currentDir,
  onSuccess,
}) => {
  const [outputPath, setOutputPath] = useState('')
  const [compression, setCompression] = useState<'fast' | 'balanced' | 'max'>('balanced')
  const [busy, setBusy] = useState(false)
  const [message, setMessage] = useState('')
  const [msgType, setMsgType] = useState<'info' | 'success' | 'error'>('info')
  const timerRef = useRef<number | null>(null)

  useEffect(() => {
    return () => {
      if (timerRef.current) {
        window.clearTimeout(timerRef.current)
      }
    }
  }, [])

  const handleClose = () => {
    if (!busy) {
      onClose()
    }
  }

  useEffect(() => {
    if (isOpen) {
      setOutputPath(computeDefaultSfxPath(selectedFiles, currentDir))
      setMessage('')
      setBusy(false)
    }
  }, [isOpen, selectedFiles, currentDir])

  if (!isOpen) return null

  const handleBrowseDestination = async () => {
    const parent = getParentPath(outputPath) || currentDir
    const chosenDir = await safePickDirectory(parent)
    if (chosenDir) {
      const baseName = getPathBaseName(outputPath) || 'Archive.exe'
      setOutputPath(joinPath(chosenDir, baseName.endsWith('.exe') ? baseName : `${baseName}.exe`))
    }
  }

  const handleCreateSfx = async () => {
    if (!outputPath.trim()) {
      setMessage('Please specify an output file path for the SFX executable.')
      setMsgType('error')
      return
    }

    let finalOut = outputPath.trim()
    if (!finalOut.toLowerCase().endsWith('.exe')) {
      finalOut = `${finalOut}.exe`
    }

    setBusy(true)
    setMessage('Packaging standalone executable SFX archive...')
    setMsgType('info')

    try {
      const compLevel = compression === 'fast' ? 1 : compression === 'max' ? 9 : 6
      const res = await invoke<{
        success: boolean
        output_path: string
        file_count: number
        total_uncompressed_size: number
        archive_size: number
      }>('create_sfx_archive', {
        options: {
          files: selectedFiles.length > 0 ? selectedFiles : [currentDir],
          output_path: finalOut,
          compression_level: compLevel,
        },
      })

      if (res && res.success) {
        setMessage(`SFX Archive created successfully! (${res.file_count} files)`)
        setMsgType('success')
        timerRef.current = window.setTimeout(() => {
          onSuccess?.(res.output_path)
          onClose()
        }, 1200)
      } else {
        setMessage('Failed to generate SFX archive.')
        setMsgType('error')
        setBusy(false)
      }
    } catch (err: any) {
      setMessage(`Error creating SFX: ${err?.message || err}`)
      setMsgType('error')
      setBusy(false)
    }
  }

  return (
    <div className="modal-backdrop-acrylic" onClick={handleClose}>
      <div className="modal-window-modern" style={{ maxWidth: 620 }} onClick={(e) => e.stopPropagation()}>
        {/* Modal Window Header */}
        <div className="modal-win-header">
          <div className="modal-win-title">
            <div className="modal-win-icon-badge" style={{ background: '#FEF3C7', borderColor: '#FDE68A' }}>
              <img src="/icons/ribbon/sfx.png" alt="SFX" style={{ width: 26, height: 26, objectFit: 'contain' }} />
            </div>
            <div>
              <span className="modal-win-title-text">Create Self-Extracting Archive (.exe)</span>
              <span className="modal-win-subtitle">Standalone Windows executable with native extraction engine</span>
            </div>
          </div>
          <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
            {selectedFiles.length > 0 && (
              <span className="modal-win-count-chip">
                {selectedFiles.length} item{selectedFiles.length !== 1 ? 's' : ''} selected
              </span>
            )}
            <button
              type="button"
              className="modal-win-close-btn"
              onClick={handleClose}
              disabled={busy}
              title="Close (Esc)"
            >
              ✕
            </button>
          </div>
        </div>

        {/* Modal Window Body */}
        <div className="modal-win-body">
          {message && (
            <div style={{ marginBottom: 14 }}>
              <Message text={message} type={msgType} />
            </div>
          )}

          {/* 1. Destination & Filename Row */}
          <div className="modern-form-group">
            <div className="modern-group-label">
              <span>Destination Executable (.exe)</span>
              <span className="modern-group-hint">Location and filename of the output executable</span>
            </div>
            <div className="modern-input-row">
              <input
                type="text"
                value={outputPath}
                onChange={(e) => setOutputPath(e.target.value)}
                placeholder="Archive.exe"
                className="modern-text-input"
                autoFocus
                disabled={busy}
              />
              <button
                type="button"
                className="modern-btn-browse"
                onClick={handleBrowseDestination}
                disabled={busy}
                title="Browse destination folder"
              >
                <span>📁</span>
                <span>Browse...</span>
              </button>
            </div>
          </div>

          {/* 2. Compression Preset Segmented Control */}
          <div className="modern-form-group">
            <div className="modern-group-label">
              <span>Compression Level</span>
              <span className="modern-group-hint">Balance between compression throughput and file size</span>
            </div>
            <div className="compression-tiles">
              <button
                type="button"
                className={`compression-tile ${compression === 'fast' ? 'active' : ''}`}
                onClick={() => setCompression('fast')}
                disabled={busy}
              >
                <span className="compression-tile-label">⚡ Fast</span>
                <span className="compression-tile-desc">High speed pack</span>
              </button>
              <button
                type="button"
                className={`compression-tile ${compression === 'balanced' ? 'active' : ''}`}
                onClick={() => setCompression('balanced')}
                disabled={busy}
              >
                <span className="compression-tile-label">⚖️ Balanced</span>
                <span className="compression-tile-desc">Recommended</span>
              </button>
              <button
                type="button"
                className={`compression-tile ${compression === 'max' ? 'active' : ''}`}
                onClick={() => setCompression('max')}
                disabled={busy}
              >
                <span className="compression-tile-label">📦 Maximum</span>
                <span className="compression-tile-desc">Smallest file size</span>
              </button>
            </div>
          </div>

          {/* 3. Informational Card */}
          <div
            style={{
              background: '#f8fafc',
              border: '1px solid #e2e8f0',
              borderRadius: 8,
              padding: '12px 14px',
              fontSize: 12,
              lineHeight: 1.5,
              color: '#334155',
            }}
          >
            <div style={{ fontWeight: 600, color: '#0f172a', marginBottom: 4 }}>
              💡 Recipient Compatibility
            </div>
            <div>
              The generated <code>.exe</code> contains a lightweight native Windows extraction engine.
              Recipients on any Windows machine can double-click to extract files into their chosen folder with a progress bar, without needing any archiver installed.
            </div>
          </div>
        </div>

        {/* Modal Window Footer */}
        <div className="modal-win-footer">
          <div className="modal-win-footer-note">
            Target: <strong>Standalone Windows .exe</strong>
          </div>
          <div className="modal-win-footer-actions">
            <button
              type="button"
              className="modal-btn-cancel"
              onClick={onClose}
              disabled={busy}
            >
              Cancel
            </button>
            <button
              type="button"
              className="modal-btn-primary"
              onClick={handleCreateSfx}
              disabled={busy}
            >
              {busy ? 'Packaging SFX...' : 'Create SFX Archive (.exe)'}
            </button>
          </div>
        </div>
      </div>
    </div>
  )
}
