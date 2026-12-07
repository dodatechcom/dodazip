import React, { useState, useEffect, useRef } from 'react'
import { IconBack, IconX } from './Icons'
import { FileInfo } from '../types'
import { useI18n } from '../utils/i18n'
import { safeOpenUrl } from '../utils/tauriBridge'

interface ToolbarProps {
  onNew?: () => void
  onOpen?: () => void
  onAdd?: () => void
  onExtract?: () => void
  onEncrypt?: () => void
  onDecrypt?: () => void
  onVerify?: () => void
  onSplit?: () => void
  onJoin?: () => void
  onRepair?: () => void
  onConvert?: () => void
  onSfx?: () => void
  onBenchmark?: () => void
  onOptimize?: () => void
  onSettings?: () => void
  onAbout?: () => void
  onHelp?: () => void
  onDocumentation?: () => void
  onSupport?: () => void
  onBack?: () => void
  addDisabled?: boolean
  showBack?: boolean
  isArchiveMode?: boolean
  archiveName?: string
  onTestIntegrity?: () => void
  onCloseArchive?: () => void
  selectedArchive?: FileInfo | null
  onInspectArchive?: (file: FileInfo) => void
  onVerifyArchive?: (file: FileInfo) => void
  onConvertArchive?: (file: FileInfo) => void
  selectedCount?: number
  onRename?: () => void
  onDelete?: () => void
  onSecureDelete?: () => void
  canSecureDelete?: boolean
  onChecksum?: () => void
}

