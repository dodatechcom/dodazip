import React, { useState, useEffect, useCallback, useRef, useMemo } from 'react'
import { useNavigate } from 'react-router-dom'
import { safeInvoke as invoke, safeListen, safeOpenDialog, safeStartDrag, safeStartArchiveDrag, safePickArchiveOrFile, safeOpenUrl } from '../utils/tauriBridge'
import { FileInfo, Bookmark, DuplicateGroup, TabState, ArchiveEntry, ArchiveContext, ArchiveMetadata, UserDirectories } from '../types'
import {
  formatSize,
  formatDate,
  getFileType,
  getFileExtension,
  getPathBaseName,
  getParentPath,
  getPathSegments,
  joinPath,
  getArchiveDirectoryItems,
  isArchiveFile,
} from '../utils/helpers'
import { preferences, resolveTheme, ViewMode } from '../utils/preferences'
import { checkForUpdates, UpdateInfo, CURRENT_VERSION } from '../utils/updateChecker'
import { Toolbar } from '../components/Toolbar'
import { ContextMenu, ContextMenuItem } from '../components/ContextMenu'
import { Message } from '../components/Message'
import { AboutModal } from '../components/AboutModal'
import { SettingsModal } from '../components/SettingsModal'
import { CompressModal } from '../components/CompressModal'
import { SfxModal } from '../components/SfxModal'
import { DeleteConfirmModal } from '../components/DeleteConfirmModal'
import { BenchmarkModal } from '../components/BenchmarkModal'
import { ChecksumModal } from '../components/ChecksumModal'
import {
  FileRowIcon, IconAdd, IconUp, IconEmptyFolder, IconLoader,
  IconSearch, IconClear, IconSortAsc, IconSortDesc,
  IconX, IconFolder, IconDzip, IconShieldOk, IconHome, IconHealthCircleOk, IconHealthCircleWarn,
  IconExtract, IconSidebarDesktop, IconSidebarDownloads, IconSidebarDocuments,
  IconSidebarPictures, IconSidebarMusic, IconSidebarVideos, IconSidebarClock,
  IconSidebarStar, IconSidebarVault, IconSidebarDisk,
  IconSidebarUsb, IconSidebarNetwork,
  IconFunnel, IconGrid, IconList, IconRefresh,
} from '../components/Icons'

type SortKey = 'name' | 'size' | 'type' | 'modified'
type SortDir = 'asc' | 'desc'

function nextTabId(): string {
  if (typeof crypto !== 'undefined' && typeof crypto.randomUUID === 'function') {
    return `tab-${crypto.randomUUID()}`
  }
  return `tab-${Date.now()}-${Math.random().toString(36).slice(2, 9)}`
}

