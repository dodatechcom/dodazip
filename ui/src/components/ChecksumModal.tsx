import React, { useEffect, useState } from 'react'
import { safeInvoke as invoke } from '../utils/tauriBridge'
import { formatSize, getPathBaseName } from '../utils/helpers'

export interface FileChecksums {
  path: string
  size: number
  crc32: string
  md5: string
  sha256: string
  sha512: string
  blake3: string
}

interface ChecksumModalProps {
  filePath: string | null
  onClose: () => void
}

export const ChecksumModal: React.FC<ChecksumModalProps> = ({ filePath, onClose }) => {
  const [data, setData] = useState<FileChecksums | null>(null)
  const [loading, setLoading] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const [copiedKey, setCopiedKey] = useState<string | null>(null)

  useEffect(() => {
    if (!filePath) return
    let cancelled = false
    setLoading(true)
    setError(null)
    setData(null)

    invoke<FileChecksums>('calculate_file_checksums', { path: filePath })
      .then((res) => {
        if (!cancelled) setData(res)
      })
      .catch((err) => {
        if (!cancelled) setError(String(err))
      })
      .finally(() => {
        if (!cancelled) setLoading(false)
      })

    return () => { cancelled = true }
  }, [filePath])

  useEffect(() => {
    if (!filePath) return
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault()
        onClose()
      }
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [filePath, onClose])

  if (!filePath) return null

  const copyHash = (key: string, val: string) => {
    navigator.clipboard?.writeText(val)
    setCopiedKey(key)
    window.setTimeout(() => setCopiedKey((prev) => (prev === key ? null : prev)), 1500)
  }

  const rows: Array<{ key: string; label: string; value: string }> = data
    ? [
        { key: 'crc32', label: 'CRC-32', value: data.crc32 },
        { key: 'md5', label: 'MD5', value: data.md5 },
        { key: 'sha256', label: 'SHA-256', value: data.sha256 },
        { key: 'sha512', label: 'SHA-512', value: data.sha512 },
        { key: 'blake3', label: 'BLAKE3', value: data.blake3 },
      ]
    : []

  return (
    <div className="modal-backdrop-acrylic" onClick={onClose}>
      <div className="modal-window-modern" style={{ maxWidth: 640 }} onClick={(e) => e.stopPropagation()}>
        <div className="modal-win-header">
          <div className="modal-win-title">
            <div className="modal-win-icon-badge" style={{ fontSize: 18 }}>#️⃣</div>
            <div>
              <span className="modal-win-title-text">File Checksums</span>
              <span className="modal-win-subtitle">
                {getPathBaseName(filePath)}
                {data ? ` • ${formatSize(data.size)}` : ''}
              </span>
            </div>
          </div>
          <button type="button" className="modal-win-close-btn" onClick={onClose} title="Close">
            ✕
          </button>
        </div>

        <div className="modal-win-body" style={{ gap: 10 }}>
          {loading && (
            <div style={{ padding: '24px 0', textAlign: 'center', color: 'var(--text-secondary)', fontSize: 13 }}>
              Computing CRC-32, MD5, SHA-256, SHA-512, and BLAKE3 in a single pass...
            </div>
          )}

          {error && (
            <div className="verification-error-card">
              <div style={{ fontSize: 13, fontWeight: 700, color: '#ef4444' }}>Checksum Calculation Failed</div>
              <div style={{ fontSize: 12, color: 'var(--text-secondary)', marginTop: 4 }}>{error}</div>
            </div>
          )}

          {!loading && !error && data && (
            <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
              {rows.map((r) => (
                <div
                  key={r.key}
                  style={{
                    display: 'flex',
                    alignItems: 'center',
                    gap: 10,
                    padding: '8px 10px',
                    borderRadius: 8,
                    background: 'var(--bg-secondary, rgba(148,163,184,0.08))',
                    border: '1px solid var(--border-subtle, rgba(148,163,184,0.2))',
                  }}
                >
                  <span style={{ width: 68, fontSize: 11.5, fontWeight: 700, color: 'var(--text-secondary)', flexShrink: 0 }}>
                    {r.label}
                  </span>
                  <code
                    style={{
                      flex: 1,
                      fontSize: 11.5,
                      fontFamily: 'Consolas, Monaco, monospace',
                      wordBreak: 'break-all',
                      color: 'var(--text-primary)',
                      userSelect: 'all',
                    }}
                  >
                    {r.value}
                  </code>
                  <button
                    type="button"
                    className="modern-btn-browse"
                    style={{ padding: '4px 10px', fontSize: 11.5, flexShrink: 0 }}
                    onClick={() => copyHash(r.key, r.value)}
                  >
                    {copiedKey === r.key ? '✓ Copied' : 'Copy'}
                  </button>
                </div>
              ))}
            </div>
          )}
        </div>

        <div className="modal-win-footer" style={{ justifyContent: 'flex-end' }}>
          <button type="button" className="modern-btn-browse" onClick={onClose}>
            Close
          </button>
        </div>
      </div>
    </div>
  )
}