export const Toolbar: React.FC<ToolbarProps> = ({
  onNew, onOpen, onAdd, onExtract, onEncrypt, onDecrypt, onVerify,
  onSplit, onJoin, onRepair, onConvert, onSfx, onBenchmark, onOptimize,
  onSettings, onAbout, onHelp, onDocumentation, onSupport, onBack,
  addDisabled = false, showBack = false,
  isArchiveMode = false, archiveName, onTestIntegrity, onCloseArchive,
  selectedArchive, onInspectArchive, onVerifyArchive, onConvertArchive,
  selectedCount = 0, onRename, onDelete, onSecureDelete, canSecureDelete = true, onChecksum,
}) => {
  const { t } = useI18n()
  const [activeTab, setActiveTab] = useState<'Home' | 'Tools' | 'Help'>('Home')
  const [openDropdown, setOpenDropdown] = useState<'file' | 'tools' | 'help' | null>(() => {
    if (typeof window !== 'undefined') {
      const m = new URLSearchParams(window.location.search).get('menu')
      if (m === 'file' || m === 'tools' || m === 'help') return m
    }
    return null
  })
  const menuBarRef = useRef<HTMLDivElement>(null)

  useEffect(() => {
    if (!openDropdown) return
    const handleClickOutside = (e: MouseEvent) => {
      if (menuBarRef.current && !menuBarRef.current.contains(e.target as Node)) {
        setOpenDropdown(null)
      }
    }
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        setOpenDropdown(null)
      }
    }
    document.addEventListener('mousedown', handleClickOutside)
    document.addEventListener('keydown', handleKeyDown)
    return () => {
      document.removeEventListener('mousedown', handleClickOutside)
      document.removeEventListener('keydown', handleKeyDown)
    }
  }, [openDropdown])

  const handleDocumentation = () => {
    if (onDocumentation) {
      onDocumentation()
    } else if (onHelp) {
      onHelp()
    } else {
      safeOpenUrl('https://dodatech.com/docs/dodazip/')
    }
  }

  const handleSupport = () => {
    if (onSupport) {
      onSupport()
    } else {
      safeOpenUrl('https://dodatech.com/contact/')
    }
  }

  const handleEncryptClick = onEncrypt || onNew
  const handleDecryptClick = onDecrypt || onExtract
  const handleVerifyClick = () => {
    if (selectedArchive && onVerifyArchive) {
      onVerifyArchive(selectedArchive)
    } else if (onTestIntegrity) {
      onTestIntegrity()
    } else if (onVerify) {
      onVerify()
    }
  }

  const handleConvertClick = () => {
    if (selectedArchive && onConvertArchive) {
      onConvertArchive(selectedArchive)
    } else if (onConvert) {
      onConvert()
    }
  }

  return (
    <div className="ribbon-container">
      {/* ── Ribbon Tabs Header ── */}
      <div className="ribbon-tabs-bar" ref={menuBarRef}>
        {/* File Menu with Dropdown */}
        <div className="ribbon-tab-dropdown-container">
          <button
            className={`ribbon-tab-file-btn ${openDropdown === 'file' ? 'active' : ''}`}
            onClick={() => setOpenDropdown(openDropdown === 'file' ? null : 'file')}
            title="File Menu (New, Open, Add, Extract, Close)"
          >
            {t('menu.file', 'File')} ▾
          </button>
          {openDropdown === 'file' && (
            <div className="ribbon-tab-dropdown-menu">
              <button
                className="ribbon-dropdown-item"
                onClick={() => { setOpenDropdown(null); onNew?.() }}
              >
                <span className="ribbon-dropdown-icon">📄</span>
                <span className="ribbon-dropdown-label">New Archive...</span>
                <span className="ribbon-dropdown-shortcut">Ctrl+N</span>
              </button>
              <button
                className="ribbon-dropdown-item"
                onClick={() => { setOpenDropdown(null); onOpen?.() }}
              >
                <span className="ribbon-dropdown-icon">📂</span>
                <span className="ribbon-dropdown-label">Open Archive or Folder...</span>
                <span className="ribbon-dropdown-shortcut">Ctrl+O</span>
              </button>
              <button
                className="ribbon-dropdown-item"
                onClick={() => { setOpenDropdown(null); onAdd?.() }}
                disabled={addDisabled}
              >
                <span className="ribbon-dropdown-icon">➕</span>
                <span className="ribbon-dropdown-label">Add to Archive...</span>
                <span className="ribbon-dropdown-shortcut">Ctrl+A</span>
              </button>
              <button
                className="ribbon-dropdown-item"
                onClick={() => { setOpenDropdown(null); onExtract?.() }}
              >
                <span className="ribbon-dropdown-icon">📦</span>
                <span className="ribbon-dropdown-label">Extract Archive...</span>
                <span className="ribbon-dropdown-shortcut">Ctrl+E</span>
              </button>
              <div className="ribbon-dropdown-separator" />
              <button
                className="ribbon-dropdown-item"
                onClick={() => { setOpenDropdown(null); onRename?.() }}
                disabled={selectedCount !== 1}
              >
                <span className="ribbon-dropdown-icon">✏️</span>
                <span className="ribbon-dropdown-label">Rename</span>
                <span className="ribbon-dropdown-shortcut">F2</span>
              </button>
              <button
                className="ribbon-dropdown-item"
                onClick={() => { setOpenDropdown(null); onDelete?.() }}
                disabled={selectedCount === 0}
              >
                <span className="ribbon-dropdown-icon">🗑️</span>
                <span className="ribbon-dropdown-label">Move to Recycle Bin</span>
                <span className="ribbon-dropdown-shortcut">Del</span>
              </button>
              {onChecksum && (
                <button
                  className="ribbon-dropdown-item"
                  onClick={() => { setOpenDropdown(null); onChecksum() }}
                  disabled={selectedCount !== 1}
                >
                  <span className="ribbon-dropdown-icon">#️⃣</span>
                  <span className="ribbon-dropdown-label">Calculate Checksums...</span>
                </button>
              )}
              {canSecureDelete && (
                <button
                  className="ribbon-dropdown-item"
                  onClick={() => { setOpenDropdown(null); onSecureDelete?.() }}
                  disabled={selectedCount === 0}
                >
                  <span className="ribbon-dropdown-icon">🔥</span>
                  <span className="ribbon-dropdown-label">Secure Shred</span>
                  <span className="ribbon-dropdown-shortcut">Shift+Del</span>
                </button>
              )}
              {selectedArchive && onInspectArchive && (
                <button
                  className="ribbon-dropdown-item"
                  onClick={() => { setOpenDropdown(null); onInspectArchive(selectedArchive) }}
                >
                  <span className="ribbon-dropdown-icon">🔍</span>
                  <span className="ribbon-dropdown-label">Inspect Archive</span>
                </button>
              )}
              <div className="ribbon-dropdown-separator" />
              <button
                className="ribbon-dropdown-item"
                onClick={() => { setOpenDropdown(null); onCloseArchive?.() }}
              >
                <span className="ribbon-dropdown-icon">✕</span>
                <span className="ribbon-dropdown-label">Close Archive</span>
                <span className="ribbon-dropdown-shortcut">Esc</span>
              </button>
            </div>
          )}
        </div>

        <div className="ribbon-tabs-list">
          <button
            className={`ribbon-tab-btn ${activeTab === 'Home' && !openDropdown ? 'active' : ''}`}
            onClick={() => { setActiveTab('Home'); setOpenDropdown(null) }}
            title="Home Ribbon Toolbar"
          >
            {t('menu.home', 'Home')}
          </button>

          {/* Tools Menu with Dropdown */}
          <div className="ribbon-tab-dropdown-container">
            <button
              className={`ribbon-tab-btn ${openDropdown === 'tools' || activeTab === 'Tools' ? 'active' : ''}`}
              onClick={() => {
                setActiveTab('Tools')
                setOpenDropdown(openDropdown === 'tools' ? null : 'tools')
              }}
              title="Tools Menu (Settings, SFX, Benchmark, Deduplication, Encrypt, Decrypt, Split, Join, Repair)"
            >
              {t('menu.tools', 'Tools')} ▾
            </button>
            {openDropdown === 'tools' && (
              <div className="ribbon-tab-dropdown-menu">
                <button
                  className="ribbon-dropdown-item"
                  onClick={() => { setOpenDropdown(null); onSfx?.() }}
                >
                  <span className="ribbon-dropdown-icon">📦</span>
                  <span className="ribbon-dropdown-label">Create SFX Archive (.exe)</span>
                </button>
                <button
                  className="ribbon-dropdown-item"
                  onClick={() => { setOpenDropdown(null); handleVerifyClick() }}
                >
                  <span className="ribbon-dropdown-icon">🛡️</span>
                  <span className="ribbon-dropdown-label">Test / Verify Archive Integrity</span>
                  <span className="ribbon-dropdown-shortcut">Ctrl+V</span>
                </button>
                <div className="ribbon-dropdown-separator" />
                <button
                  className="ribbon-dropdown-item"
                  onClick={() => { setOpenDropdown(null); handleEncryptClick?.() }}
                >
                  <span className="ribbon-dropdown-icon">🔒</span>
                  <span className="ribbon-dropdown-label">Encrypt Archive (Vault)...</span>
                  <span className="ribbon-dropdown-shortcut">Ctrl+L</span>
                </button>
                <button
                  className="ribbon-dropdown-item"
                  onClick={() => { setOpenDropdown(null); handleDecryptClick?.() }}
                >
                  <span className="ribbon-dropdown-icon">🔓</span>
                  <span className="ribbon-dropdown-label">Decrypt Archive...</span>
                  <span className="ribbon-dropdown-shortcut">Ctrl+U</span>
                </button>
                <div className="ribbon-dropdown-separator" />
                <button
                  className="ribbon-dropdown-item"
                  onClick={() => { setOpenDropdown(null); onBenchmark?.() }}
                >
                  <span className="ribbon-dropdown-icon">⚡</span>
                  <span className="ribbon-dropdown-label">Benchmark System</span>
                  <span className="ribbon-dropdown-shortcut">Ctrl+B</span>
                </button>
                <button
                  className="ribbon-dropdown-item"
                  onClick={() => { setOpenDropdown(null); onOptimize?.() }}
                >
                  <span className="ribbon-dropdown-icon">🧩</span>
                  <span className="ribbon-dropdown-label">Optimize Deduplication</span>
                </button>
                <div className="ribbon-dropdown-separator" />
                <button
                  className="ribbon-dropdown-item"
                  onClick={() => { setOpenDropdown(null); onSplit?.() }}
                >
                  <span className="ribbon-dropdown-icon">✂️</span>
                  <span className="ribbon-dropdown-label">Split Archive...</span>
                  <span className="ribbon-dropdown-shortcut">Ctrl+S</span>
                </button>
                <button
                  className="ribbon-dropdown-item"
                  onClick={() => { setOpenDropdown(null); onJoin?.() }}
                >
                  <span className="ribbon-dropdown-icon">🔗</span>
                  <span className="ribbon-dropdown-label">Join Volumes...</span>
                </button>
                <button
                  className="ribbon-dropdown-item"
                  onClick={() => { setOpenDropdown(null); onRepair?.() }}
                >
                  <span className="ribbon-dropdown-icon">🛠️</span>
                  <span className="ribbon-dropdown-label">Repair Archive...</span>
                </button>
                <button
                  className="ribbon-dropdown-item"
                  onClick={() => { setOpenDropdown(null); handleConvertClick() }}
                >
                  <span className="ribbon-dropdown-icon">🔄</span>
                  <span className="ribbon-dropdown-label">Convert Format...</span>
                </button>
                <div className="ribbon-dropdown-separator" />
                <button
                  className="ribbon-dropdown-item"
                  onClick={() => { setOpenDropdown(null); onSettings?.() }}
                >
                  <span className="ribbon-dropdown-icon">⚙️</span>
                  <span className="ribbon-dropdown-label">Settings...</span>
                  <span className="ribbon-dropdown-shortcut">Ctrl+,</span>
                </button>
              </div>
            )}
          </div>

          {/* Help Menu with Dropdown: Documentation, Support, About */}
          <div className="ribbon-tab-dropdown-container">
            <button
              className={`ribbon-tab-btn ${openDropdown === 'help' || activeTab === 'Help' ? 'active' : ''}`}
              onClick={() => {
                setActiveTab('Help')
                setOpenDropdown(openDropdown === 'help' ? null : 'help')
              }}
              title="Help Menu (Documentation, Support, About)"
            >
              {t('menu.help', 'Help')} ▾
            </button>
            {openDropdown === 'help' && (
              <div className="ribbon-tab-dropdown-menu">
                <button
                  className="ribbon-dropdown-item"
                  onClick={() => { setOpenDropdown(null); handleDocumentation() }}
                >
                  <span className="ribbon-dropdown-icon">📖</span>
                  <span className="ribbon-dropdown-label">Documentation</span>
                  <span className="ribbon-dropdown-shortcut">F1</span>
                </button>
                <button
                  className="ribbon-dropdown-item"
                  onClick={() => { setOpenDropdown(null); handleSupport() }}
                >
                  <span className="ribbon-dropdown-icon">🎧</span>
                  <span className="ribbon-dropdown-label">Support</span>
                </button>
                <div className="ribbon-dropdown-separator" />
                <button
                  className="ribbon-dropdown-item"
                  onClick={() => { setOpenDropdown(null); onAbout?.() }}
                >
                  <span className="ribbon-dropdown-icon">ℹ️</span>
                  <span className="ribbon-dropdown-label">About DodaZIP</span>
                </button>
              </div>
            )}
          </div>
        </div>
      </div>

      {/* ── Ribbon Toolbar Functional Groups (Office-Style) ── */}
      <div className="ribbon-toolbar">
        {showBack && onBack && (
          <div className="ribbon-group">
            <div className="ribbon-group-actions">
              <button className="toolbar-btn" onClick={onBack} title="Back (Alt+Left)">
                <IconBack size={32} />
                <span className="toolbar-btn-label">{t('toolbar.back', 'Back')}</span>
              </button>
            </div>
            <div className="ribbon-group-label">Nav</div>
          </div>
        )}

        {isArchiveMode ? (
          <div className="ribbon-group">
            <div className="ribbon-group-actions">
              {onExtract && (
                <button className="toolbar-btn toolbar-btn-highlight" onClick={onExtract} title="Extract all files (Ctrl+E)">
                  <img src="/icons/ribbon/extract.png" alt="Extract All" className="ribbon-3d-icon" />
                  <span className="toolbar-btn-label">{t('toolbar.extractAll', 'Extract All')}</span>
                </button>
              )}
              {onTestIntegrity && (
                <button className="toolbar-btn" onClick={onTestIntegrity} title="Verify archive BLAKE3 integrity and Reed-Solomon parity (Ctrl+V)">
                  <img src="/icons/ribbon/verify.png" alt="Verify" className="ribbon-3d-icon" />
                  <span className="toolbar-btn-label">{t('toolbar.verify', 'Verify')}</span>
                </button>
              )}
              {onCloseArchive && (
                <button className="toolbar-btn" onClick={onCloseArchive} title="Close current archive (Esc)">
                  <IconX size={26} />
                  <span className="toolbar-btn-label">{t('toolbar.close', 'Close')}</span>
                </button>
              )}
              {archiveName && (
                <div className="toolbar-archive-indicator">
                  <span className="toolbar-archive-badge">{t('browser.archive', 'ARCHIVE')}</span>
                  <span className="toolbar-archive-name" title={archiveName}>{archiveName}</span>
                </div>
              )}
            </div>
            <div className="ribbon-group-label">Archive View</div>
          </div>
        ) : (
          <>
            {/* GROUP A – ARCHIVE */}
            <div className="ribbon-group">
              <div className="ribbon-group-actions">
                <button className="toolbar-btn" onClick={onNew} title="Create new compressed archive (Ctrl+N)">
                  <img src="/icons/ribbon/new_archive.png" alt="New Archive" className="ribbon-3d-icon" />
                  <span className="toolbar-btn-label">New Archive</span>
                </button>
                <button className="toolbar-btn" onClick={onOpen} title="Open existing archive or folder (Ctrl+O)">
                  <img src="/icons/ribbon/open_archive.png" alt="Open Archive" className="ribbon-3d-icon" />
                  <span className="toolbar-btn-label">Open Archive</span>
                </button>
                <button
                  className={`toolbar-btn ${selectedCount && selectedCount > 0 ? 'toolbar-btn-highlight' : ''}`}
                  onClick={onAdd}
                  disabled={addDisabled}
                  title="Add selected files to a compressed archive (Ctrl+A)"
                >
                  <img src="/icons/ribbon/add_files.png" alt="Add to Archive" className="ribbon-3d-icon" />
                  <span className="toolbar-btn-label">Add to Archive</span>
                </button>
                <button
                  className={`toolbar-btn ${selectedArchive ? 'toolbar-btn-highlight' : ''}`}
                  onClick={onExtract}
                  title="Extract archive contents to destination (Ctrl+E)"
                >
                  <img src="/icons/ribbon/extract.png" alt="Extract" className="ribbon-3d-icon" />
                  <span className="toolbar-btn-label">Extract ▾</span>
                </button>
                <button
                  className="toolbar-btn"
                  onClick={onDelete}
                  disabled={selectedCount === 0}
                  title="Move selected items to Recycle Bin (Del)"
                >
                  <span style={{ fontSize: 22, lineHeight: '26px', height: 26, display: 'inline-flex', alignItems: 'center' }}>🗑️</span>
                  <span className="toolbar-btn-label">Delete</span>
                </button>
              </div>
              <div className="ribbon-group-label">Archive</div>
            </div>

            {/* GROUP B – TOOLS */}
            <div className="ribbon-group">
              <div className="ribbon-group-actions">
                <button
                  className="toolbar-btn"
                  onClick={onSfx}
                  title="Create self-extracting executable archive (.exe) for Windows"
                >
                  <img src="/icons/ribbon/sfx.png" alt="SFX Archive" className="ribbon-3d-icon" />
                  <span className="toolbar-btn-label">SFX Archive</span>
                </button>
                <button
                  className="toolbar-btn"
                  onClick={onSettings}
                  title="Settings: Updates, Themes, File Associations (Ctrl+,)"
                >
                  <img src="/icons/ribbon/settings.png" alt="Settings" className="ribbon-3d-icon" />
                  <span className="toolbar-btn-label">Settings</span>
                </button>
              </div>
              <div className="ribbon-group-label">Tools</div>
            </div>

            {/* GROUP C – HELP & ABOUT */}
            <div className="ribbon-group">
              <div className="ribbon-group-actions">
                <button
                  className="toolbar-btn"
                  onClick={handleDocumentation}
                  title="Documentation: Guides, Architecture & Features"
                >
                  <img src="/icons/ribbon/docs.png" alt="Documentation" className="ribbon-3d-icon" />
                  <span className="toolbar-btn-label">Docs</span>
                </button>
                <button
                  className="toolbar-btn"
                  onClick={handleSupport}
                  title="Customer Support & Contact (https://dodatech.com/contact/)"
                >
                  <img src="/icons/ribbon/support.png" alt="Support" className="ribbon-3d-icon" />
                  <span className="toolbar-btn-label">Support</span>
                </button>
                <button
                  className="toolbar-btn"
                  onClick={onAbout}
                  title="About DodaZIP v2.0 Enterprise"
                >
                  <img src="/icons/ribbon/about.png" alt="About" className="ribbon-3d-icon" />
                  <span className="toolbar-btn-label">About</span>
                </button>
              </div>
              <div className="ribbon-group-label">Help</div>
            </div>
          </>
        )}
      </div>
    </div>
  )
}