export const Home: React.FC = () => {
  const navigate = useNavigate()

  /* ── Tab state initialized with restored session ── */
  const [tabs, setTabs] = useState<TabState[]>(() => {
    const saved = preferences.savedTabs
    if (saved && saved.length > 0) {
      return saved.map(s => ({
        id: s.id || nextTabId(),
        path: s.path,
        label: s.label || getPathBaseName(s.path),
        archiveContext: null,
        filterQuery: '',
        sortKey: 'name',
        sortDir: 'asc',
        selectedFiles: [],
        scrollPosition: 0,
      }))
    }
    const initPath = preferences.lastDir || ''
    return [
      {
        id: nextTabId(),
        path: initPath,
        label: getPathBaseName(initPath),
        archiveContext: null,
        filterQuery: '',
        sortKey: 'name',
        sortDir: 'asc',
        selectedFiles: [],
        scrollPosition: 0,
      },
    ]
  })

  const [activeTabId, setActiveTabId] = useState(tabs[0].id)
  const activeTabIdRef = useRef(activeTabId)
  activeTabIdRef.current = activeTabId
  const tabsRef = useRef(tabs)
  tabsRef.current = tabs

  const [bookmarks, setBookmarks] = useState<Bookmark[]>(() => preferences.bookmarks)
  const [showBookmarks, setShowBookmarks] = useState(false)
  const [currentPath, setCurrentPath] = useState(tabs[0].path)
  const [files, setFiles] = useState<FileInfo[]>([])
  const [archiveContext, setArchiveContext] = useState<ArchiveContext | null>(null)
  const [selectedFiles, setSelectedFiles] = useState<Set<string>>(new Set())
  const [loading, setLoading] = useState(false)
  const [dragOver, setDragOver] = useState(false)
  const [filterQuery, setFilterQuery] = useState('')
  const [sortKey, setSortKey] = useState<SortKey>('name')
  const [sortDir, setSortDir] = useState<SortDir>('asc')
  const [ctxMenu, setCtxMenu] = useState<{ x: number; y: number; file?: FileInfo } | null>(null)
  const [tabCtxMenu, setTabCtxMenu] = useState<{ x: number; y: number; tab: TabState } | null>(null)
  const [bookmarkCtxMenu, setBookmarkCtxMenu] = useState<{ x: number; y: number; index: number; bookmark: Bookmark } | null>(null)
  const [theme, setTheme] = useState<'light' | 'dark'>(() => resolveTheme(preferences.theme))
  const [viewMode, setViewMode] = useState<ViewMode>(() => preferences.viewMode)
  const handleSetViewMode = (mode: ViewMode) => {
    setViewMode(mode)
    preferences.viewMode = mode
  }
  const [message, setMessage] = useState('')
  const [msgType, setMsgType] = useState<'info' | 'success' | 'error'>('info')
  const [renaming, setRenaming] = useState<{ path: string; name: string } | null>(null)
  const [verifying, setVerifying] = useState(false)
  const [_busy, setBusy] = useState(false)
  const [duplicates, setDuplicates] = useState<DuplicateGroup[] | null>(null)
  const [findingDups, setFindingDups] = useState(false)
  const [showAbout, setShowAbout] = useState(false)
  const [showSettings, setShowSettings] = useState(false)
  const [showBenchmark, setShowBenchmark] = useState(false)
  const [updateNotice, setUpdateNotice] = useState<UpdateInfo | null>(null)
  const [systemDrives, setSystemDrives] = useState<Array<{ letter: string; path: string; label: string; drive_type: string }>>([
    { letter: 'C', path: 'C:\\', label: 'Local Disk (C:)', drive_type: 'fixed' },
  ])

  // Load physical/mounted system drives dynamically from OS
  useEffect(() => {
    invoke<Array<{ letter: string; path: string; label: string; drive_type: string }>>('get_system_drives')
      .then((drives) => {
        if (drives && drives.length > 0) {
          setSystemDrives(drives)
        }
      })
      .catch((err) => {
        console.warn('Failed to load system drives from OS:', err)
      })
  }, [])

  // Auto-check for updates on application startup
  useEffect(() => {
    if (preferences.autoCheckUpdates) {
      checkForUpdates()
        .then((res) => {
          if (res.hasUpdate) {
            setUpdateNotice(res)
          }
        })
        .catch(() => {})
    }

    // Support screenshot & demo modal viewing via URL params
    const params = new URLSearchParams(window.location.search)
    if (params.get('modal') === 'benchmark') setShowBenchmark(true)
    if (params.get('modal') === 'settings') setShowSettings(true)
    if (params.get('modal') === 'about') setShowAbout(true)
    if (params.get('modal') === 'sfx') {
      setSfxModal({
        isOpen: true,
        selectedFiles: ['C:\\projects\\DodaZip\\backup_vault.dzip'],
        currentDir: 'C:\\projects\\DodaZip',
      })
    }
    if (params.get('modal') === 'compress') {
      setCompressModal({
        isOpen: true,
        selectedFiles: ['C:\\projects\\DodaZip\\backup_vault.dzip'],
        currentDir: 'C:\\projects\\DodaZip',
        vaultMode: false,
      })
    }
    if (params.get('modal') === 'vault') {
      setCompressModal({
        isOpen: true,
        selectedFiles: ['C:\\projects\\DodaZip\\backup_vault.dzip'],
        currentDir: 'C:\\projects\\DodaZip',
        vaultMode: true,
      })
    }
  }, [])
  const [compressModal, setCompressModal] = useState<{
    isOpen: boolean
    selectedFiles: string[]
    currentDir: string
    vaultMode?: boolean
  }>({
    isOpen: false,
    selectedFiles: [],
    currentDir: '',
    vaultMode: false,
  })

  const [sfxModal, setSfxModal] = useState<{
    isOpen: boolean
    selectedFiles: string[]
    currentDir: string
  }>({
    isOpen: false,
    selectedFiles: [],
    currentDir: '',
  })

  const [verificationResult, setVerificationResult] = useState<{
    isOpen: boolean
    archivePath?: string
    valid: boolean
    archiveName: string
    entries: number
    totalSize: number
    error: string | null
  } | null>(null)

  const [deleteModal, setDeleteModal] = useState<{
    isOpen: boolean
    isSecure: boolean
    targets: Array<{ name: string; path: string; size?: number; is_dir?: boolean }>
  }>({
    isOpen: false,
    isSecure: false,
    targets: [],
  })
  const [deleteBusy, setDeleteBusy] = useState(false)
  const [checksumPath, setChecksumPath] = useState<string | null>(null)
  const currentPathRef = useRef(currentPath)
  currentPathRef.current = currentPath
  const renameCommittingRef = useRef(false)
  const showMsgTimeoutRef = useRef<number | null>(null)

  useEffect(() => {
    return () => {
      if (showMsgTimeoutRef.current) {
        window.clearTimeout(showMsgTimeoutRef.current)
      }
    }
  }, [])

  const handleSplitAction = async () => {
    const target = selectedArchive?.path || (archiveContext ? archiveContext.archivePath : null)
    if (!target) {
      showMsg('Select an archive to split into smaller volume parts.', 'info')
      return
    }
    try {
      showMsg(`Splitting ${getPathBaseName(target)} into 100MB volume parts...`, 'info')
      const volumes = await invoke<string[]>('split_archive', {
        archivePath: target,
        volumeSizeMb: 100,
        outputDir: null,
      })
      showMsg(`✓ Split complete: created ${volumes.length} volume(s)`, 'success')
      loadDirectory(currentPath, false)
    } catch (err) {
      showMsg(`Split failed: ${err}`, 'error')
    }
  }

  const handleJoinAction = async () => {
    let joinTarget: string | null = null
    if (selectedFiles.size > 0) {
      joinTarget = Array.from(selectedFiles).find(f => f.endsWith('.001') || f.endsWith('.z01')) || null
    }
    if (!joinTarget) {
      const chosen = await safeOpenDialog({
        title: 'Select First Split Volume (.001, .z01)',
        multiple: false,
        filters: [{ name: 'Split Volume', extensions: ['001', 'z01'] }],
      })
      if (chosen) joinTarget = chosen
    }
    if (joinTarget) {
      try {
        showMsg(`Joining volumes starting from ${getPathBaseName(joinTarget)}...`, 'info')
        const out = await invoke<string>('join_archive', {
          firstVolumePath: joinTarget,
          outputFile: null,
        })
        showMsg(`✓ Joined complete archive: ${getPathBaseName(out)}`, 'success')
        loadDirectory(currentPath, false)
      } catch (err) {
        showMsg(`Join failed: ${err}`, 'error')
      }
    } else {
      showMsg('Select the first volume part (.001, .z01) to join into a complete archive.', 'info')
    }
  }

  const handleRepairAction = async (archivePathToRepair?: string) => {
    const target = archivePathToRepair || selectedArchive?.path || (archiveContext ? archiveContext.archivePath : null)
    if (target) {
      if (!target.toLowerCase().endsWith('.dzip')) {
        showMsg('Reed-Solomon self-healing parity repair is only supported on .dzip archives.', 'info')
        return
      }
      const targetName = getPathBaseName(target)
      showMsg(`Running Reed-Solomon parity repair on ${targetName}...`, 'info')
      setVerifying(true)
      try {
        const rep = await invoke<{
          success: boolean
          original_path: string
          repaired_path: string
          total_files: number
          recovered_files: number
          damaged_files: string[]
          message: string
        }>('repair_archive', { archivePath: target, password: null })

        if (rep.success) {
          showMsg(`✓ ${rep.message} Saved as ${getPathBaseName(rep.repaired_path)}`, 'success')
          loadDirectory(currentPath, false)
        } else {
          showMsg(`✕ Self-healing repair failed: ${rep.message}`, 'error')
        }
      } catch (err) {
        showMsg(`Repair failed: ${err}`, 'error')
      } finally {
        setVerifying(false)
      }
    } else {
      showMsg('Select a damaged .dzip archive to run self-healing parity repair.', 'info')
    }
  }

  const handleSfxAction = () => {
    const targets = selectedFiles.size > 0 ? Array.from(selectedFiles) : (currentPath ? [currentPath] : [])
    setSfxModal({
      isOpen: true,
      selectedFiles: targets,
      currentDir: currentPath || 'C:\\',
    })
  }

  const handleDecryptAction = () => {
    if (archiveContext) {
      navigate('/extract', { state: { archivePath: archiveContext.archivePath } })
    } else if (selectedArchive) {
      navigate('/extract', { state: { archivePath: selectedArchive.path } })
    } else {
      navigate('/extract')
    }
  }

  const openCompressModal = useCallback((files: string[], targetDir?: string, vaultMode: boolean = false) => {
    const dir = targetDir || (files.length > 0 ? getParentPath(files[0]) : '') || currentPathRef.current || ''
    setCompressModal({
      isOpen: true,
      selectedFiles: files,
      currentDir: dir,
      vaultMode,
    })
  }, [])

  const renameInputRef = useRef<HTMLInputElement>(null)
  const lastClickedRef = useRef(-1)
  const fileListRef = useRef<HTMLDivElement>(null)
  const bookmarksRef = useRef<HTMLDivElement>(null)

  const DEFAULT_USER_DIRS: UserDirectories = useMemo(() => ({
    home: 'C:\\Users\\admin',
    desktop: 'C:\\Users\\admin\\Desktop',
    documents: 'C:\\Users\\admin\\Documents',
    downloads: 'C:\\Users\\admin\\Downloads',
    pictures: 'C:\\Users\\admin\\Pictures',
    music: 'C:\\Users\\admin\\Music',
    videos: 'C:\\Users\\admin\\Videos',
  }), [])

  const [userDirs, setUserDirs] = useState<UserDirectories>(DEFAULT_USER_DIRS)

  const isQuickAccessActive = useCallback((targetPath: string) => {
    if (archiveContext || !currentPath) return false
    const normCurrent = currentPath.replace(/\\/g, '/').toLowerCase().replace(/\/+$/, '')
    const normTarget = targetPath.replace(/\\/g, '/').toLowerCase().replace(/\/+$/, '')
    return normCurrent === normTarget
  }, [archiveContext, currentPath])

  const isDriveActive = useCallback((drivePath: string) => {
    if (archiveContext || !currentPath) return false
    const normCurrent = currentPath.replace(/\\/g, '/').toLowerCase().replace(/\/+$/, '')
    const normDrive = drivePath.replace(/\\/g, '/').toLowerCase().replace(/\/+$/, '')
    return normCurrent === normDrive
  }, [archiveContext, currentPath])

  // Persist tabs
  useEffect(() => {
    preferences.savedTabs = tabs.map(t => ({ id: t.id, path: t.path, label: t.label }))
  }, [tabs])

  useEffect(() => {
    document.documentElement.setAttribute('data-theme', theme)
  }, [theme])

  useEffect(() => {
    const mq = window.matchMedia('(prefers-color-scheme: dark)')
    const handler = () => {
      if (preferences.theme === 'auto') setTheme(resolveTheme('auto'))
    }
    mq.addEventListener('change', handler)
    return () => mq.removeEventListener('change', handler)
  }, [])

  const showMsg = (text: string, type: 'info' | 'success' | 'error' = 'info') => {
    setMessage(text); setMsgType(type)
    if (showMsgTimeoutRef.current) {
      window.clearTimeout(showMsgTimeoutRef.current)
    }
    showMsgTimeoutRef.current = window.setTimeout(() => {
      setMessage('')
      showMsgTimeoutRef.current = null
    }, 5000)
  }

  const cycleTheme = () => {
    const next = theme === 'light' ? 'dark' : 'light'
    setTheme(next)
    preferences.theme = next
  }

  /* ── Load real directory from OS ── */
  const loadDirectory = useCallback(async (path?: string, resetFilter = false, forTabId?: string) => {
    const targetTabId = forTabId || activeTabIdRef.current
    setLoading(true)
    setArchiveContext(null)
    lastClickedRef.current = -1
    try {
      const result: FileInfo[] = await invoke('list_directory', { path })
      if (targetTabId === activeTabIdRef.current) {
        setFiles(result)
        if (path !== undefined) {
          setCurrentPath(path)
          currentPathRef.current = path
          preferences.lastDir = path
        }
        if (resetFilter) {
          setFilterQuery('')
        }
      }
      if (path !== undefined) {
        const label = getPathBaseName(path)
        setTabs(prev => prev.map(t => t.id === targetTabId ? {
          ...t, path, label, archiveContext: null
        } : t))
      }
    } catch (error) {
      showMsg(`Failed to load directory: ${error}`, 'error')
    } finally {
      setLoading(false)
    }
  }, [])

  useEffect(() => {
    invoke<UserDirectories>('get_user_directories')
      .then(dirs => {
        if (dirs && dirs.desktop) {
          setUserDirs(dirs)
          // If no previous directory was saved, default to real Downloads
          const last = preferences.lastDir || ''
          if (!last) {
            loadDirectory(dirs.downloads, false)
          }
        }
      })
      .catch(err => {
        console.warn('Failed to load user directories:', err)
      })
  }, [loadDirectory])

  /* ── Open Archive directly inside File Browser (Virtual Navigation) ── */
  const openArchiveInBrowser = useCallback(async (archivePath: string, archiveName: string) => {
    setLoading(true)
    try {
      const rawEntries = await invoke<ArchiveEntry[]>('list_archive', {
        archivePath,
        password: null,
      })
      const entries = rawEntries || []
      const totalSize = entries.reduce((acc, e) => acc + e.size, 0)
      const ctx: ArchiveContext = {
        archivePath,
        archiveName,
        innerPath: '',
        entries,
        totalSize,
      }
      setArchiveContext(ctx)
      setTabs(prev => prev.map(t => t.id === activeTabIdRef.current ? {
        ...t,
        label: `📦 ${archiveName}`,
        archiveContext: ctx,
      } : t))
      setFilterQuery('')
      setSelectedFiles(new Set())
    } catch (err) {
      showMsg(`Failed to inspect archive: ${err}`, 'error')
      // If error (e.g. encrypted), navigate to extraction dialog
      navigate('/extract', { state: { archivePath } })
    } finally {
      setLoading(false)
    }
  }, [navigate])

  // Handle opening archive, extracting, or compressing files passed via Windows Explorer / Command Line
  useEffect(() => {
    invoke<{ mode: string; files: string[]; output_dir?: string | null }>('get_launch_action')
      .then((action) => {
        if (!action || !action.files || action.files.length === 0) return
        if (action.mode === 'extract_here' || action.mode === 'extract_to') {
          navigate('/extract', {
            replace: true,
            state: {
              archivePath: action.files[0],
              outputDir: action.output_dir,
              autoStart: true,
            },
          })
        } else if (action.mode === 'open') {
          openArchiveInBrowser(action.files[0], getPathBaseName(action.files[0]))
        } else if (action.mode === 'compress') {
          const first = action.files[0]
          const parent = getParentPath(first)
          if (parent) {
            loadDirectory(parent, false)
          }
          openCompressModal(action.files, parent || undefined)
        }
      })
      .catch(() => {
        invoke<string[]>('get_launch_files')
          .then((files) => {
            if (files && files.length > 0) {
              if (files.length === 1 && isArchiveFile(files[0])) {
                openArchiveInBrowser(files[0], getPathBaseName(files[0]))
              } else {
                const first = files[0]
                const parent = getParentPath(first)
                if (parent) {
                  loadDirectory(parent, false)
                }
                openCompressModal(files, parent || undefined)
              }
            }
          })
          .catch(() => {})
      })
  }, [navigate, openArchiveInBrowser, loadDirectory, openCompressModal])

  const exitArchiveMode = useCallback(() => {
    if (!archiveContext) return
    const hostDir = getParentPath(archiveContext.archivePath) || currentPath
    setArchiveContext(null)
    setTabs(prev => prev.map(t => t.id === activeTabIdRef.current ? {
      ...t,
      label: getPathBaseName(hostDir),
      archiveContext: null,
    } : t))
    loadDirectory(hostDir, true)
  }, [archiveContext, currentPath, loadDirectory])

  const snapshotCurrentTab = useCallback(() => {
    const currentTabId = activeTabIdRef.current
    const currentScroll = fileListRef.current?.scrollTop || 0
    setTabs(prev => prev.map(t => {
      if (t.id === currentTabId) {
        return {
          ...t,
          path: currentPath,
          archiveContext,
          filterQuery,
          sortKey,
          sortDir,
          selectedFiles: Array.from(selectedFiles),
          scrollPosition: currentScroll,
        }
      }
      return t
    }))
  }, [currentPath, archiveContext, filterQuery, sortKey, sortDir, selectedFiles])

  /* ── Tab switching with full state preservation ── */
  const switchTab = useCallback((tabId: string) => {
    if (tabId === activeTabIdRef.current) return
    snapshotCurrentTab()

    const target = tabsRef.current.find(t => t.id === tabId)
    if (!target) return

    setActiveTabId(tabId)
    setCurrentPath(target.path)
    currentPathRef.current = target.path
    setFilterQuery(target.filterQuery || '')
    setSortKey(target.sortKey || 'name')
    setSortDir(target.sortDir || 'asc')
    setSelectedFiles(new Set(target.selectedFiles || []))

    if (target.archiveContext) {
      setArchiveContext(target.archiveContext)
      setLoading(false)
    } else {
      setArchiveContext(null)
      loadDirectory(target.path || undefined, false, tabId)
    }

    setTimeout(() => {
      if (fileListRef.current && target.scrollPosition !== undefined) {
        fileListRef.current.scrollTop = target.scrollPosition
      }
    }, 40)
  }, [snapshotCurrentTab, loadDirectory])

  const addTab = useCallback((targetPath?: string) => {
    snapshotCurrentTab()
    const p = targetPath || currentPath || preferences.lastDir || ''
    const label = getPathBaseName(p)
    const newTab: TabState = {
      id: nextTabId(),
      path: p,
      label,
      archiveContext: null,
      filterQuery: '',
      sortKey: 'name',
      sortDir: 'asc',
      selectedFiles: [],
      scrollPosition: 0,
    }
    setTabs(prev => [...prev, newTab])
    setActiveTabId(newTab.id)
    setCurrentPath(p)
    currentPathRef.current = p
    setArchiveContext(null)
    setFilterQuery('')
    setSelectedFiles(new Set())
    loadDirectory(p || undefined, true, newTab.id)
  }, [snapshotCurrentTab, currentPath, loadDirectory])

  const duplicateTab = useCallback((tabId: string) => {
    snapshotCurrentTab()
    const tab = tabs.find(t => t.id === tabId)
    if (!tab) return
    const newTab: TabState = {
      ...tab,
      id: nextTabId(),
      label: tab.label,
    }
    const idx = tabs.findIndex(t => t.id === tabId)
    const nextTabs = [...tabs]
    nextTabs.splice(idx + 1, 0, newTab)
    setTabs(nextTabs)
    setActiveTabId(newTab.id)
    setCurrentPath(newTab.path)
    currentPathRef.current = newTab.path
    setArchiveContext(newTab.archiveContext || null)
    setFilterQuery(newTab.filterQuery || '')
    setSortKey(newTab.sortKey || 'name')
    setSortDir(newTab.sortDir || 'asc')
    setSelectedFiles(new Set(newTab.selectedFiles || []))
    if (!newTab.archiveContext) {
      loadDirectory(newTab.path || undefined, false, newTab.id)
    }
  }, [snapshotCurrentTab, tabs, loadDirectory])

  const closeTab = useCallback((tabId: string, e?: React.MouseEvent) => {
    e?.stopPropagation()
    if (tabs.length <= 1) return
    const idx = tabs.findIndex(t => t.id === tabId)
    if (idx === -1) return

    const remaining = tabs.filter(t => t.id !== tabId)
    setTabs(remaining)

    if (activeTabId === tabId) {
      const nextIdx = Math.min(idx, remaining.length - 1)
      const nextTab = remaining[nextIdx]
      setActiveTabId(nextTab.id)
      setCurrentPath(nextTab.path)
      setArchiveContext(nextTab.archiveContext || null)
      setFilterQuery(nextTab.filterQuery || '')
      setSortKey(nextTab.sortKey || 'name')
      setSortDir(nextTab.sortDir || 'asc')
      setSelectedFiles(new Set(nextTab.selectedFiles || []))
      if (!nextTab.archiveContext) {
        loadDirectory(nextTab.path || undefined, false)
      }
    }
  }, [tabs, activeTabId, loadDirectory])

  const closeOtherTabs = useCallback((keepTabId: string) => {
    const keep = tabs.find(t => t.id === keepTabId)
    if (!keep) return
    setTabs([keep])
    if (activeTabId !== keepTabId) {
      setActiveTabId(keep.id)
      setCurrentPath(keep.path)
      setArchiveContext(keep.archiveContext || null)
      setFilterQuery(keep.filterQuery || '')
      setSortKey(keep.sortKey || 'name')
      setSortDir(keep.sortDir || 'asc')
      setSelectedFiles(new Set(keep.selectedFiles || []))
      if (!keep.archiveContext) {
        loadDirectory(keep.path || undefined, false)
      }
    }
  }, [tabs, activeTabId, loadDirectory])

  const closeTabsToRight = useCallback((tabId: string) => {
    const idx = tabs.findIndex(t => t.id === tabId)
    if (idx === -1 || idx === tabs.length - 1) return
    const remaining = tabs.slice(0, idx + 1)
    setTabs(remaining)
    if (!remaining.some(t => t.id === activeTabId)) {
      const active = remaining[remaining.length - 1]
      setActiveTabId(active.id)
      setCurrentPath(active.path)
      setArchiveContext(active.archiveContext || null)
      setFilterQuery(active.filterQuery || '')
      setSortKey(active.sortKey || 'name')
      setSortDir(active.sortDir || 'asc')
      setSelectedFiles(new Set(active.selectedFiles || []))
      if (!active.archiveContext) {
        loadDirectory(active.path || undefined, false)
      }
    }
  }, [tabs, activeTabId, loadDirectory])

  const cycleTab = useCallback((delta: number) => {
    if (tabs.length <= 1) return
    const idx = tabs.findIndex(t => t.id === activeTabId)
    if (idx === -1) return
    let nextIdx = (idx + delta) % tabs.length
    if (nextIdx < 0) nextIdx += tabs.length
    switchTab(tabs[nextIdx].id)
  }, [tabs, activeTabId, switchTab])

  /* ── Bookmarks ── */
  const toggleBookmark = (path?: string) => {
    const p = path || currentPath
    if (!p) return
    const existing = bookmarks.findIndex(b => b.path === p)
    if (existing >= 0) {
      const next = bookmarks.filter(b => b.path !== p)
      setBookmarks(next)
      preferences.bookmarks = next
    } else {
      const label = getPathBaseName(p)
      const next = [...bookmarks, { path: p, label }]
      setBookmarks(next)
      preferences.bookmarks = next
    }
  }

  const isBookmarked = (path?: string): boolean =>
    bookmarks.some(b => b.path === (path || currentPath))

  useEffect(() => {
    const handler = (e: MouseEvent) => {
      if (bookmarksRef.current && !bookmarksRef.current.contains(e.target as Node)) {
        setShowBookmarks(false)
      }
    }
    if (showBookmarks) document.addEventListener('mousedown', handler)
    return () => document.removeEventListener('mousedown', handler)
  }, [showBookmarks])

  // Initial load
  useEffect(() => {
    loadDirectory(tabs[0]?.path || undefined, false)
  }, []) // eslint-disable-line

  /* ── Active Items (real files or archive virtual entries) ── */
  const displayedFiles: FileInfo[] = useMemo(() => {
    if (archiveContext) {
      return getArchiveDirectoryItems(archiveContext.entries, archiveContext.innerPath)
    }
    return files
  }, [archiveContext, files])

  /* ── Navigation ── */
  const canGoUp = useMemo(() => {
    if (archiveContext) return true
    return getParentPath(currentPath) !== null
  }, [archiveContext, currentPath])

  const goUp = () => {
    if (archiveContext) {
      if (archiveContext.innerPath) {
        const parts = archiveContext.innerPath.split('/').filter(Boolean)
        parts.pop()
        const nextInner = parts.join('/')
        setArchiveContext({
          ...archiveContext,
          innerPath: nextInner,
        })
        setFilterQuery('')
        setSelectedFiles(new Set())
      } else {
        exitArchiveMode()
      }
      return
    }

    const parent = getParentPath(currentPath)
    if (parent) {
      loadDirectory(parent, true)
    }
  }

  const goToPath = (p: string) => {
    if (archiveContext) {
      setArchiveContext(null)
    }
    loadDirectory(p, true)
  }

  /* ── Breadcrumbs supporting Archive hierarchy ── */
  const breadcrumbs = useMemo(() => {
    if (archiveContext) {
      const hostSegments = getPathSegments(getParentPath(archiveContext.archivePath) || '')
      const archiveRoot = {
        label: `📦 ${archiveContext.archiveName}`,
        path: '__ARCHIVE_ROOT__',
      }
      const innerSegments = archiveContext.innerPath
        ? archiveContext.innerPath.split('/').filter(Boolean).map((part, idx, arr) => ({
            label: part,
            path: `__ARCHIVE_INNER__:${arr.slice(0, idx + 1).join('/')}`,
          }))
        : []
      return [...hostSegments, archiveRoot, ...innerSegments]
    }
    const segs = getPathSegments(currentPath)
    if (!segs || segs.length === 0) {
      return [{ label: 'Home', path: '' }]
    }
    return segs
  }, [currentPath, archiveContext])

  const handleBreadcrumbClick = (seg: { label: string; path: string }) => {
    if (seg.path === '__ARCHIVE_ROOT__') {
      if (archiveContext) {
        setArchiveContext({ ...archiveContext, innerPath: '' })
        setFilterQuery('')
        setSelectedFiles(new Set())
      }
      return
    }
    if (seg.path.startsWith('__ARCHIVE_INNER__:')) {
      const inner = seg.path.replace('__ARCHIVE_INNER__:', '')
      if (archiveContext) {
        setArchiveContext({ ...archiveContext, innerPath: inner })
        setFilterQuery('')
        setSelectedFiles(new Set())
      }
      return
    }
    goToPath(seg.path)
  }

  const filteredFiles = useMemo(() => {
    let list = displayedFiles
    if (filterQuery) {
      const q = filterQuery.toLowerCase()
      list = list.filter(f => f.name.toLowerCase().includes(q))
    }
    return [...list].sort((a, b) => {
      if (a.is_dir !== b.is_dir) return a.is_dir ? -1 : 1
      const mul = sortDir === 'asc' ? 1 : -1
      if (sortKey === 'size') return (a.size - b.size) * mul
      if (sortKey === 'type') {
        const typeA = a.file_type || (a.is_dir ? 'File folder' : getFileType(a.name, false))
        const typeB = b.file_type || (b.is_dir ? 'File folder' : getFileType(b.name, false))
        const cmp = typeA.localeCompare(typeB)
        return cmp !== 0 ? cmp * mul : a.name.localeCompare(b.name)
      }
      if (sortKey === 'modified') {
        const modA = a.modified || 0
        const modB = b.modified || 0
        const cmp = modA - modB
        return cmp !== 0 ? cmp * mul : a.name.localeCompare(b.name)
      }
      return a.name.localeCompare(b.name) * mul
    })
  }, [displayedFiles, filterQuery, sortKey, sortDir])

  const toggleSort = (key: SortKey) => {
    if (sortKey === key) {
      setSortDir(d => d === 'asc' ? 'desc' : 'asc')
    } else {
      setSortKey(key)
      setSortDir(key === 'name' ? 'asc' : 'desc')
    }
  }

  const SortIcon = ({ k }: { k: SortKey }) => {
    if (sortKey !== k) return null
    return sortDir === 'asc' ? <IconSortAsc size={10} /> : <IconSortDesc size={10} />
  }

  const toggleSelected = (path: string) => {
    const f = filteredFiles.find(item => item.path === path)
    if (f && f.name === '..') return
    const next = new Set(selectedFiles)
    if (next.has(path)) next.delete(path)
    else next.add(path)
    setSelectedFiles(next)
  }

  const selectAll = () => {
    const all = new Set(filteredFiles.filter(f => f.name !== '..').map(f => f.path))
    setSelectedFiles(all)
  }

  const clearSelection = () => setSelectedFiles(new Set())

  const estimatedSize = useMemo(() => {
    if (selectedFiles.size === 0) return ''
    let total = 0
    for (const f of displayedFiles) {
      if (selectedFiles.has(f.path)) total += f.size
    }
    return formatSize(total)
  }, [selectedFiles, displayedFiles])

  /* ── Double Click: Virtual folder navigation or archive inspection ── */
  const handleRowDoubleClick = useCallback(async (file: FileInfo) => {
    if (archiveContext) {
      if (file.is_dir) {
        setArchiveContext({
          ...archiveContext,
          innerPath: file.path,
        })
        setFilterQuery('')
        setSelectedFiles(new Set())
      } else {
        // Quick View: extract single entry to temp and open in OS default viewer
        try {
          showMsg(`Opening preview for ${file.name}...`, 'info')
          await invoke<string>('preview_archive_entry', {
            archivePath: archiveContext.archivePath,
            entryPath: file.path,
            password: null,
          })
        } catch (err) {
          showMsg(`Preview unavailable (${err}). Opening Extract dialog...`, 'info')
          navigate('/extract', {
            state: {
              archivePath: archiveContext.archivePath,
              selectedItems: [file.path],
            }
          })
        }
      }
      return
    }

    if (file.is_dir) {
      loadDirectory(file.path, true)
    } else if (isArchiveFile(file.name)) {
      openArchiveInBrowser(file.path, file.name)
    } else {
      // Check magic bytes via backend `infer` for extensionless or renamed archives
      try {
        const fmt = await invoke<string>('detect_archive_format', { path: file.path })
        if (fmt && fmt !== 'unknown') {
          openArchiveInBrowser(file.path, file.name)
        }
      } catch {
        // Ignore if not a supported archive
      }
    }
  }, [archiveContext, navigate, loadDirectory, openArchiveInBrowser])

  /* ── Universal Open Action: Opens selected archive/folder, or prompts native file dialog ── */
  const handleOpenAction = useCallback(async () => {
    // 1. If inside an archive
    if (archiveContext) {
      if (selectedFiles.size > 0) {
        const first = displayedFiles.find(f => selectedFiles.has(f.path))
        if (first) {
          handleRowDoubleClick(first)
          return
        }
      }
      // If nothing selected inside archive, allow picking an archive from disk
      const picked = await safePickArchiveOrFile(getParentPath(archiveContext.archivePath) || currentPath)
      if (picked) {
        if (isArchiveFile(picked)) {
          openArchiveInBrowser(picked, getPathBaseName(picked))
        } else {
          try {
            const fmt = await invoke<string>('detect_archive_format', { path: picked })
            if (fmt && fmt !== 'unknown') {
              openArchiveInBrowser(picked, getPathBaseName(picked))
            } else {
              showMsg(`Unrecognized or unsupported archive format: ${getPathBaseName(picked)}`, 'error')
            }
          } catch {
            showMsg(`Unable to open file as archive: ${getPathBaseName(picked)}`, 'error')
          }
        }
      }
      return
    }

    // 2. If in regular file browser with selection
    if (selectedFiles.size > 0) {
      const first = displayedFiles.find(f => selectedFiles.has(f.path))
      if (first) {
        handleRowDoubleClick(first)
        return
      }
    }

    // 3. If nothing selected, launch native OS file dialog to choose an archive
    const picked = await safePickArchiveOrFile(currentPath)
    if (picked) {
      if (isArchiveFile(picked)) {
        openArchiveInBrowser(picked, getPathBaseName(picked))
      } else {
        try {
          const fmt = await invoke<string>('detect_archive_format', { path: picked })
          if (fmt && fmt !== 'unknown') {
            openArchiveInBrowser(picked, getPathBaseName(picked))
          } else {
            showMsg(`Unrecognized or unsupported archive format: ${getPathBaseName(picked)}`, 'error')
          }
        } catch {
          showMsg(`Unable to open file as archive: ${getPathBaseName(picked)}`, 'error')
        }
      }
    }
  }, [archiveContext, selectedFiles, displayedFiles, handleRowDoubleClick, currentPath, openArchiveInBrowser, loadDirectory])

  /* ── Keyboard Shortcuts ── */
  useEffect(() => {
    const handler = (e: KeyboardEvent) => {
      if (ctxMenu || tabCtxMenu || bookmarkCtxMenu) return

      // Determine if active focus is inside an interactive input / form field
      const target = e.target as HTMLElement | null
      const isInput = Boolean(
        target && (
          target.tagName === 'INPUT' ||
          target.tagName === 'TEXTAREA' ||
          target.tagName === 'SELECT' ||
          target.tagName === 'BUTTON' ||
          target.tagName === 'A' ||
          target.getAttribute('role') === 'button' ||
          target.isContentEditable ||
          Boolean(target.closest('input, textarea, select, button, a, [role="button"], [contenteditable="true"]'))
        )
      )

      // Determine if any modal dialog or inline editor is currently active
      const isAnyModalOpen = Boolean(
        compressModal.isOpen ||
        sfxModal.isOpen ||
        showSettings ||
        showBenchmark ||
        showAbout ||
        deleteModal.isOpen ||
        verificationResult?.isOpen ||
        renaming
      )

      if (e.key === 'Escape') {
        if (deleteModal.isOpen) { setDeleteModal(prev => ({ ...prev, isOpen: false })); return }
        if (verificationResult?.isOpen) { setVerificationResult(null); return }
        if (compressModal.isOpen) { setCompressModal(prev => ({ ...prev, isOpen: false })); return }
        if (sfxModal.isOpen) { setSfxModal(prev => ({ ...prev, isOpen: false })); return }
        if (showSettings) { setShowSettings(false); return }
        if (showBenchmark) { setShowBenchmark(false); return }
        if (showAbout) { setShowAbout(false); return }
        if (renaming) { setRenaming(null); return }
        if (filterQuery) { setFilterQuery(''); return }
        if (archiveContext) {
          exitArchiveMode()
          return
        }
        clearSelection()
        return
      }

      // If an overlay modal is open or user is typing in an input field,
      // strictly suppress all global file explorer shortcuts (e.g. Delete, Ctrl+A, Enter, F2, F5)
      // to avoid accidental file deletion or loss of native text editing capabilities.
      if (isAnyModalOpen || isInput) {
        return
      }

      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 't') {
        e.preventDefault()
        addTab(currentPath)
        return
      }

      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'w') {
        e.preventDefault()
        closeTab(activeTabId)
        return
      }

      if ((e.ctrlKey || e.metaKey) && e.key === 'Tab') {
        e.preventDefault()
        cycleTab(e.shiftKey ? -1 : 1)
        return
      }

      if ((e.ctrlKey || e.metaKey) && e.key >= '1' && e.key <= '9') {
        const num = parseInt(e.key, 10)
        if (num >= 1 && num <= tabs.length) {
          e.preventDefault()
          switchTab(tabs[num - 1].id)
          return
        }
      }

      if (e.altKey && e.key === 'ArrowUp') {
        e.preventDefault()
        goUp()
        return
      }

      if ((e.ctrlKey || e.metaKey) && e.key === 'a') {
        e.preventDefault()
        selectAll()
        return
      }

      if ((e.ctrlKey || e.metaKey) && e.key === 'n') {
        e.preventDefault()
        openCompressModal(Array.from(selectedFiles))
        return
      }

      if ((e.ctrlKey || e.metaKey) && e.key === 'o') {
        e.preventDefault()
        handleOpenAction()
        return
      }

      if (e.key === 'F5') {
        e.preventDefault()
        if (archiveContext) {
          openArchiveInBrowser(archiveContext.archivePath, archiveContext.archiveName)
        } else {
          loadDirectory(currentPath || undefined, false)
        }
        return
      }

      if (e.key === 'Enter' && selectedFiles.size > 0) {
        const first = displayedFiles.find(f => selectedFiles.has(f.path))
        if (first) {
          handleRowDoubleClick(first)
        }
        return
      }

      if (e.key === 'F2' && selectedFiles.size === 1) {
        const first = displayedFiles.find(f => selectedFiles.has(f.path))
        if (first) {
          e.preventDefault()
          startRename(first)
          return
        }
      }

      if (e.key === 'Delete' && selectedFiles.size > 0 && !archiveContext) {
        e.preventDefault()
        const targets = displayedFiles.filter(f => selectedFiles.has(f.path))
        if (e.shiftKey) {
          const filesOnly = targets.filter(f => !f.is_dir)
          if (filesOnly.length > 0) {
            confirmDeleteTargets(filesOnly, true)
          }
        } else {
          confirmDeleteTargets(targets, false)
        }
        return
      }
    }
    window.addEventListener('keydown', handler)
    return () => window.removeEventListener('keydown', handler)
  }, [
    ctxMenu, tabCtxMenu, bookmarkCtxMenu, filterQuery, selectedFiles, filteredFiles, displayedFiles,
    currentPath, navigate, loadDirectory, tabs, activeTabId, addTab, closeTab,
    cycleTab, switchTab, canGoUp, archiveContext, openArchiveInBrowser, exitArchiveMode,
    showSettings, showBenchmark, showAbout, compressModal.isOpen, sfxModal.isOpen,
    deleteModal.isOpen, verificationResult?.isOpen, renaming
  ])

  /* ── Actions: Rename, Verify, Convert, Delete ── */
  const startRename = (file: FileInfo) => {
    setRenaming({ path: file.path, name: file.name })
    setTimeout(() => renameInputRef.current?.select(), 50)
  }

  const commitRename = async () => {
    if (!renaming || renameCommittingRef.current) return
    renameCommittingRef.current = true
    const parent = getParentPath(renaming.path)
    const newName = renaming.name.trim()
    if (!newName || /[<>:"/\\|?*]/.test(newName)) {
      showMsg('Invalid file name', 'error')
      setRenaming(null)
      renameCommittingRef.current = false
      return
    }
    const newPath = parent ? joinPath(parent, newName) : newName
    if (newPath === renaming.path) {
      setRenaming(null)
      renameCommittingRef.current = false
      return
    }
    try {
      await invoke('rename_file', { oldPath: renaming.path, newPath })
      showMsg('Renamed successfully', 'success')
      loadDirectory(currentPath || undefined, false)
    } catch (error) {
      showMsg(`Rename failed: ${error}`, 'error')
    } finally {
      setRenaming(null)
      renameCommittingRef.current = false
    }
  }

  const handleVerify = async (file: FileInfo) => {
    setVerifying(true)
    showMsg(`Verifying integrity of ${file.name}...`, 'info')
    try {
      const result = await invoke<{ valid: boolean; entries: number; total_size: number; error: string | null }>('verify_archive', { archivePath: file.path, password: null })
      if (result) {
        setVerificationResult({
          isOpen: true,
          archivePath: file.path,
          valid: result.valid,
          archiveName: file.name,
          entries: result.entries,
          totalSize: result.total_size,
          error: result.error,
        })
        if (result.valid) {
          showMsg(`✓ ${file.name}: Verified 100% healthy`, 'success')
        } else {
          showMsg(`✕ ${file.name}: Integrity error detected`, 'error')
        }
      }
    } catch (error) {
      showMsg(`Verification failed: ${error}`, 'error')
      setVerificationResult({
        isOpen: true,
        archivePath: file.path,
        valid: false,
        archiveName: file.name,
        entries: 0,
        totalSize: 0,
        error: String(error),
      })
    } finally {
      setVerifying(false)
    }
  }

  const handleConvert = async (file: FileInfo) => {
    let dest = ''
    if (file.path.toLowerCase().endsWith('.dzip')) {
      dest = file.path.slice(0, -5) + '.zip'
    } else {
      const ext = getFileExtension(file.path)
      dest = (ext ? file.path.slice(0, -ext.length) : file.path) + '.dzip'
    }
    setBusy(true)
    showMsg(`Converting ${file.name} to ${getPathBaseName(dest)}...`, 'info')
    try {
      await invoke('convert_archive', { source: file.path, dest, password: null })
      showMsg('Converted successfully', 'success')
      loadDirectory(currentPath || undefined, false)
    } catch (error) {
      showMsg(`Conversion failed: ${error}`, 'error')
    } finally {
      setBusy(false)
    }
  }

  const confirmDeleteTargets = (targets: FileInfo[], isSecure = false) => {
    if (targets.length === 0) return
    setDeleteModal({
      isOpen: true,
      isSecure,
      targets: targets.map(t => ({ name: t.name, path: t.path, size: t.size, is_dir: t.is_dir })),
    })
  }

  const executeDeletion = async () => {
    if (deleteModal.targets.length === 0) return
    setDeleteBusy(true)
    try {
      for (const target of deleteModal.targets) {
        if (deleteModal.isSecure) {
          await invoke('delete_file_secure', { path: target.path, options: { secure: true } })
        } else {
          await invoke('delete_file', { path: target.path })
        }
      }
      showMsg(
        deleteModal.isSecure
          ? `Permanently shredded ${deleteModal.targets.length} item(s)`
          : `Deleted ${deleteModal.targets.length} item(s)`,
        'success'
      )
      setDeleteModal(prev => ({ ...prev, isOpen: false }))
      clearSelection()
      loadDirectory(currentPath || undefined, false)
    } catch (error) {
      showMsg(`Deletion failed: ${error}`, 'error')
    } finally {
      setDeleteBusy(false)
    }
  }

  const handleFindDuplicates = async () => {
    if (!currentPath) return
    setFindingDups(true)
    try {
      const result: DuplicateGroup[] = await invoke('find_duplicate_files', { paths: [currentPath] })
      setDuplicates(result)
      if (result.length === 0) showMsg('No duplicate files found', 'success')
    } catch (error) {
      showMsg(`Duplicate search failed: ${error}`, 'error')
    }
    setFindingDups(false)
  }

  const handleContextMenu = (e: React.MouseEvent, file: FileInfo) => {
    e.preventDefault()
    if (!selectedFiles.has(file.path)) {
      setSelectedFiles(new Set([file.path]))
    }
    setCtxMenu({ x: e.clientX, y: e.clientY, file })
  }

  const selectedFileObjects = useMemo(() => {
    return displayedFiles.filter(f => selectedFiles.has(f.path))
  }, [displayedFiles, selectedFiles])

  const canSecureDelete = useMemo(() => {
    return !archiveContext && selectedFileObjects.some(f => !f.is_dir)
  }, [archiveContext, selectedFileObjects])

  /* ── Context Menu items ── */
  const ctxItems: ContextMenuItem[] = useMemo(() => {
    if (!ctxMenu?.file) return []

    if (archiveContext) {
      const isZipArc = archiveContext.archivePath.toLowerCase().endsWith('.zip')
      return [
        ...(!ctxMenu.file.is_dir ? [{
          label: 'Quick View (Preview)',
          action: async () => {
            try {
              showMsg(`Opening preview for ${ctxMenu.file!.name}...`, 'info')
              await invoke<string>('preview_archive_entry', {
                archivePath: archiveContext.archivePath,
                entryPath: ctxMenu.file!.path,
                password: null,
              })
            } catch (err) {
              showMsg(`Preview failed: ${err}`, 'error')
            }
          },
        } as ContextMenuItem] : []),
        {
          label: 'Extract Selected',
          action: () => navigate('/extract', {
            state: {
              archivePath: archiveContext.archivePath,
              selectedItems: Array.from(selectedFiles.size ? selectedFiles : [ctxMenu.file!.path]),
            }
          }),
        },
        {
          label: 'Extract Entire Archive',
          action: () => navigate('/extract', { state: { archivePath: archiveContext.archivePath } }),
        },
        ...(isZipArc ? [
          { label: '', action: () => {}, separator: true } as ContextMenuItem,
          {
            label: 'Add File to ZIP...',
            action: async () => {
              const picked = await safeOpenDialog({ title: 'Select File to Add to ZIP', multiple: false })
              if (!picked) return
              try {
                const added = await invoke<number>('add_files_to_archive', {
                  archivePath: archiveContext.archivePath,
                  files: [picked],
                })
                showMsg(`Added ${added} file(s) to archive`, 'success')
                openArchiveInBrowser(archiveContext.archivePath, archiveContext.archiveName)
              } catch (err) {
                showMsg(`Failed to add file: ${err}`, 'error')
              }
            },
          } as ContextMenuItem,
          {
            label: 'Delete from Archive',
            action: async () => {
              const targets = Array.from(selectedFiles.size ? selectedFiles : [ctxMenu.file!.path])
              try {
                const removed = await invoke<number>('delete_archive_entries', {
                  archivePath: archiveContext.archivePath,
                  entriesToDelete: targets,
                })
                showMsg(`Removed ${removed} entry(s) from archive`, 'success')
                openArchiveInBrowser(archiveContext.archivePath, archiveContext.archiveName)
              } catch (err) {
                showMsg(`Failed to delete from archive: ${err}`, 'error')
              }
            },
          } as ContextMenuItem,
          {
            label: 'Archive Comment...',
            action: async () => {
              try {
                const current = await invoke<string>('get_archive_comment', { archivePath: archiveContext.archivePath })
                const next = window.prompt('ZIP Archive Comment:', current || '')
                if (next !== null) {
                  await invoke('set_zip_comment', { archivePath: archiveContext.archivePath, comment: next })
                  showMsg('Archive comment updated', 'success')
                }
              } catch (err) {
                showMsg(`Failed to update comment: ${err}`, 'error')
              }
            },
          } as ContextMenuItem,
        ] : []),
        { label: '', action: () => {}, separator: true },
        {
          label: 'Copy Item Path',
          action: () => {
            const p = (ctxMenu.file!.path || '').replace(/\//g, '\\')
            navigator.clipboard?.writeText(p)
            showMsg('Path copied to clipboard', 'success')
          },
        },
      ]
    }

    return [
      ...(ctxMenu.file.is_dir ? [
        { label: 'Open in New Tab', action: () => addTab(ctxMenu.file!.path) } as ContextMenuItem,
        {
          label: isBookmarked(ctxMenu.file.path) ? 'Remove from Favorites' : '⭐ Add to Favorites',
          action: () => {
            const was = isBookmarked(ctxMenu.file!.path)
            toggleBookmark(ctxMenu.file!.path)
            showMsg(was ? `Removed from Favorites` : `⭐ Added "${ctxMenu.file!.name}" to Favorites`, 'success')
          },
        } as ContextMenuItem,
        { label: '', action: () => {}, separator: true } as ContextMenuItem,
      ] : []),
      ...(isArchiveFile(ctxMenu.file.name) ? [
        {
          label: 'Browse Contents (Inspect)',
          action: () => openArchiveInBrowser(ctxMenu.file!.path, ctxMenu.file!.name),
        } as ContextMenuItem,
        {
          label: 'Extract Here (Smart Unpack)',
          action: () => navigate('/extract', { state: { archivePath: ctxMenu.file!.path } }),
        } as ContextMenuItem,
        {
          label: 'Verify Integrity',
          action: () => handleVerify(ctxMenu.file!),
        } as ContextMenuItem,
        {
          label: 'Convert Format...',
          action: () => handleConvert(ctxMenu.file!),
        } as ContextMenuItem,
        { label: '', action: () => {}, separator: true } as ContextMenuItem,
      ] : []),
      {
        label: 'Add to Archive...',
        shortcut: 'Ctrl+N',
        action: () => {
          const targets = selectedFiles.size > 0 && selectedFiles.has(ctxMenu.file!.path)
            ? Array.from(selectedFiles)
            : [ctxMenu.file!.path]
          openCompressModal(targets, undefined, false)
        },
      },
      {
        label: 'Create DodaZIP Vault...',
        action: () => {
          const targets = selectedFiles.size > 0 && selectedFiles.has(ctxMenu.file!.path)
            ? Array.from(selectedFiles)
            : [ctxMenu.file!.path]
          openCompressModal(targets, undefined, true)
        },
      },
      { label: 'Rename', action: () => startRename(ctxMenu.file!) },
      ...(!ctxMenu.file.is_dir
        ? [{
            label: 'Calculate Checksums (CRC32 / MD5 / SHA / BLAKE3)...',
            action: () => setChecksumPath(ctxMenu.file!.path),
          } as ContextMenuItem]
        : []),
      { label: '', action: () => {}, separator: true },
      {
        label: 'Move to Recycle Bin',
        shortcut: 'Del',
        action: () => {
          const targets = selectedFiles.has(ctxMenu.file!.path)
            ? selectedFileObjects
            : [ctxMenu.file!]
          confirmDeleteTargets(targets, false)
        },
      },
      ...(!ctxMenu.file.is_dir
        ? [{
            label: 'Secure Shred (Permanent)',
            action: () => {
              const targets = selectedFiles.has(ctxMenu.file!.path)
                ? selectedFileObjects.filter(f => !f.is_dir)
                : [ctxMenu.file!]
              confirmDeleteTargets(targets, true)
            },
          } as ContextMenuItem]
        : []),
    ]
  }, [ctxMenu, archiveContext, selectedFiles, currentPath, navigate, openArchiveInBrowser, addTab, selectedFileObjects, bookmarks])

  /* ── Tab Context Menu Items ── */
  const tabCtxItems: ContextMenuItem[] = tabCtxMenu ? [
    { label: 'New Tab', shortcut: 'Ctrl+T', action: () => addTab(tabCtxMenu.tab.path) },
    { label: 'Duplicate Tab', action: () => duplicateTab(tabCtxMenu.tab.id) },
    { label: '', action: () => {}, separator: true },
    { label: 'Close Tab', shortcut: 'Ctrl+W', action: () => closeTab(tabCtxMenu.tab.id) },
    {
      label: 'Close Other Tabs',
      disabled: tabs.length <= 1,
      action: () => closeOtherTabs(tabCtxMenu.tab.id),
    },
    {
      label: 'Close Tabs to the Right',
      disabled: tabs.findIndex(t => t.id === tabCtxMenu.tab.id) >= tabs.length - 1,
      action: () => closeTabsToRight(tabCtxMenu.tab.id),
    },
    { label: '', action: () => {}, separator: true },
    {
      label: 'Copy Path',
      action: () => {
        navigator.clipboard?.writeText(tabCtxMenu.tab.path)
        showMsg('Path copied to clipboard', 'success')
      },
    },
  ] : []

  /* ── Bookmark Context Menu Items ── */
  const bookmarkCtxItems: ContextMenuItem[] = bookmarkCtxMenu ? [
    {
      label: `Open "${bookmarkCtxMenu.bookmark.label}"`,
      action: () => {
        goToPath(bookmarkCtxMenu.bookmark.path)
        setBookmarkCtxMenu(null)
      },
    },
    {
      label: 'Open in New Tab',
      action: () => {
        addTab(bookmarkCtxMenu.bookmark.path)
        setBookmarkCtxMenu(null)
      },
    },
    { label: '', action: () => {}, separator: true },
    {
      label: 'Remove Bookmark',
      danger: true,
      action: () => {
        const next = bookmarks.filter((_, j) => j !== bookmarkCtxMenu.index)
        setBookmarks(next)
        preferences.bookmarks = next
        setBookmarkCtxMenu(null)
      },
    },
  ] : []

  const selectedArchive = useMemo(() => {
    if (selectedFiles.size === 1 && !archiveContext) {
      const selectedPath = Array.from(selectedFiles)[0]
      const file = filteredFiles.find(f => f.path === selectedPath)
      if (file && isArchiveFile(file.name)) return file
    }
    return null
  }, [selectedFiles, filteredFiles, archiveContext])

  const [archiveMetadata, setArchiveMetadata] = useState<ArchiveMetadata | null>(null)

  useEffect(() => {
    let cancelled = false
    setArchiveMetadata(null)
    if (selectedArchive) {
      invoke<ArchiveMetadata>('get_archive_metadata', { archivePath: selectedArchive.path, password: null })
        .then((meta) => { if (!cancelled && meta) setArchiveMetadata(meta) })
        .catch(() => { if (!cancelled) setArchiveMetadata(null) })
    } else if (archiveContext) {
      invoke<ArchiveMetadata>('get_archive_metadata', { archivePath: archiveContext.archivePath, password: null })
        .then((meta) => { if (!cancelled && meta) setArchiveMetadata(meta) })
        .catch(() => { if (!cancelled) setArchiveMetadata(null) })
    } else {
      setArchiveMetadata(null)
    }
    return () => { cancelled = true }
  }, [selectedArchive, archiveContext])

  const handleRowClick = (file: FileInfo, i: number, e: React.MouseEvent) => {
    if (file.name === '..') return
    if (e.shiftKey && lastClickedRef.current >= 0 && lastClickedRef.current < filteredFiles.length) {
      const start = Math.min(lastClickedRef.current, i)
      const end = Math.max(lastClickedRef.current, i)
      const next = new Set(selectedFiles)
      for (let j = start; j <= end; j++) {
        if (filteredFiles[j].name !== '..') {
          next.add(filteredFiles[j].path)
        }
      }
      setSelectedFiles(next)
    } else if (e.ctrlKey || e.metaKey) {
      const next = new Set(selectedFiles)
      if (next.has(file.path)) {
        next.delete(file.path)
      } else {
        next.add(file.path)
      }
      setSelectedFiles(next)
    } else {
      setSelectedFiles(new Set([file.path]))
    }
    lastClickedRef.current = i
  }

  useEffect(() => {
    let unlisten: (() => void) | undefined
    safeListen<{ paths: string[] }>('tauri://drag-drop', (event) => {
      if (event.payload?.paths?.length) {
        openCompressModal(event.payload.paths)
      }
    }).then(fn => { unlisten = fn })
    return () => { if (unlisten) unlisten() }
  }, [openCompressModal])

  return (
    <div
      className="app-shell"
      onDragOver={(e) => { e.preventDefault(); setDragOver(true) }}
      onDragLeave={() => setDragOver(false)}
      onDrop={(e) => {
        e.preventDefault()
        setDragOver(false)
        const dropped = Array.from(e.dataTransfer.files).map(f => (f as any).path).filter(Boolean)
        if (dropped.length) {
          openCompressModal(dropped)
        }
      }}
    >
      {/* ═══ Windows 11 Fluent App Title Bar with Luminous Aurora ═══ */}
      <div className="app-title-bar">
        <div className="app-title-left">
          <img
            src="/icons/cg_header_logo.png"
            alt="DodaZIP Vault Logo"
            className="app-title-logo"
            onError={(e) => { e.currentTarget.src = '/dodazip_icon.webp' }}
          />
          <span className="app-title-brand">
            <span className="title-doda">Doda</span>
            <span className="title-zip">ZIP</span>
          </span>
          <span
            style={{
              fontSize: 10.5,
              fontWeight: 700,
              padding: '2px 7px',
              borderRadius: 999,
              background: 'rgba(255,255,255,0.18)',
              border: '1px solid rgba(255,255,255,0.28)',
              color: '#ffffff',
              letterSpacing: '0.02em',
              marginLeft: 6,
            }}
            title={`DodaZIP v${CURRENT_VERSION}`}
          >
            v{CURRENT_VERSION}
          </span>
          <span className="title-pipe">|</span>
          <span className="app-title-tagline">Compress • Encrypt • Protect</span>
        </div>

        <div className="app-title-right">
          <div className="app-vault-badge" title="Cryptographic engine ready: XChaCha20-Poly1305 + Argon2id">
            <img src="/icons/status_shield_vector.svg" alt="Active" className="app-vault-shield-img" />
            <span className="app-vault-badge-text">Vault Engine Active</span>
          </div>

          <span className="title-pipe-light">|</span>

          <button
            type="button"
            className="app-theme-pill"
            onClick={cycleTheme}
            title={`Switch to ${theme === 'light' ? 'Dark' : 'Light'} theme`}
          >
            <span className="theme-sun-glyph">{theme === 'dark' ? '☽' : '☼'}</span>
            <span className="theme-text">{theme === 'dark' ? 'Dark ▾' : 'Light ▾'}</span>
          </button>
        </div>
      </div>
      {/* ═══ Update Available Notification Banner ═══ */}
      {updateNotice && (
        <div
          style={{
            background: 'linear-gradient(90deg, #1d4ed8 0%, #2563eb 100%)',
            color: '#ffffff',
            padding: '7px 18px',
            fontSize: 12,
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'space-between',
            boxShadow: '0 2px 8px rgba(0,0,0,0.2)',
            zIndex: 100,
            borderBottom: '1px solid rgba(255,255,255,0.15)',
          }}
        >
          <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
            <span>🚀</span>
            <span>
              <strong>DodaZip v{updateNotice.latestVersion}</strong> is available!
            </span>
          </div>
          <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
            <button
              onClick={() => safeOpenUrl(updateNotice.downloadUrl)}
              style={{
                background: '#ffffff',
                color: '#1d4ed8',
                border: 'none',
                padding: '3px 12px',
                borderRadius: 4,
                fontSize: 11,
                fontWeight: 700,
                cursor: 'pointer',
              }}
            >
              Download Update
            </button>
            <button
              onClick={() => setUpdateNotice(null)}
              style={{
                background: 'transparent',
                border: 'none',
                color: 'rgba(255,255,255,0.8)',
                cursor: 'pointer',
                fontSize: 14,
                padding: '0 4px',
              }}
              title="Dismiss"
            >
              ✕
            </button>
          </div>
        </div>
      )}

      {/* ═══ Top High-Trust Toolbar ═══ */}
      <Toolbar
        onNew={async () => {
          if (selectedFiles.size > 0) {
            openCompressModal(Array.from(selectedFiles), undefined, false)
          } else {
            const picked = await safePickArchiveOrFile(currentPath)
            if (picked) {
              openCompressModal([picked], undefined, false)
            } else {
              openCompressModal([], undefined, false)
            }
          }
        }}
        onOpen={handleOpenAction}
        onAdd={() => {
          if (selectedFiles.size > 0) {
            openCompressModal(Array.from(selectedFiles), undefined, false)
          } else {
            showMsg('Select one or more files or folders in the list to add to an archive.', 'info')
          }
        }}
        onExtract={() => {
          if (archiveContext) {
            navigate('/extract', { state: { archivePath: archiveContext.archivePath } })
          } else if (selectedArchive) {
            navigate('/extract', { state: { archivePath: selectedArchive.path } })
          } else {
            navigate('/extract')
          }
        }}
        onEncrypt={() => openCompressModal(Array.from(selectedFiles), undefined, true)}
        onDecrypt={handleDecryptAction}
        onVerify={() => {
          if (selectedArchive) handleVerify(selectedArchive)
          else showMsg('Select an archive to verify cryptographic integrity.', 'info')
        }}
        onSplit={handleSplitAction}
        onJoin={handleJoinAction}
        onRepair={handleRepairAction}
        onConvert={() => {
          if (selectedArchive) handleConvert(selectedArchive)
        }}
        onSfx={handleSfxAction}
        onBenchmark={() => setShowBenchmark(true)}
        onOptimize={handleFindDuplicates}
        onSettings={() => setShowSettings(true)}
        onAbout={() => setShowAbout(true)}
        onHelp={() => safeOpenUrl('https://dodatech.com/docs/dodazip/')}
        addDisabled={selectedFiles.size === 0}
        isArchiveMode={Boolean(archiveContext)}
        archiveName={archiveContext?.archiveName}
        onTestIntegrity={archiveContext ? () => handleVerify({
          path: archiveContext.archivePath,
          name: archiveContext.archiveName,
          size: archiveContext.totalSize,
          is_dir: false,
          is_file: true
        }) : undefined}
        onCloseArchive={archiveContext ? exitArchiveMode : undefined}
        selectedArchive={selectedArchive}
        onInspectArchive={(file) => openArchiveInBrowser(file.path, file.name)}
        onVerifyArchive={(file) => handleVerify(file)}
        onConvertArchive={(file) => handleConvert(file)}
        selectedCount={selectedFiles.size}
        onRename={() => {
          if (selectedFileObjects.length === 1) startRename(selectedFileObjects[0])
        }}
        onDelete={() => confirmDeleteTargets(selectedFileObjects, false)}
        onSecureDelete={() => confirmDeleteTargets(selectedFileObjects.filter(f => !f.is_dir), true)}
        canSecureDelete={canSecureDelete}
        onChecksum={() => {
          if (selectedFileObjects.length === 1 && !selectedFileObjects[0].is_dir) {
            setChecksumPath(selectedFileObjects[0].path)
          }
        }}
      />

      {message && (
        <div className="header-bar" style={{ padding: '4px 10px', minHeight: 0 }}>
          <Message text={message} type={msgType} />
        </div>
      )}

      {/* ═══ Main Split Layout (Sidebar + Work Area) ═══ */}
      <div className="app-body">
        {/* Left Quick Access Sidebar matching ChatGPT Mockup */}
        <aside className="app-sidebar">
          {/* SECTION 1: QUICK ACCESS */}
          <div className="sidebar-section">
            <div className="sidebar-heading">
              <span className="sidebar-heading-bolt">⚡</span> Quick Access
            </div>
            <div
              className={`sidebar-item ${isQuickAccessActive(userDirs.desktop) ? 'active' : ''}`}
              onClick={() => goToPath(userDirs.desktop)}
              title="Desktop"
            >
              <IconSidebarDesktop size={18} />
              <span className="sidebar-label">Desktop</span>
            </div>
            <div
              className={`sidebar-item ${isQuickAccessActive(userDirs.downloads) ? 'active' : ''}`}
              onClick={() => goToPath(userDirs.downloads)}
              title="Downloads"
            >
              <IconSidebarDownloads size={18} />
              <span className="sidebar-label">Downloads</span>
            </div>
            <div
              className={`sidebar-item ${isQuickAccessActive(userDirs.documents) ? 'active' : ''}`}
              onClick={() => goToPath(userDirs.documents)}
              title="Documents"
            >
              <IconSidebarDocuments size={18} />
              <span className="sidebar-label">Documents</span>
            </div>
            <div
              className={`sidebar-item ${isQuickAccessActive(userDirs.pictures) ? 'active' : ''}`}
              onClick={() => goToPath(userDirs.pictures)}
              title="Pictures"
            >
              <IconSidebarPictures size={18} />
              <span className="sidebar-label">Pictures</span>
            </div>
            <div
              className={`sidebar-item ${isQuickAccessActive(userDirs.music) ? 'active' : ''}`}
              onClick={() => goToPath(userDirs.music)}
              title="Music"
            >
              <IconSidebarMusic size={18} />
              <span className="sidebar-label">Music</span>
            </div>
            <div
              className={`sidebar-item ${isQuickAccessActive(userDirs.videos) ? 'active' : ''}`}
              onClick={() => goToPath(userDirs.videos)}
              title="Videos"
            >
              <IconSidebarVideos size={18} />
              <span className="sidebar-label">Videos</span>
            </div>
            <div
              className="sidebar-item"
              onClick={() => {
                setFilterQuery(prev => prev ? '' : '.dzip|.zip|.7z|.rar')
                showMsg('Filtering directory to archives', 'info')
              }}
              title="Filter view to archive files"
            >
              <IconSidebarClock size={18} />
              <span className="sidebar-label">Recent Archives</span>
            </div>
            <div
              className={`sidebar-item ${isBookmarked(currentPath) ? 'active' : ''}`}
              onClick={() => {
                const was = isBookmarked(currentPath)
                toggleBookmark(currentPath)
                showMsg(was ? `Removed from Favorites` : `⭐ Added "${getPathBaseName(currentPath)}" to Favorites`, 'success')
              }}
              title={isBookmarked(currentPath) ? 'Remove current folder from Favorites' : 'Add current folder to Favorites'}
            >
              <IconSidebarStar size={18} />
              <span className="sidebar-label">{isBookmarked(currentPath) ? 'Favorited ★' : 'Add to Favorites'}</span>
            </div>
            <div
              className={`sidebar-item ${selectedArchive ? 'active' : ''}`}
              onClick={() => {
                if (selectedArchive) {
                  openArchiveInBrowser(selectedArchive.path, selectedArchive.name)
                } else {
                  openCompressModal(Array.from(selectedFiles), undefined, true)
                }
              }}
              title="Encrypted archive vault management (Zero-Knowledge .dzip container)"
            >
              <IconSidebarVault size={18} />
              <span className="sidebar-label">DodaZIP Vault</span>
            </div>
          </div>

          {/* SECTION: SAVED FAVORITES */}
          {bookmarks.length > 0 && (
            <>
              <div className="sidebar-separator" />
              <div className="sidebar-section">
                <div className="sidebar-heading" style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                  <span>⭐ Favorites ({bookmarks.length})</span>
                </div>
                {bookmarks.map((b, i) => {
                  const active = isQuickAccessActive(b.path)
                  return (
                    <div
                      key={i}
                      className={`sidebar-item ${active ? 'active' : ''}`}
                      onClick={() => goToPath(b.path)}
                      title={b.path}
                      onContextMenu={(e) => {
                        e.preventDefault()
                        setBookmarkCtxMenu({ x: e.clientX, y: e.clientY, index: i, bookmark: b })
                      }}
                      style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between' }}
                    >
                      <div style={{ display: 'flex', alignItems: 'center', gap: 8, overflow: 'hidden' }}>
                        <IconFolder size={18} />
                        <span className="sidebar-label" style={{ overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                          {b.label}
                        </span>
                      </div>
                      <button
                        className="sidebar-del-btn"
                        title="Remove from Favorites"
                        onClick={(e) => {
                          e.stopPropagation()
                          const next = bookmarks.filter((_, j) => j !== i)
                          setBookmarks(next)
                          preferences.bookmarks = next
                          showMsg(`Removed "${b.label}" from Favorites`, 'info')
                        }}
                        style={{
                          background: 'none',
                          border: 'none',
                          cursor: 'pointer',
                          color: 'var(--text-muted)',
                          fontSize: 14,
                          padding: '0 4px',
                        }}
                      >
                        ×
                      </button>
                    </div>
                  )
                })}
              </div>
            </>
          )}

          <div className="sidebar-separator" />

          {/* SECTION 2: THIS PC */}
          <div className="sidebar-section">
            <div className="sidebar-heading">
              <span className="sidebar-heading-icon">💻</span> This PC
            </div>
            {systemDrives.map((drive) => {
              const active = isDriveActive(drive.path)
              return (
                <div
                  key={drive.path}
                  className={`sidebar-item ${active ? 'active' : ''}`}
                  onClick={() => goToPath(drive.path)}
                  title={drive.label}
                >
                  {drive.drive_type === 'removable' ? (
                    <IconSidebarUsb size={18} />
                  ) : drive.drive_type === 'remote' ? (
                    <IconSidebarNetwork size={18} />
                  ) : (
                    <IconSidebarDisk size={18} />
                  )}
                  <span className="sidebar-label">{drive.label}</span>
                </div>
              )
            })}
          </div>

          {/* SECTION 3: DODAZIP FEATURES CARD (matching ChatGPT Mockup) */}
          <div className="sidebar-features-card">
            <div className="sidebar-features-top">
              <img src="/icons/sidebar_shield_lock.png" alt="DodaZIP Shield" className="sidebar-features-shield" />
              <div className="sidebar-features-info">
                <div className="sidebar-features-title">DodaZIP Features</div>
                <div
                  className="sidebar-features-item"
                  onClick={() => openCompressModal(Array.from(selectedFiles), undefined, true)}
                  title="Open Encryption & Vault"
                >
                  <span className="check-mark">✔</span> Encryption &amp; Security
                </div>
                <div
                  className="sidebar-features-item"
                  onClick={() => handleRepairAction()}
                  title="Open Archive Self-Healing Repair"
                >
                  <span className="check-mark">✔</span> Archive Repair
                </div>
                <div
                  className="sidebar-features-item"
                  onClick={() => showMsg('Cloud Integration is coming in a future update.', 'info')}
                  title="Cloud Integration (Coming Soon)"
                  style={{ opacity: 0.7, cursor: 'default' }}
                >
                  <span className="check-mark">⏳</span> Cloud Integration
                </div>
                <div
                  className="sidebar-features-item"
                  onClick={() => showMsg('Password Manager integration is coming in a future update.', 'info')}
                  title="Password Manager (Coming Soon)"
                  style={{ opacity: 0.7, cursor: 'default' }}
                >
                  <span className="check-mark">⏳</span> Password Manager
                </div>
              </div>
            </div>
            <button className="sidebar-features-btn" onClick={() => setShowAbout(true)} title="Explore Enterprise Features">
              Explore More...
            </button>
          </div>
        </aside>

        {/* Right Main Work Area */}
        <div className="app-main">
          {/* Multi-Tab Bar (Only shown when multiple tabs are open) */}
          {tabs.length > 1 && (
            <div
              className="tab-bar"
              onDoubleClick={(e) => {
                if ((e.target as HTMLElement).classList.contains('tab-bar')) {
                  addTab(currentPath)
                }
              }}
              title="Double-click empty space for new tab"
            >
              {tabs.map((tab, idx) => (
                <div
                  key={tab.id}
                  className={`tab-item ${tab.id === activeTabId ? 'tab-active' : ''}`}
                  onClick={() => switchTab(tab.id)}
                  onAuxClick={(e) => {
                    if (e.button === 1) {
                      e.preventDefault()
                      closeTab(tab.id, e)
                    }
                  }}
                  onContextMenu={(e) => {
                    e.preventDefault()
                    setTabCtxMenu({ x: e.clientX, y: e.clientY, tab })
                  }}
                  title={`${tab.label}\n${tab.path}${idx < 9 ? ` (Ctrl+${idx + 1})` : ''}\nMiddle-click to close`}
                >
                  <span className="tab-icon">
                    {tab.label.startsWith('📦') ? <IconDzip size={14} /> : <IconFolder size={14} />}
                  </span>
                  <span className="tab-label">{tab.label}</span>
                  {tabs.length > 1 && (
                    <button
                      className="tab-close"
                      onClick={(e) => closeTab(tab.id, e)}
                      title="Close tab (Ctrl+W, or Middle-Click)"
                    >
                      <IconX size={10} />
                    </button>
                  )}
                </div>
              ))}
              <button className="tab-new" onClick={() => addTab(currentPath)} title="New tab (Ctrl+T)">
                <IconAdd size={12} />
              </button>
            </div>
          )}

          {/* Navigation & Breadcrumbs Bar */}
          <div className="header-bar">
            <button
              className="up-btn"
              onClick={goUp}
              title={canGoUp ? 'Go up one level (Alt+Up)' : 'Already at root folder'}
              disabled={!canGoUp}
              style={{ opacity: canGoUp ? 1 : 0.35, cursor: canGoUp ? 'pointer' : 'default' }}
            >
              <IconUp size={16} />
            </button>

            <div className="breadcrumb">
              {breadcrumbs.map((seg, i) => (
                <React.Fragment key={i}>
                  <button
                    className="breadcrumb-btn"
                    onClick={() => handleBreadcrumbClick(seg)}
                    style={{
                      fontWeight: seg.path.startsWith('__ARCHIVE_') ? 600 : undefined,
                      color: seg.path.startsWith('__ARCHIVE_') ? 'var(--accent)' : undefined,
                    }}
                  >
                    {i === 0 && <IconHome size={14} />}
                    <span>{seg.label}</span>
                  </button>
                  {i < breadcrumbs.length - 1 && <span className="breadcrumb-sep">&gt;</span>}
                </React.Fragment>
              ))}
              {/* One-click Add/Remove from Favorites Star Button */}
              {!archiveContext && currentPath && (
                <button
                  className="breadcrumb-fav-star"
                  onClick={(e) => {
                    e.stopPropagation()
                    const was = isBookmarked(currentPath)
                    toggleBookmark(currentPath)
                    showMsg(was ? `Removed "${getPathBaseName(currentPath)}" from Favorites` : `⭐ Added "${getPathBaseName(currentPath)}" to Favorites`, 'success')
                  }}
                  title={isBookmarked(currentPath) ? 'Remove current folder from Favorites' : 'Add current folder to Favorites'}
                  style={{
                    all: 'unset',
                    cursor: 'pointer',
                    display: 'inline-flex',
                    alignItems: 'center',
                    padding: '2px 6px',
                    marginLeft: '6px',
                    borderRadius: '4px',
                    color: isBookmarked(currentPath) ? '#f59e0b' : 'var(--text-muted)',
                    fontSize: '15px',
                    lineHeight: 1,
                    transition: 'all 0.15s ease',
                  }}
                >
                  {isBookmarked(currentPath) ? '★' : '☆'}
                </button>
              )}
            </div>

            <div className="header-right-tools">
              {/* Favorites Manager Dropdown */}
              <div ref={bookmarksRef} style={{ position: 'relative' }}>
                <button
                  className={`header-tool-btn ${showBookmarks ? 'active' : ''}`}
                  onClick={() => setShowBookmarks(!showBookmarks)}
                  title="Favorites & Bookmarks"
                  style={{ color: isBookmarked(currentPath) ? '#f59e0b' : undefined }}
                >
                  <IconSidebarStar size={16} />
                </button>
                {showBookmarks && (
                  <div className="bookmark-popup">
                    <div className="bookmark-header">
                      <span style={{ fontWeight: 700, color: 'var(--text-primary)' }}>Favorites</span>
                      <button
                        className="bookmark-add-btn"
                        onClick={() => {
                          const was = isBookmarked(currentPath)
                          toggleBookmark(currentPath)
                          showMsg(was ? `Removed from Favorites` : `⭐ Added "${getPathBaseName(currentPath)}" to Favorites`, 'success')
                        }}
                      >
                        {isBookmarked(currentPath) ? '★ Remove Current' : '+ Add Current Folder'}
                      </button>
                    </div>
                    {bookmarks.length === 0 && (
                      <div className="bookmark-empty">
                        No favorite folders yet.<br />
                        Click "+ Add Current Folder" to bookmark this folder.
                      </div>
                    )}
                    {bookmarks.map((b, i) => (
                      <div
                        key={i}
                        className="bookmark-item"
                        onClick={() => {
                          goToPath(b.path)
                          setShowBookmarks(false)
                        }}
                      >
                        <span style={{ color: '#f59e0b', fontSize: 13 }}>⭐</span>
                        <span className="bookmark-label">{b.label}</span>
                        <span className="bookmark-path">{b.path}</span>
                        <button
                          className="bookmark-del"
                          title="Remove from favorites"
                          onClick={(e) => {
                            e.stopPropagation()
                            const next = bookmarks.filter((_, j) => j !== i)
                            setBookmarks(next)
                            preferences.bookmarks = next
                          }}
                        >
                          ×
                        </button>
                      </div>
                    ))}
                  </div>
                )}
              </div>
              <div className="search-box">
                <IconSearch size={14} />
                <input
                  className="search-input"
                  value={filterQuery}
                  onChange={(e) => setFilterQuery(e.target.value)}
                  placeholder="Search files..."
                  onKeyDown={(e) => { if (e.key === 'Escape') setFilterQuery('') }}
                />
                {filterQuery && (
                  <button className="search-clear" onClick={() => setFilterQuery('')} tabIndex={-1}>
                    <IconClear size={12} />
                  </button>
                )}
              </div>

              <button
                className={`header-tool-btn ${filterQuery ? 'active' : ''}`}
                title="Filter to Archives"
                onClick={() => {
                  setFilterQuery(prev => prev ? '' : '.dzip|.zip|.7z|.rar|.tar')
                }}
              >
                <IconFunnel size={14} />
              </button>
              <button
                className={`header-tool-btn ${viewMode === 'grid' ? 'active' : ''}`}
                title="Grid View (Icons)"
                onClick={() => handleSetViewMode('grid')}
              >
                <IconGrid size={14} />
              </button>
              <button
                className={`header-tool-btn ${viewMode === 'details' ? 'active' : ''}`}
                title="Details View (List)"
                onClick={() => handleSetViewMode('details')}
              >
                <IconList size={14} />
              </button>
              <button
                className="header-tool-btn"
                title="Refresh (F5)"
                onClick={() => {
                  if (archiveContext) {
                    openArchiveInBrowser(archiveContext.archivePath, archiveContext.archiveName)
                  } else {
                    loadDirectory(currentPath || undefined, false)
                  }
                }}
              >
                <IconRefresh size={14} />
              </button>
            </div>


          </div>

          {/* ═══ Archive Mode Inspection Banner ═══ */}
          {archiveContext && (
            <div className="archive-banner">
              <div className="archive-banner-left">
                <div className="archive-badge">
                  <IconDzip size={18} />
                </div>
                <div>
                  <div className="archive-banner-title">
                    {archiveContext.archiveName}
                    <span className="archive-tag">Archive Virtual View</span>
                  </div>
                  <div className="archive-banner-subtitle">
                    {archiveContext.entries.length} items · {formatSize(archiveContext.totalSize)} · Read-only Virtual View
                  </div>
                </div>
              </div>
              <div className="archive-banner-actions">
                <button
                  className="btn-primary-action"
                  onClick={() => navigate('/extract', { state: { archivePath: archiveContext.archivePath } })}
                  title="Extract all files from this archive"
                >
                  <IconExtract size={14} />
                  <span>Extract All</span>
                </button>
                {selectedFiles.size > 0 && (
                  <button
                    className="btn-secondary-action"
                    onClick={() => navigate('/extract', {
                      state: {
                        archivePath: archiveContext.archivePath,
                        selectedItems: Array.from(selectedFiles),
                      }
                    })}
                  >
                    <span>Extract Selected ({selectedFiles.size})</span>
                  </button>
                )}
                <button
                  className="btn-ghost-action"
                  onClick={() => handleVerify({
                    path: archiveContext.archivePath,
                    name: archiveContext.archiveName,
                    size: archiveContext.totalSize,
                    is_dir: false,
                    is_file: true,
                  })}
                  title="Verify CRC32 / BLAKE3 integrity of this archive"
                >
                  <IconShieldOk size={14} />
                  <span>Verify</span>
                </button>
                <button
                  className="btn-ghost-action"
                  onClick={exitArchiveMode}
                  title="Close archive and return to folder"
                >
                  <span>✕ Close</span>
                </button>
              </div>
            </div>
          )}

          {verifying && (
            <div className="header-bar" style={{ padding: '4px 10px', minHeight: 0 }}>
              <Message text="Verifying archive integrity..." type="info" />
            </div>
          )}

          {renaming && (
            <div className="header-bar" style={{ padding: '4px 10px', minHeight: 0 }}>
              <span style={{ fontSize: 12, color: 'var(--text-muted)', marginRight: 8 }}>Rename:</span>
              <input
                ref={renameInputRef}
                value={renaming.name}
                onChange={(e) => setRenaming({ ...renaming, name: e.target.value })}
                onKeyDown={(e) => { if (e.key === 'Enter') { e.preventDefault(); (e.target as HTMLInputElement).blur(); } if (e.key === 'Escape') setRenaming(null) }}
                onBlur={commitRename}
                className="rename-input"
                autoFocus
                style={{
                  flex: 1, padding: '3px 8px', fontSize: 13,
                  background: 'var(--bg-surface)', border: '1px solid var(--accent)',
                  borderRadius: 3, color: 'var(--text-primary)', outline: 'none',
                  fontFamily: 'inherit',
                }}
              />
            </div>
          )}

          {/* ═══ File List / Grid Display ═══ */}
          <div
            className="file-list-wrap"
            ref={fileListRef}
            onClick={(e) => { if ((e.target as HTMLElement).closest('tr, .file-grid-card') === null) clearSelection() }}
          >
            {viewMode === 'grid' ? (
              <div className="file-grid-container">
                {loading && (
                  <div className="loading-state" style={{ gridColumn: '1 / -1' }}>
                    <IconLoader size={28} />
                    <div>Loading files...</div>
                  </div>
                )}
                {!loading && filteredFiles.length === 0 && (
                  <div className="empty-state" style={{ gridColumn: '1 / -1' }}>
                    <IconEmptyFolder size={40} />
                    <div>{filterQuery ? 'No files match your filter' : (archiveContext ? 'This archive folder is empty' : 'This folder is empty')}</div>
                  </div>
                )}
                {!loading && filteredFiles.map((file, i) => {
                  const isSelected = selectedFiles.has(file.path)
                  return (
                    <div
                      key={file.path}
                      className={`file-grid-card ${isSelected ? 'selected' : ''}`}
                      onClick={(e) => handleRowClick(file, i, e)}
                      onDoubleClick={() => handleRowDoubleClick(file)}
                      onContextMenu={(e) => handleContextMenu(e, file)}
                      onAuxClick={(e) => {
                        if (e.button === 1 && file.is_dir && !archiveContext) {
                          e.preventDefault()
                          addTab(file.path)
                        }
                      }}
                      draggable={true}
                      onDragStart={(e) => {
                        e.preventDefault()
                        const dragPaths = selectedFiles.has(file.path) ? Array.from(selectedFiles) : [file.path]
                        if (archiveContext) {
                          safeStartArchiveDrag(archiveContext.archivePath, dragPaths)
                        } else {
                          safeStartDrag(dragPaths)
                        }
                      }}
                      title={`${file.name}\nType: ${file.file_type || getFileType(file.name, file.is_dir)}\nSize: ${file.size ? formatSize(file.size) : (file.is_dir ? 'Folder' : '0 B')}\nModified: ${formatDate(file.modified)}`}
                    >
                      {file.name !== '..' && (
                        <div
                          className="file-grid-checkbox"
                          onClick={(e) => {
                            e.stopPropagation()
                            toggleSelected(file.path)
                          }}
                        >
                          <input
                            type="checkbox"
                            checked={isSelected}
                            onChange={() => toggleSelected(file.path)}
                            onClick={(e) => e.stopPropagation()}
                            style={{ cursor: 'pointer', accentColor: 'var(--accent)' }}
                          />
                        </div>
                      )}
                      <div className="file-grid-icon-wrap">
                        <FileRowIcon name={file.name} isDir={file.is_dir} size={42} />
                      </div>
                      <div className="file-grid-name" title={file.name}>
                        {file.name}
                      </div>
                      <div className="file-grid-meta">
                        {file.is_dir ? 'Folder' : (file.size ? formatSize(file.size) : '0 B')}
                      </div>
                    </div>
                  )
                })}
              </div>
            ) : (
            <table>
              <thead>
                <tr>
                  <th style={{ width: 38, textAlign: 'center' }}>
                    {(() => {
                      const selectableFiles = filteredFiles.filter(f => f.name !== '..')
                      return (
                        <input
                          type="checkbox"
                          title="Select All / Clear (Ctrl+A)"
                          checked={selectableFiles.length > 0 && selectedFiles.size === selectableFiles.length}
                          ref={el => {
                            if (el) {
                              el.indeterminate = selectedFiles.size > 0 && selectedFiles.size < selectableFiles.length
                            }
                          }}
                          onChange={(e) => {
                            if (e.target.checked) {
                              setSelectedFiles(new Set(selectableFiles.map(f => f.path)))
                            } else {
                              setSelectedFiles(new Set())
                            }
                          }}
                          style={{ cursor: 'pointer', accentColor: 'var(--accent)' }}
                        />
                      )
                    })()}
                  </th>
                  <th className="sortable-th" onClick={() => toggleSort('name')}>
                    Name <SortIcon k="name" />
                  </th>
                  <th className="sortable-th" style={{ width: 160 }} onClick={() => toggleSort('modified')}>
                    Date Modified <SortIcon k="modified" />
                  </th>
                  <th className="sortable-th" style={{ width: 140 }} onClick={() => toggleSort('type')}>
                    Type <SortIcon k="type" />
                  </th>
                  <th className="size-cell sortable-th" style={{ width: 100 }} onClick={() => toggleSort('size')}>
                    Size <SortIcon k="size" />
                  </th>
                </tr>
              </thead>
              <tbody>
                {loading && (
                  <tr><td colSpan={5}>
                    <div className="loading-state">
                      <IconLoader size={28} />
                      <div>Loading files...</div>
                    </div>
                  </td></tr>
                )}
                {!loading && filteredFiles.length === 0 && (
                  <tr><td colSpan={5}>
                    <div className="empty-state">
                      <IconEmptyFolder size={40} />
                      <div>{filterQuery ? 'No files match your filter' : (archiveContext ? 'This archive folder is empty' : 'This folder is empty')}</div>
                    </div>
                  </td></tr>
                )}
                {filteredFiles.map((file, i) => (
                  <tr
                    key={file.path}
                    className={selectedFiles.has(file.path) ? 'selected' : ''}
                    onClick={(e) => handleRowClick(file, i, e)}
                    onDoubleClick={() => handleRowDoubleClick(file)}
                    onContextMenu={(e) => handleContextMenu(e, file)}
                    onAuxClick={(e) => {
                      if (e.button === 1 && file.is_dir && !archiveContext) {
                        e.preventDefault()
                        addTab(file.path)
                      }
                    }}
                    draggable={true}
                    onDragStart={(e) => {
                      e.preventDefault()
                      const dragPaths = selectedFiles.has(file.path)
                        ? Array.from(selectedFiles)
                        : [file.path]
                      if (archiveContext) {
                        safeStartArchiveDrag(archiveContext.archivePath, dragPaths)
                      } else {
                        safeStartDrag(dragPaths)
                      }
                    }}
                  >
                    <td style={{ textAlign: 'center' }} onClick={(e) => e.stopPropagation()}>
                      {file.name !== '..' && (
                        <input
                          type="checkbox"
                          checked={selectedFiles.has(file.path)}
                          onChange={() => toggleSelected(file.path)}
                          style={{ cursor: 'pointer', accentColor: 'var(--accent)' }}
                        />
                      )}
                    </td>
                    <td>
                      <span className="name-cell">
                        <FileRowIcon name={file.name} isDir={file.is_dir} />
                        <span>{file.name}</span>
                        {archiveContext && file.name.endsWith('.exe') && (
                          <span style={{ fontSize: 9, background: '#fee2e2', color: '#dc2626', padding: '1px 5px', borderRadius: 3, fontWeight: 700, marginLeft: 6 }}>
                            EXECUTABLE
                          </span>
                        )}
                      </span>
                    </td>
                    <td className="date-cell">
                      {formatDate(file.modified)}
                    </td>
                    <td className="type-cell" title={file.file_type || getFileType(file.name, file.is_dir)}>
                      {file.file_type || getFileType(file.name, file.is_dir)}
                    </td>
                    <td className="size-cell">{file.size ? formatSize(file.size) : (file.is_dir ? '—' : '0 B')}</td>
                  </tr>
                ))}
              </tbody>
            </table>
            )}
          </div>

          {/* ═══ Archive Details Panel matching ChatGPT Mockup ═══ */}
          {(selectedArchive || archiveContext) && (
            <div className="archive-details-panel">
              <div className="archive-details-container">
                {/* SECTION 1 – ARCHIVE INFORMATION */}
                <div className="archive-info-section">
                  <img
                    src="/icons/cg_header_logo.png"
                    alt="DodaZIP Archive"
                    className="archive-card-icon"
                  />
                  <div className="archive-card-content">
                    <div className="archive-card-title">
                      {selectedArchive ? selectedArchive.name : (archiveContext ? getPathBaseName(archiveContext.archivePath) : 'backup_vault.dzip')}
                    </div>
                    <div className="archive-card-subtitle">
                      {(() => {
                        const name = (selectedArchive ? selectedArchive.name : (archiveContext ? getPathBaseName(archiveContext.archivePath) : '')).toLowerCase()
                        const isEncrypted = Boolean(archiveMetadata?.is_encrypted)
                        if (name.endsWith('.dzip')) {
                          return isEncrypted ? 'DodaZIP Secure Vault (Encrypted)' : 'DodaZIP Archive Container'
                        }
                        if (name.endsWith('.zip')) {
                          return isEncrypted ? 'Universal ZIP (Encrypted)' : 'Universal ZIP Archive'
                        }
                        if (name.endsWith('.7z')) {
                          return isEncrypted ? '7-Zip Archive (Encrypted)' : '7-Zip Archive'
                        }
                        if (name.endsWith('.rar')) {
                          return isEncrypted ? 'RAR Archive (Encrypted)' : 'RAR Archive'
                        }
                        if (name.endsWith('.tar') || name.endsWith('.tar.gz') || name.endsWith('.tgz')) {
                          return 'Tarball Archive'
                        }
                        return isEncrypted ? 'Encrypted Archive' : 'Compressed Archive'
                      })()}
                    </div>
                    <div className="archive-card-metrics">
                      <span>Size: <strong>{archiveMetadata ? formatSize(archiveMetadata.archive_size) : (selectedArchive ? formatSize(selectedArchive.size) : '—')}</strong></span>
                      <span className="metric-sep">|</span>
                      <span>Uncompressed: <strong>{archiveMetadata && archiveMetadata.total_uncompressed_size ? formatSize(archiveMetadata.total_uncompressed_size) : '—'}</strong></span>
                      <span className="metric-sep">|</span>
                      <span>Files: <strong>{archiveMetadata ? archiveMetadata.file_count : (archiveContext?.entries ? archiveContext.entries.length : '—')}</strong></span>
                      <span className="metric-sep">|</span>
                      <span>Ratio: <strong>{archiveMetadata && archiveMetadata.compression_ratio ? `${archiveMetadata.compression_ratio.toFixed(2)}x` : '—'}</strong></span>
                    </div>
                    <div className="archive-card-security">
                      {(() => {
                        const name = (selectedArchive ? selectedArchive.name : (archiveContext ? getPathBaseName(archiveContext.archivePath) : '')).toLowerCase()
                        const isDzip = name.endsWith('.dzip')
                        if (archiveMetadata?.is_encrypted) {
                          return (
                            <>
                              <span className="security-icon-green">🔒</span>
                              <span className="archive-security-text">
                                {archiveMetadata.encryption_algorithm || (isDzip ? 'XChaCha20-Poly1305 (256-bit)' : 'Encrypted')}
                                {archiveMetadata.kdf ? ` • ${archiveMetadata.kdf}` : ''}
                                {archiveMetadata.has_ecc ? ' • Reed-Solomon' : ''}
                              </span>
                            </>
                          )
                        }
                        if (isDzip) {
                          return (
                            <>
                              <span className="security-icon-green">🛡️</span>
                              <span className="archive-security-text">
                                BLAKE3 Verified • Reed-Solomon Parity (Self-Healing)
                              </span>
                            </>
                          )
                        }
                        return (
                          <>
                            <span className="security-icon-green">📄</span>
                            <span className="archive-security-text">
                              Standard Archive • Unencrypted (CRC-32)
                            </span>
                          </>
                        )
                      })()}
                    </div>
                  </div>
                </div>

                {/* VERTICAL DIVIDER */}
                <div className="archive-panel-divider" />

                {/* SECTION 2 – ARCHIVE HEALTH */}
                <div className="archive-health-section">
                  <div className="health-left">
                    {archiveMetadata?.is_healthy === true ? (
                      <IconHealthCircleOk size={42} />
                    ) : (
                      <IconHealthCircleWarn size={42} />
                    )}
                    <div className="health-info">
                      <div className="health-title">
                        {archiveMetadata?.is_healthy === true
                          ? 'Archive is Healthy'
                          : archiveMetadata?.is_healthy === false
                          ? 'Integrity Error Detected'
                          : 'Archive Status Unverified'}
                      </div>
                      <div className="health-sub">
                        {archiveMetadata?.is_healthy === true
                          ? 'Cryptographic integrity verified'
                          : archiveMetadata?.is_healthy === false
                          ? 'Parity damage / checksum error'
                          : 'Click to test integrity'}
                      </div>
                    </div>
                  </div>
                  <button
                    type="button"
                    className="health-action-btn"
                    onClick={() => {
                      if (selectedArchive) {
                        handleVerify(selectedArchive)
                      } else if (archiveContext) {
                        handleVerify({ name: getPathBaseName(archiveContext.archivePath), path: archiveContext.archivePath, size: 0, is_dir: false, is_file: true })
                      }
                    }}
                    title="View integrity details and verification logs"
                  >
                    {archiveMetadata?.is_healthy === undefined ? 'Test Integrity...' : 'View Details...'}
                  </button>
                </div>
              </div>
            </div>
          )}

          {/* ═══ Status Bar with Aerodynamic Ribbon Swoosh ═══ */}
          <div className="status-bar">
            <div className="status-bar-left">
              <span className="status-ready-badge">
                <img src="/icons/status_shield_vector.svg" alt="Ready" className="status-shield-img" />
                <span className="status-ready-text">Ready</span>
              </span>
              <span className="status-sep">|</span>
              <span>{archiveContext ? `${archiveContext.entries.length} items` : `${files.length} items`}</span>
              {findingDups && (
                <>
                  <span className="status-sep">|</span>
                  <span>Searching duplicates...</span>
                </>
              )}
              {selectedFiles.size > 0 && (
                <>
                  <span className="status-sep">|</span>
                  <span>{selectedFiles.size} item{selectedFiles.size === 1 ? '' : 's'} selected{estimatedSize ? ` (${estimatedSize})` : ''}</span>
                </>
              )}
            </div>

            <div className="status-bar-right">
              <span className="status-sep">|</span>
              <button
                type="button"
                className="status-link-btn"
                onClick={() => safeOpenUrl('https://dodatech.com/docs/dodazip/')}
                title="Open Online Documentation (or press F1)"
              >
                Press F1 for Help
              </button>
              <span className="status-sep">|</span>
              <button
                type="button"
                className="status-link-btn status-link-brand"
                onClick={() => safeOpenUrl('https://dodatech.com')}
                title="Visit Official Website: DodaTech.com"
              >
                DodaTech.com
              </button>
              <span className="status-sep">|</span>
              <div
                className="status-brand-swoosh"
                role="button"
                tabIndex={0}
                onClick={() => setShowAbout(true)}
                onKeyDown={(e) => { if (e.key === 'Enter' || e.key === ' ') setShowAbout(true) }}
                title={`DodaZIP v${CURRENT_VERSION} - Click for About`}
                style={{
                  cursor: 'pointer',
                  display: 'inline-flex',
                  alignItems: 'center',
                  gap: 5,
                  padding: '2px 9px',
                  borderRadius: 999,
                  background: 'linear-gradient(135deg, rgba(37,99,235,0.14), rgba(79,70,229,0.14))',
                  border: '1px solid rgba(37,99,235,0.3)',
                  fontSize: 11,
                  fontWeight: 700,
                  color: 'var(--accent, #2563eb)',
                }}
              >
                <span>🛡️</span>
                <span>DodaZIP v{CURRENT_VERSION}</span>
              </div>
            </div>
          </div>
        </div>
      </div>

      {/* Duplicate results modal */}
      {duplicates !== null && duplicates.length > 0 && (
        <div className="modal-overlay" onClick={() => setDuplicates(null)}>
          <div className="modal-content" onClick={(e) => e.stopPropagation()}>
            <div className="modal-header">
              <span>Duplicate Files Found ({duplicates.length} groups)</span>
              <button className="modal-close" onClick={() => setDuplicates(null)}><IconX size={14} /></button>
            </div>
            <div className="modal-body">
              {duplicates.map((group, gi) => (
                <div key={gi} className="dup-group">
                  <div className="dup-header">{formatSize(group.size)} · {group.files.length} copies · {group.hash.slice(0, 12)}</div>
                  {group.files.map((f, fi) => (
                    <div key={fi} className="dup-file" title={f}>
                      <button
                        className="dup-open"
                        onClick={() => {
                          const p = getParentPath(f)
                          if (p) loadDirectory(p, true)
                        }}
                      >📁</button>
                      <span className="dup-path">{f}</span>
                    </div>
                  ))}
                </div>
              ))}
            </div>
          </div>
        </div>
      )}

      {/* Row Context Menu */}
      {ctxMenu && (
        <ContextMenu x={ctxMenu.x} y={ctxMenu.y} items={ctxItems} onClose={() => setCtxMenu(null)} />
      )}

      {/* Tab Context Menu */}
      {tabCtxMenu && (
        <ContextMenu x={tabCtxMenu.x} y={tabCtxMenu.y} items={tabCtxItems} onClose={() => setTabCtxMenu(null)} />
      )}

      {/* Bookmark Context Menu */}
      {bookmarkCtxMenu && (
        <ContextMenu
          x={bookmarkCtxMenu.x}
          y={bookmarkCtxMenu.y}
          items={bookmarkCtxItems}
          onClose={() => setBookmarkCtxMenu(null)}
        />
      )}

      {dragOver && (
        <div className="drag-overlay">
          <div className="drag-overlay-inner">
            <IconAdd size={40} /><br />
            Drop files here to compress
          </div>
        </div>
      )}

      <AboutModal isOpen={showAbout} onClose={() => setShowAbout(false)} />

      <BenchmarkModal isOpen={showBenchmark} onClose={() => setShowBenchmark(false)} />

      <SettingsModal
        isOpen={showSettings}
        onClose={() => setShowSettings(false)}
        onThemeChange={(newTheme) => setTheme(newTheme)}
      />

      <CompressModal
        isOpen={compressModal.isOpen}
        onClose={() => setCompressModal(prev => ({ ...prev, isOpen: false }))}
        selectedFiles={compressModal.selectedFiles}
        currentDir={compressModal.currentDir}
        vaultMode={compressModal.vaultMode}
        onSuccess={(createdArchive) => {
          loadDirectory(currentPath || undefined, false)
          showMsg(`${compressModal.vaultMode ? 'Secure Vault' : 'Archive'} created: ${getPathBaseName(createdArchive)}`, 'success')
        }}
      />

      <SfxModal
        isOpen={sfxModal.isOpen}
        onClose={() => setSfxModal(prev => ({ ...prev, isOpen: false }))}
        selectedFiles={sfxModal.selectedFiles}
        currentDir={sfxModal.currentDir}
        onSuccess={(createdSfx) => {
          loadDirectory(currentPath || undefined, false)
          showMsg(`Self-extracting executable created: ${getPathBaseName(createdSfx)}`, 'success')
        }}
      />

      {/* ═══ Archive Verification Modal ═══ */}
      {verificationResult && verificationResult.isOpen && (
        <div className="modal-backdrop-acrylic" onClick={() => setVerificationResult(null)}>
          <div className="modal-window-modern" style={{ maxWidth: 480 }} onClick={e => e.stopPropagation()}>
            <div className="modal-win-header">
              <div className="modal-win-title">
                <div
                  className="modal-win-icon-badge"
                  style={{
                    background: verificationResult.valid ? 'rgba(16, 185, 129, 0.15)' : 'rgba(239, 68, 68, 0.15)',
                    color: verificationResult.valid ? '#10b981' : '#ef4444',
                  }}
                >
                  {verificationResult.valid ? <IconShieldOk size={20} /> : <span style={{ fontSize: 16, fontWeight: 800 }}>✕</span>}
                </div>
                <div>
                  <span className="modal-win-title-text">
                    {verificationResult.valid ? 'Archive Integrity Verified' : 'Integrity Verification Failed'}
                  </span>
                  <span className="modal-win-subtitle">{verificationResult.archiveName}</span>
                </div>
              </div>
              <button
                type="button"
                className="modal-win-close-btn"
                onClick={() => setVerificationResult(null)}
                title="Close"
              >
                ✕
              </button>
            </div>

            <div className="modal-win-body" style={{ gap: 12 }}>
              {verificationResult.valid ? (
                <div className="verification-success-card">
                  <div className="verification-badge-pass">
                    <span>✓</span> <span>100% Cryptographically Sound</span>
                  </div>
                  <div style={{ fontSize: 12.5, color: 'var(--text-secondary)', lineHeight: 1.5, marginTop: 8 }}>
                    {verificationResult.archiveName.toLowerCase().endsWith('.dzip')
                      ? <>All <strong>{verificationResult.entries}</strong> files were checked against BLAKE3 cryptographic signatures. Deduplication chunks and self-healing parity records are intact.</>
                      : <>All <strong>{verificationResult.entries}</strong> files were checked against archive structural headers with no CRC/decompression errors.</>}
                  </div>
                  <div style={{ marginTop: 8, fontSize: 11.5, color: 'var(--text-muted)' }}>
                    Total uncompressed payload: <strong>{formatSize(verificationResult.totalSize)}</strong>
                  </div>
                </div>
              ) : (
                <div className="verification-error-card">
                  <div style={{ fontSize: 13, fontWeight: 700, color: '#ef4444', display: 'flex', alignItems: 'center', gap: 6 }}>
                    <span>⚠️</span> <span>Data Corruption Detected</span>
                  </div>
                  <div style={{ fontSize: 12, color: 'var(--text-secondary)', lineHeight: 1.4, marginTop: 6 }}>
                    {verificationResult.error || 'The archive structure could not be verified or payload checksum failed.'}
                  </div>
                </div>
              )}
            </div>

            <div className="modal-win-footer" style={{ justifyContent: 'flex-end', gap: 8 }}>
              {!verificationResult.valid && verificationResult.archiveName.toLowerCase().endsWith('.dzip') && (
                <button
                  type="button"
                  className="modal-btn-primary"
                  style={{ background: 'linear-gradient(135deg, #10b981, #059669)', borderColor: '#059669' }}
                  onClick={() => {
                    const p = verificationResult.archivePath
                    setVerificationResult(null)
                    handleRepairAction(p)
                  }}
                >
                  <span>🛠️ Attempt Parity Repair</span>
                </button>
              )}
              <button
                type="button"
                className="modal-btn-secondary"
                onClick={() => setVerificationResult(null)}
                autoFocus={verificationResult.valid}
              >
                {verificationResult.valid ? 'OK' : 'Close'}
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Delete / Secure Shred Confirmation Modal */}
      <DeleteConfirmModal
        isOpen={deleteModal.isOpen}
        isSecure={deleteModal.isSecure}
        targets={deleteModal.targets}
        busy={deleteBusy}
        onClose={() => setDeleteModal(prev => ({ ...prev, isOpen: false }))}
        onConfirm={executeDeletion}
      />

      {/* File Checksums Modal */}
      <ChecksumModal
        filePath={checksumPath}
        onClose={() => setChecksumPath(null)}
      />
    </div>
  )
}
