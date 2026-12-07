import { Bookmark } from '../types'

const KEYS = {
  lastDir: 'dodazip_last_dir',
  compression: 'dodazip_compression',
  theme: 'dodazip_theme',
  bookmarks: 'dodazip_bookmarks',
  tabs: 'dodazip_saved_tabs',
  autoCheckUpdates: 'dodazip_auto_check_updates',
  viewMode: 'dodazip_view_mode',
} as const

type Theme = 'light' | 'dark' | 'auto'
export type ViewMode = 'details' | 'grid'

export const preferences = {
  get viewMode(): ViewMode {
    const v = localStorage.getItem(KEYS.viewMode)
    return v === 'grid' ? 'grid' : 'details'
  },
  set viewMode(v: ViewMode) {
    localStorage.setItem(KEYS.viewMode, v)
  },

  get lastDir(): string {
    return localStorage.getItem(KEYS.lastDir) || ''
  },
  set lastDir(v: string) {
    localStorage.setItem(KEYS.lastDir, v)
  },

  get compression(): string {
    return localStorage.getItem(KEYS.compression) || 'balanced'
  },
  set compression(v: string) {
    localStorage.setItem(KEYS.compression, v)
  },

  get theme(): Theme {
    return (localStorage.getItem(KEYS.theme) as Theme) || 'light'
  },
  set theme(v: Theme) {
    localStorage.setItem(KEYS.theme, v)
  },

  get bookmarks(): Bookmark[] {
    try {
      return JSON.parse(localStorage.getItem(KEYS.bookmarks) || '[]')
    } catch { return [] }
  },
  set bookmarks(v: Bookmark[]) {
    localStorage.setItem(KEYS.bookmarks, JSON.stringify(v))
  },

  get savedTabs(): Array<{ id: string; path: string; label: string }> {
    try {
      return JSON.parse(localStorage.getItem(KEYS.tabs) || '[]')
    } catch { return [] }
  },
  set savedTabs(v: Array<{ id: string; path: string; label: string }>) {
    localStorage.setItem(KEYS.tabs, JSON.stringify(v))
  },

  get autoCheckUpdates(): boolean {
    const val = localStorage.getItem(KEYS.autoCheckUpdates)
    return val === null ? true : val === 'true'
  },
  set autoCheckUpdates(v: boolean) {
    localStorage.setItem(KEYS.autoCheckUpdates, String(v))
  },
}

export function resolveTheme(pref: Theme): 'light' | 'dark' {
  if (pref === 'auto') {
    if (typeof window !== 'undefined' && window.matchMedia) {
      return window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light'
    }
    return 'light'
  }
  return pref || 'light'
}
