import React, { useEffect } from 'react'
import { safeOpenUrl } from '../utils/tauriBridge'

interface AboutModalProps {
  isOpen: boolean
  onClose: () => void
}

export const AboutModal: React.FC<AboutModalProps> = ({ isOpen, onClose }) => {
  useEffect(() => {
    const handleKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose()
    }
    if (isOpen) {
      window.addEventListener('keydown', handleKey)
    }
    return () => window.removeEventListener('keydown', handleKey)
  }, [isOpen, onClose])

  if (!isOpen) return null

  const handleLink = (url: string, e: React.MouseEvent) => {
    e.preventDefault()
    safeOpenUrl(url)
  }

  return (
    <div
      style={{
        position: 'fixed',
        inset: 0,
        backgroundColor: 'rgba(15, 23, 42, 0.65)',
        backdropFilter: 'blur(3px)',
        display: 'flex',
        alignItems: 'center',
        justifyContent: 'center',
        zIndex: 9999,
        padding: 16,
        animation: 'fadeIn 0.15s ease-out',
      }}
      onClick={onClose}
    >
      <div
        style={{
          width: '100%',
          maxWidth: 480,
          background: '#FFFFFF',
          border: '1px solid #C8DDF4',
          borderRadius: 14,
          boxShadow: '0 25px 60px rgba(9, 43, 99, 0.22)',
          overflow: 'hidden',
          display: 'flex',
          flexDirection: 'column',
          color: '#17243A',
        }}
        onClick={(e) => e.stopPropagation()}
      >
        {/* Header */}
        <div
          style={{
            padding: '13px 20px',
            background: 'linear-gradient(180deg, #F8FAFD 0%, #EEF4FB 100%)',
            borderBottom: '1px solid #DCE5F2',
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'space-between',
          }}
        >
          <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
            <div style={{ width: 30, height: 30, borderRadius: 7, background: '#EDF5FD', border: '1px solid #C8DDF4', display: 'flex', alignItems: 'center', justifyContent: 'center' }}>
              <img src="/icons/cg_header_logo.png" alt="DodaZIP" style={{ width: 20, height: 20, objectFit: 'contain' }} />
            </div>
            <span style={{ fontWeight: 700, fontSize: 15, color: '#092B63' }}>
              About DodaZIP
            </span>
          </div>
          <button
            type="button"
            className="dialog-close-btn"
            onClick={onClose}
            title="Close (Esc)"
          >
            ✕
          </button>
        </div>

        {/* Body */}
        <div style={{ padding: '22px 24px', display: 'flex', flexDirection: 'column', alignItems: 'center', textAlign: 'center', gap: 16 }}>
          {/* Logo Badge */}
          <div
            style={{
              width: 68,
              height: 68,
              borderRadius: 16,
              background: 'linear-gradient(135deg, rgba(7, 86, 201, 0.1), rgba(22, 139, 255, 0.15))',
              border: '1.5px solid #C8DDF4',
              display: 'flex',
              alignItems: 'center',
              justifyContent: 'center',
              boxShadow: '0 8px 20px rgba(7, 86, 201, 0.15)',
            }}
          >
            <img src="/icons/cg_header_logo.png" alt="DodaZIP" style={{ width: 44, height: 44, objectFit: 'contain' }} />
          </div>

          <div>
            <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', gap: 8, marginBottom: 4 }}>
              <h2 style={{ fontSize: 22, fontWeight: 800, margin: 0, color: '#092B63', letterSpacing: '-0.3px' }}>
                DodaZIP
              </h2>
              <span
                style={{
                  fontSize: 11,
                  fontWeight: 700,
                  padding: '2px 8px',
                  borderRadius: 10,
                  background: '#EDF5FD',
                  color: '#0756C9',
                  border: '1px solid #C8DDF4',
                }}
              >
                v0.2.2
              </span>
            </div>
            <p style={{ fontSize: 13, color: '#B45309', margin: 0, fontWeight: 600 }}>
              Compress • Encrypt • Protect
            </p>
          </div>

          {/* Simple, Non-Technical Benefits Card */}
          <div
            style={{
              width: '100%',
              background: '#F8FBFE',
              border: '1px solid #DCE5F2',
              borderRadius: 10,
              padding: '12px 16px',
              fontSize: 12,
              textAlign: 'left',
              display: 'flex',
              flexDirection: 'column',
              gap: 8,
              lineHeight: 1.4,
            }}
          >
            <div style={{ display: 'flex', alignItems: 'flex-start', gap: 8 }}>
              <span style={{ fontSize: 14 }}>📦</span>
              <div>
                <strong style={{ color: '#092B63' }}>Next-Gen Vault Architecture:</strong>{' '}
                <span style={{ color: '#475569' }}>Compresses files tighter than standard ZIP using Zstd and LZMA2 engines.</span>
              </div>
            </div>

            <div style={{ display: 'flex', alignItems: 'flex-start', gap: 8 }}>
              <span style={{ fontSize: 14 }}>⚡</span>
              <div>
                <strong style={{ color: '#092B63' }}>Multi-Core Throughput:</strong>{' '}
                <span style={{ color: '#475569' }}>Fully parallel multi-threaded pipeline with BLAKE3 cryptographic verification.</span>
              </div>
            </div>

            <div style={{ display: 'flex', alignItems: 'flex-start', gap: 8 }}>
              <span style={{ fontSize: 14 }}>🛡️</span>
              <div>
                <strong style={{ color: '#092B63' }}>Autonomous Self-Healing:</strong>{' '}
                <span style={{ color: '#475569' }}>Reed-Solomon parity ECC detects and repairs bit-rot before data corruption occurs.</span>
              </div>
            </div>

            <div style={{ display: 'flex', alignItems: 'flex-start', gap: 8 }}>
              <span style={{ fontSize: 14 }}>🔒</span>
              <div>
                <strong style={{ color: '#092B63' }}>Authenticated Encryption:</strong>{' '}
                <span style={{ color: '#475569' }}>XChaCha20-Poly1305 256-bit authenticated encryption with Argon2id key derivation.</span>
              </div>
            </div>
          </div>

          {/* Useful Web Links */}
          <div style={{ width: '100%', display: 'flex', flexDirection: 'column', gap: 8 }}>
            <a
              href="https://dodatech.com/docs/dodazip/"
              onClick={(e) => handleLink('https://dodatech.com/docs/dodazip/', e)}
              style={{
                display: 'flex',
                alignItems: 'center',
                justifyContent: 'space-between',
                padding: '10px 14px',
                borderRadius: 8,
                border: '1px solid #DCE5F2',
                background: '#F8FBFE',
                color: '#17243A',
                textDecoration: 'none',
                fontSize: 12,
                fontWeight: 600,
                transition: 'all 0.12s ease',
              }}
              onMouseEnter={(e) => {
                e.currentTarget.style.borderColor = '#0756C9'
                e.currentTarget.style.background = '#EDF5FD'
              }}
              onMouseLeave={(e) => {
                e.currentTarget.style.borderColor = '#DCE5F2'
                e.currentTarget.style.background = '#F8FBFE'
              }}
            >
              <span style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                <span style={{ fontSize: 15 }}>📖</span>
                <span>User Guide & Help Docs</span>
              </span>
              <span style={{ color: '#0756C9', fontSize: 11, fontWeight: 600 }}>dodatech.com/docs/dodazip/ ↗</span>
            </a>

            <a
              href="https://dodatech.com"
              onClick={(e) => handleLink('https://dodatech.com', e)}
              style={{
                display: 'flex',
                alignItems: 'center',
                justifyContent: 'space-between',
                padding: '10px 14px',
                borderRadius: 8,
                border: '1px solid #DCE5F2',
                background: '#F8FBFE',
                color: '#17243A',
                textDecoration: 'none',
                fontSize: 12,
                fontWeight: 600,
                transition: 'all 0.12s ease',
              }}
              onMouseEnter={(e) => {
                e.currentTarget.style.borderColor = '#0756C9'
                e.currentTarget.style.background = '#EDF5FD'
              }}
              onMouseLeave={(e) => {
                e.currentTarget.style.borderColor = '#DCE5F2'
                e.currentTarget.style.background = '#F8FBFE'
              }}
            >
              <span style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                <span style={{ fontSize: 15 }}>🌐</span>
                <span>Official Website</span>
              </span>
              <span style={{ color: '#0756C9', fontSize: 11, fontWeight: 600 }}>DodaTech.com ↗</span>
            </a>
          </div>

          <div style={{ fontSize: 11, color: '#64748B' }}>
            Developed by <strong>DodaTech</strong> · All rights reserved.
          </div>
        </div>

        {/* Footer */}
        <div
          style={{
            padding: '12px 20px',
            background: 'linear-gradient(180deg, #F8FAFD 0%, #EEF4FB 100%)',
            borderTop: '1px solid #DCE5F2',
            display: 'flex',
            justifyContent: 'flex-end',
          }}
        >
          <button
            type="button"
            className="modal-btn-primary"
            onClick={onClose}
          >
            Close <span className="modal-key-hint">Esc</span>
          </button>
        </div>
      </div>
    </div>
  )
}
