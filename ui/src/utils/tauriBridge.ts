import { invoke as tauriInvoke } from '@tauri-apps/api/core'
import { listen as tauriListen, UnlistenFn, EventCallback } from '@tauri-apps/api/event'
import { FileInfo, DuplicateGroup } from '../types'

export const isTauri = (): boolean => {
  return typeof window !== 'undefined' && Boolean((window as any).__TAURI_INTERNALS__ || (window as any).__TAURI__)
}

const BASE_TIME = 1794285600 // Nov 10, 2026 14:00:00

// In-memory mock filesystem for browser testing
const MOCK_FILESYSTEM: Record<string, FileInfo[]> = {
  'C:\\projects\\DodaZip': [
    { name: 'scripts', path: 'C:\\projects\\DodaZip\\scripts', size: 0, is_dir: true, is_file: false, file_type: 'File folder', attributes: 'D', modified: BASE_TIME - 7200 },
    { name: 'src', path: 'C:\\projects\\DodaZip\\src', size: 0, is_dir: true, is_file: false, file_type: 'File folder', attributes: 'D', modified: BASE_TIME - 3600 },
    { name: 'src-tauri', path: 'C:\\projects\\DodaZip\\src-tauri', size: 0, is_dir: true, is_file: false, file_type: 'File folder', attributes: 'D', modified: BASE_TIME - 1800 },
    { name: 'ui', path: 'C:\\projects\\DodaZip\\ui', size: 0, is_dir: true, is_file: false, file_type: 'File folder', attributes: 'D', modified: BASE_TIME - 900 },
    { name: 'backup_vault.dzip', path: 'C:\\projects\\DodaZip\\backup_vault.dzip', size: 10485760, is_dir: false, is_file: true, file_type: 'DodaZIP Vault', attributes: 'A', modified: BASE_TIME - 14400 },
    { name: 'Cargo.toml', path: 'C:\\projects\\DodaZip\\Cargo.toml', size: 1228, is_dir: false, is_file: true, file_type: 'Configuration', attributes: 'A', modified: BASE_TIME - 86400 },
    { name: 'package.json', path: 'C:\\projects\\DodaZip\\package.json', size: 251, is_dir: false, is_file: true, file_type: 'JSON Document', attributes: 'A', modified: BASE_TIME - 86400 },
    { name: 'README.md', path: 'C:\\projects\\DodaZip\\README.md', size: 27545, is_dir: false, is_file: true, file_type: 'Markdown File', attributes: 'A', modified: BASE_TIME - 172800 },
  ],
  'C:\\projects': [
    { name: 'DodaZip', path: 'C:\\projects\\DodaZip', size: 0, is_dir: true, is_file: false, file_type: 'File folder', modified: BASE_TIME - 86400 },
  ],
  'C:\\': [
    { name: 'projects', path: 'C:\\projects', size: 0, is_dir: true, is_file: false, file_type: 'File folder', modified: BASE_TIME - 172800 },
    { name: 'Users', path: 'C:\\Users', size: 0, is_dir: true, is_file: false, file_type: 'File folder', modified: BASE_TIME - 2592000 },
    { name: 'Windows', path: 'C:\\Windows', size: 0, is_dir: true, is_file: false, file_type: 'File folder', modified: BASE_TIME - 5184000 },
  ],
  'C:\\Users': [
    { name: 'admin', path: 'C:\\Users\\admin', size: 0, is_dir: true, is_file: false, file_type: 'File folder', modified: BASE_TIME - 86400 },
    { name: 'Public', path: 'C:\\Users\\Public', size: 0, is_dir: true, is_file: false, file_type: 'File folder', modified: BASE_TIME - 2592000 },
  ],
  'C:\\Users\\admin': [
    { name: 'Desktop', path: 'C:\\Users\\admin\\Desktop', size: 0, is_dir: true, is_file: false, file_type: 'File folder', modified: BASE_TIME - 3600 },
    { name: 'Documents', path: 'C:\\Users\\admin\\Documents', size: 0, is_dir: true, is_file: false, file_type: 'File folder', modified: BASE_TIME - 7200 },
    { name: 'Downloads', path: 'C:\\Users\\admin\\Downloads', size: 0, is_dir: true, is_file: false, file_type: 'File folder', modified: BASE_TIME - 1800 },
    { name: 'Pictures', path: 'C:\\Users\\admin\\Pictures', size: 0, is_dir: true, is_file: false, file_type: 'File folder', modified: BASE_TIME - 14400 },
    { name: 'Music', path: 'C:\\Users\\admin\\Music', size: 0, is_dir: true, is_file: false, file_type: 'File folder', modified: BASE_TIME - 28800 },
    { name: 'Videos', path: 'C:\\Users\\admin\\Videos', size: 0, is_dir: true, is_file: false, file_type: 'File folder', modified: BASE_TIME - 43200 },
  ],
  'C:\\Users\\admin\\Desktop': [
    { name: 'Work_Workspace', path: 'C:\\Users\\admin\\Desktop\\Work_Workspace', size: 0, is_dir: true, is_file: false, file_type: 'File folder', modified: BASE_TIME - 3600 },
    { name: 'Project_Roadmap_2026.pptx', path: 'C:\\Users\\admin\\Desktop\\Project_Roadmap_2026.pptx', size: 4820000, is_dir: false, is_file: true, file_type: 'PowerPoint Presentation', modified: BASE_TIME - 5400 },
    { name: 'Financial_Q4_Summary.xlsx', path: 'C:\\Users\\admin\\Desktop\\Financial_Q4_Summary.xlsx', size: 1240000, is_dir: false, is_file: true, file_type: 'Excel Spreadsheet', modified: BASE_TIME - 7200 },
    { name: 'Client_Vault.dzip', path: 'C:\\Users\\admin\\Desktop\\Client_Vault.dzip', size: 18500000, is_dir: false, is_file: true, file_type: 'DodaZIP Vault', modified: BASE_TIME - 10800 },
    { name: 'Contract_Agreement.docx', path: 'C:\\Users\\admin\\Desktop\\Contract_Agreement.docx', size: 185000, is_dir: false, is_file: true, file_type: 'Word Document', modified: BASE_TIME - 14400 },
    { name: 'Annual_Strategy.pdf', path: 'C:\\Users\\admin\\Desktop\\Annual_Strategy.pdf', size: 3420000, is_dir: false, is_file: true, file_type: 'PDF Document', modified: BASE_TIME - 21600 },
  ],
  'C:\\Users\\admin\\Desktop\\Work_Workspace': [
    { name: 'project_notes.md', path: 'C:\\Users\\admin\\Desktop\\Work_Workspace\\project_notes.md', size: 4200, is_dir: false, is_file: true, file_type: 'Markdown File', modified: BASE_TIME - 1800 },
    { name: 'architecture_diagram.png', path: 'C:\\Users\\admin\\Desktop\\Work_Workspace\\architecture_diagram.png', size: 850000, is_dir: false, is_file: true, file_type: 'PNG Image', modified: BASE_TIME - 3600 },
    { name: 'specifications.pdf', path: 'C:\\Users\\admin\\Desktop\\Work_Workspace\\specifications.pdf', size: 1450000, is_dir: false, is_file: true, file_type: 'PDF Document', modified: BASE_TIME - 7200 },
  ],
  'C:\\Users\\admin\\Downloads': [
    { name: 'Software_Installers', path: 'C:\\Users\\admin\\Downloads\\Software_Installers', size: 0, is_dir: true, is_file: false, file_type: 'File folder', modified: BASE_TIME - 1800 },
    { name: 'DodaZip_0.2.0_x64-setup.exe', path: 'C:\\Users\\admin\\Downloads\\DodaZip_0.2.0_x64-setup.exe', size: 8450000, is_dir: false, is_file: true, file_type: 'Application', modified: BASE_TIME - 900 },
    { name: 'NodeJS_v22.11.0_x64.msi', path: 'C:\\Users\\admin\\Downloads\\NodeJS_v22.11.0_x64.msi', size: 32400000, is_dir: false, is_file: true, file_type: 'Installer Package', modified: BASE_TIME - 3600 },
    { name: 'Invoice_Nov2026.pdf', path: 'C:\\Users\\admin\\Downloads\\Invoice_Nov2026.pdf', size: 450000, is_dir: false, is_file: true, file_type: 'PDF Document', modified: BASE_TIME - 7200 },
    { name: 'production_backup.zip', path: 'C:\\Users\\admin\\Downloads\\production_backup.zip', size: 42100000, is_dir: false, is_file: true, file_type: 'ZIP Archive', modified: BASE_TIME - 14400 },
    { name: 'ml_training_dataset.tar.gz', path: 'C:\\Users\\admin\\Downloads\\ml_training_dataset.tar.gz', size: 156000000, is_dir: false, is_file: true, file_type: 'GZip Archive', modified: BASE_TIME - 28800 },
    { name: 'archive_bundle.7z', path: 'C:\\Users\\admin\\Downloads\\archive_bundle.7z', size: 88300000, is_dir: false, is_file: true, file_type: '7-Zip Archive', modified: BASE_TIME - 43200 },
  ],
  'C:\\Users\\admin\\Documents': [
    { name: 'Research_Papers', path: 'C:\\Users\\admin\\Documents\\Research_Papers', size: 0, is_dir: true, is_file: false, file_type: 'File folder', modified: BASE_TIME - 3600 },
    { name: 'Invoices_2026', path: 'C:\\Users\\admin\\Documents\\Invoices_2026', size: 0, is_dir: true, is_file: false, file_type: 'File folder', modified: BASE_TIME - 7200 },
    { name: 'Taxes_2025_Final.pdf', path: 'C:\\Users\\admin\\Documents\\Taxes_2025_Final.pdf', size: 1840000, is_dir: false, is_file: true, file_type: 'PDF Document', modified: BASE_TIME - 14400 },
    { name: 'Employment_Agreement.docx', path: 'C:\\Users\\admin\\Documents\\Employment_Agreement.docx', size: 320000, is_dir: false, is_file: true, file_type: 'Word Document', modified: BASE_TIME - 21600 },
    { name: 'Annual_Budget_Plan.xlsx', path: 'C:\\Users\\admin\\Documents\\Annual_Budget_Plan.xlsx', size: 890000, is_dir: false, is_file: true, file_type: 'Excel Spreadsheet', modified: BASE_TIME - 28800 },
    { name: 'Encrypted_Notes.dzip', path: 'C:\\Users\\admin\\Documents\\Encrypted_Notes.dzip', size: 5200000, is_dir: false, is_file: true, file_type: 'DodaZIP Vault', modified: BASE_TIME - 43200 },
    { name: 'database_backup.sql', path: 'C:\\Users\\admin\\Documents\\database_backup.sql', size: 24500000, is_dir: false, is_file: true, file_type: 'SQL Database File', modified: BASE_TIME - 86400 },
  ],
  'C:\\Users\\admin\\Pictures': [
    { name: 'Wallpapers', path: 'C:\\Users\\admin\\Pictures\\Wallpapers', size: 0, is_dir: true, is_file: false, file_type: 'File folder', modified: BASE_TIME - 7200 },
    { name: 'Screenshots', path: 'C:\\Users\\admin\\Pictures\\Screenshots', size: 0, is_dir: true, is_file: false, file_type: 'File folder', modified: BASE_TIME - 1800 },
    { name: 'Header_Banner_Design.png', path: 'C:\\Users\\admin\\Pictures\\Header_Banner_Design.png', size: 3240000, is_dir: false, is_file: true, file_type: 'PNG Image', modified: BASE_TIME - 3600 },
    { name: 'Team_Photo_Annual_Retreat.jpg', path: 'C:\\Users\\admin\\Pictures\\Team_Photo_Annual_Retreat.jpg', size: 5800000, is_dir: false, is_file: true, file_type: 'JPEG Image', modified: BASE_TIME - 14400 },
    { name: 'Logo_Master_Vector.svg', path: 'C:\\Users\\admin\\Pictures\\Logo_Master_Vector.svg', size: 145000, is_dir: false, is_file: true, file_type: 'Scalable Vector Graphic', modified: BASE_TIME - 28800 },
    { name: 'Product_3D_Render.webp', path: 'C:\\Users\\admin\\Pictures\\Product_3D_Render.webp', size: 1980000, is_dir: false, is_file: true, file_type: 'WebP Image', modified: BASE_TIME - 43200 },
  ],
  'C:\\Users\\admin\\Music': [
    { name: 'Recordings', path: 'C:\\Users\\admin\\Music\\Recordings', size: 0, is_dir: true, is_file: false, file_type: 'File folder', modified: BASE_TIME - 7200 },
    { name: 'Podcast_Episode_42_Master.mp3', path: 'C:\\Users\\admin\\Music\\Podcast_Episode_42_Master.mp3', size: 64500000, is_dir: false, is_file: true, file_type: 'MP3 Audio', modified: BASE_TIME - 3600 },
    { name: 'Product_Launch_Theme_Song.wav', path: 'C:\\Users\\admin\\Music\\Product_Launch_Theme_Song.wav', size: 48200000, is_dir: false, is_file: true, file_type: 'WAV Audio', modified: BASE_TIME - 14400 },
    { name: 'Soundtrack_Flac_HiRes.flac', path: 'C:\\Users\\admin\\Music\\Soundtrack_Flac_HiRes.flac', size: 112000000, is_dir: false, is_file: true, file_type: 'FLAC Audio', modified: BASE_TIME - 28800 },
    { name: 'Sound_Effects_Pack.dzip', path: 'C:\\Users\\admin\\Music\\Sound_Effects_Pack.dzip', size: 34000000, is_dir: false, is_file: true, file_type: 'DodaZIP Vault', modified: BASE_TIME - 43200 },
  ],
  'C:\\Users\\admin\\Videos': [
    { name: 'Screen_Recordings', path: 'C:\\Users\\admin\\Videos\\Screen_Recordings', size: 0, is_dir: true, is_file: false, file_type: 'File folder', modified: BASE_TIME - 7200 },
    { name: 'DodaZip_Feature_Tour_4K.mp4', path: 'C:\\Users\\admin\\Videos\\DodaZip_Feature_Tour_4K.mp4', size: 245000000, is_dir: false, is_file: true, file_type: 'MP4 Video', modified: BASE_TIME - 3600 },
    { name: 'Architecture_Deep_Dive_Webinar.mkv', path: 'C:\\Users\\admin\\Videos\\Architecture_Deep_Dive_Webinar.mkv', size: 580000000, is_dir: false, is_file: true, file_type: 'MKV Video', modified: BASE_TIME - 14400 },
    { name: 'Quarterly_Keynote_Recording.mp4', path: 'C:\\Users\\admin\\Videos\\Quarterly_Keynote_Recording.mp4', size: 410000000, is_dir: false, is_file: true, file_type: 'MP4 Video', modified: BASE_TIME - 28800 },
  ],
  '/home/user/Documents': [
    { name: 'Projects', path: '/home/user/Documents/Projects', size: 0, is_dir: true, is_file: false, file_type: 'File folder', modified: BASE_TIME - 7200 },
    { name: 'Photos', path: '/home/user/Documents/Photos', size: 0, is_dir: true, is_file: false, file_type: 'File folder', modified: BASE_TIME - 14400 },
    { name: 'Annual_Report_2026.pdf', path: '/home/user/Documents/Annual_Report_2026.pdf', size: 2450000, is_dir: false, is_file: true, file_type: 'PDF Document', modified: BASE_TIME - 28800 },
    { name: 'backup_vault.dzip', path: '/home/user/Documents/backup_vault.dzip', size: 10485760, is_dir: false, is_file: true, file_type: 'DodaZIP Vault', modified: BASE_TIME - 43200 },
    { name: 'legacy_data.zip', path: '/home/user/Documents/legacy_data.zip', size: 5242880, is_dir: false, is_file: true, file_type: 'ZIP Archive', modified: BASE_TIME - 86400 },
    { name: 'source_code.tar.gz', path: '/home/user/Documents/source_code.tar.gz', size: 1843200, is_dir: false, is_file: true, file_type: 'GZip Archive', modified: BASE_TIME - 172800 },
    { name: 'notes.txt', path: '/home/user/Documents/notes.txt', size: 14200, is_dir: false, is_file: true, file_type: 'Text Document', modified: BASE_TIME - 3600 },
  ],
  '/home/user/Documents/Projects': [
    { name: 'DodaZIP', path: '/home/user/Documents/Projects/DodaZIP', size: 0, is_dir: true, is_file: false },
    { name: 'Client_Brief.docx', path: '/home/user/Documents/Projects/Client_Brief.docx', size: 84000, is_dir: false, is_file: true },
  ],
  '/home/user/Documents/Photos': [
    { name: 'vacation_highres.jpg', path: '/home/user/Documents/Photos/vacation_highres.jpg', size: 4500000, is_dir: false, is_file: true },
    { name: 'diagram_schematic.png', path: '/home/user/Documents/Photos/diagram_schematic.png', size: 1200000, is_dir: false, is_file: true },
  ],
}

function normalizePathKey(p: string): string {
  let s = p.replace(/\//g, '\\').trim()
  if (s.endsWith('\\') && s.length > 3) {
    s = s.slice(0, -1)
  }
  return s.toLowerCase()
}

function getMockDirectoryEntries(requestedPath: string): FileInfo[] {
  const norm = normalizePathKey(requestedPath)
  for (const [key, files] of Object.entries(MOCK_FILESYSTEM)) {
    if (normalizePathKey(key) === norm) {
      return files
    }
  }

  // If not explicitly defined, dynamically generate believable contents for the requested path
  const parts = requestedPath.split(/[/\\]/).filter(Boolean)
  const folderName = parts[parts.length - 1] || 'Folder'
  const parent = parts.length > 1 ? parts.slice(0, -1).join('\\') : 'C:\\'

  return [
    { name: '..', path: parent, size: 0, is_dir: true, is_file: false, file_type: 'File folder', modified: BASE_TIME },
    { name: `${folderName}_Notes.txt`, path: `${requestedPath}\\${folderName}_Notes.txt`, size: 2450, is_dir: false, is_file: true, file_type: 'Text Document', modified: BASE_TIME - 1800 },
    { name: `${folderName}_Archive.dzip`, path: `${requestedPath}\\${folderName}_Archive.dzip`, size: 5240000, is_dir: false, is_file: true, file_type: 'DodaZIP Vault', modified: BASE_TIME - 7200 },
    { name: 'summary_report.pdf', path: `${requestedPath}\\summary_report.pdf`, size: 840000, is_dir: false, is_file: true, file_type: 'PDF Document', modified: BASE_TIME - 14400 },
  ]
}

export async function safeInvoke<T>(cmd: string, args?: Record<string, any>): Promise<T> {
  if (isTauri()) {
    return tauriInvoke<T>(cmd, args)
  }

  // Attempt real filesystem bridge via local dev server
  try {
    const res = await fetch('/api/invoke', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ cmd, args: args || {} }),
    })
    if (res.ok) {
      const data = await res.json()
      if (data && data.success) {
        return data.result as T
      }
      if (data && data.error) {
        throw new Error(data.error)
      }
    } else {
      const text = await res.text().catch(() => '')
      throw new Error(`Dev server API error (${res.status}): ${text || res.statusText}`)
    }
  } catch (err: any) {
    if (typeof import.meta === 'undefined' || (import.meta as any).env?.VITE_ENABLE_UI_MOCKS !== 'true') {
      throw err
    }
  }

  // Only permit synthetic browser mocks if explicitly opted-in via VITE_ENABLE_UI_MOCKS
  if (typeof import.meta === 'undefined' || (import.meta as any).env?.VITE_ENABLE_UI_MOCKS !== 'true') {
    throw new Error(`Command "${cmd}" is not available in browser mode. Please run inside the DodaZIP desktop application.`)
  }

  // Browser Mock Handlers (fallback)
  console.info(`[DodaZIP Web Mock] invoke('${cmd}', ${JSON.stringify(args || {})})`)

  switch (cmd) {
    case 'list_directory': {
      const p = args?.path || 'C:\\projects\\DodaZip'
      const raw = getMockDirectoryEntries(p)
      const items = raw.map((item, idx) => ({
        ...item,
        modified: item.modified || (BASE_TIME - (idx + 1) * 3600),
      }))
      return items as unknown as T
    }

    case 'list_archive': {
      const mockArchiveEntries = [
        { path: 'documents/readme.txt', size: 2450, modified: BASE_TIME - 3600 },
        { path: 'documents/data.csv', size: 45200, modified: BASE_TIME - 7200 },
        { path: 'images/cover.png', size: 350000, modified: BASE_TIME - 14400 },
        { path: 'scripts/installer.exe', size: 1200000, modified: BASE_TIME - 28800 }, // Demonstrates Security Risk Shield
        { path: 'invoice_details.pdf.bat', size: 8400, modified: BASE_TIME - 43200 },   // Demonstrates Deceptive Double Extension
      ]
      return mockArchiveEntries as unknown as T
    }

    case 'create_sfx_archive': {
      return {
        success: true,
        output_path: args?.options?.output_path || 'C:\\projects\\DodaZip\\Archive.exe',
        file_count: (args?.options?.files || []).length || 5,
        total_uncompressed_size: 15420000,
        archive_size: 5240000,
      } as unknown as T
    }

    case 'compress_files':
    case 'convert_archive':
    case 'rename_file':
    case 'verify_archive': {
      return {
        valid: true,
        entries: 42,
        total_size: 32768000,
        error: null,
      } as unknown as T
    }

    case 'extract_archive': {
      return {
        total: 42,
        succeeded: 42,
        failed: 0,
        damaged_files: [],
      } as unknown as T
    }

    case 'repair_archive': {
      const p = args?.archivePath || 'archive.dzip'
      return {
        success: true,
        original_path: p,
        repaired_path: p.replace(/\.dzip$/i, '_repaired.dzip'),
        total_files: 42,
        recovered_files: 42,
        damaged_files: [],
        message: 'All 42 files successfully verified and repaired using Reed-Solomon parity records.',
      } as unknown as T
    }

    case 'get_archive_metadata': {
      const p = (args?.archivePath || '').toLowerCase()
      const isDzip = p.endsWith('.dzip')
      return {
        format: isDzip ? 'dzip' : 'zip',
        file_count: 42,
        total_uncompressed_size: 32768000,
        archive_size: 10485760,
        compression_ratio: 3.12,
        space_saving_percent: 68.0,
        is_encrypted: true,
        encryption_algorithm: isDzip ? 'XChaCha20-Poly1305 (256-bit)' : 'AES-256',
        kdf: isDzip ? 'Argon2id' : 'PBKDF2',
        metadata_encrypted: isDzip,
        authenticated: true,
        has_ecc: isDzip,
        is_healthy: true,
      } as unknown as T
    }

    case 'get_launch_file': {
      return null as unknown as T
    }

    case 'delete_file':
    case 'delete_file_secure':
      return null as unknown as T

    case 'find_duplicate_files': {
      const mockDups: DuplicateGroup[] = [
        {
          hash: 'blake3_mock_hash_1',
          size: 4500000,
          files: [
            '/home/user/Documents/Photos/vacation_highres.jpg',
            '/home/user/Documents/Photos/vacation_copy.jpg',
          ],
        },
      ]
      return mockDups as unknown as T
    }

    case 'get_system_drives': {
      return [
        { letter: 'C', path: 'C:\\', label: 'OS (C:)', drive_type: 'fixed' },
        { letter: 'G', path: 'G:\\', label: 'Google Drive (G:)', drive_type: 'remote' },
      ] as unknown as T
    }

    case 'get_user_directories': {
      return {
        home: 'C:/Users/admin',
        desktop: 'C:/Users/admin/Desktop',
        documents: 'C:/Users/admin/Documents',
        downloads: 'C:/Users/admin/Downloads',
        pictures: 'C:/Users/admin/Pictures',
        music: 'C:/Users/admin/Music',
        videos: 'C:/Users/admin/Videos',
      } as unknown as T
    }

    case 'get_file_associations': {
      const mockAssoc: Record<string, boolean> = {
        dzip: true,
        zip: true,
        '7z': false,
        rar: false,
        tar: false,
        iso: false,
        cab: false,
        deb: false,
        dmg: false,
        gz: false,
        bz2: false,
        xz: false,
      }
      return mockAssoc as unknown as T
    }

    case 'set_file_associations': {
      return null as unknown as T
    }

    default:
      console.warn(`[DodaZIP Web Mock] Unhandled command: ${cmd}`)
      return null as unknown as T
  }
}

export function safeListen<T>(event: string, handler: EventCallback<T>): Promise<UnlistenFn> {
  if (isTauri()) {
    return tauriListen<T>(event, handler)
  }
  return Promise.resolve(() => {})
}

export async function safePickDirectory(defaultPath?: string): Promise<string | null> {
  if (isTauri()) {
    try {
      const res = await safeInvoke<string | null>('pick_folder_dialog', { defaultPath })
      if (res) return res
    } catch (e) {
      console.warn('Backend pick_folder_dialog failed, falling back to plugin-dialog:', e)
      try {
        const { open } = await import('@tauri-apps/plugin-dialog')
        const selected = await open({
          directory: true,
          multiple: false,
          defaultPath,
        })
        if (typeof selected === 'string') return selected
        return null
      } catch (err) {
        console.error('Failed to open native directory dialog', err)
      }
    }
    return null
  }

  // Browser fallback prompt
  const choice = window.prompt('Enter destination directory path:', defaultPath || '/home/user/Documents/Extracted')
  return choice ? choice.trim() : null
}

export async function safePickArchiveOrFile(defaultPath?: string): Promise<string | null> {
  if (isTauri()) {
    try {
      const res = await safeInvoke<string | null>('pick_archive_file', { defaultPath })
      if (res) return res
    } catch (e) {
      console.warn('Backend pick_archive_file failed, falling back to plugin-dialog:', e)
      try {
        const { open } = await import('@tauri-apps/plugin-dialog')
        const selected = await open({
          directory: false,
          multiple: false,
          defaultPath,
          filters: [
            {
              name: 'Supported Archives',
              extensions: ['zip', 'dzip', '7z', 'rar', 'tar', 'gz', 'bz2', 'xz', 'br', 'zst', 'lz4', 'tgz', 'tbz2', 'txz', 'tbr', 'tzst', 'cab', 'deb', 'ar', 'iso', 'dmg', 'cpio', 'msi', 'jar', 'apk', 'epub', 'xpi', 'whl', 'nupkg', 'cbz', 'cbr', 'vsix'],
            },
            {
              name: 'All Files',
              extensions: ['*'],
            },
          ],
        })
        if (typeof selected === 'string') return selected
        return null
      } catch (err) {
        console.error('Failed to open native archive dialog', err)
      }
    }
    return null
  }

  // Browser fallback prompt
  const choice = window.prompt('Enter archive file path to open:', defaultPath || 'C:\\projects\\DodaZip\\backup_vault.dzip')
  return choice ? choice.trim() : null
}

export async function safeOpenDialog(options?: {
  title?: string
  multiple?: boolean
  directory?: boolean
  filters?: Array<{ name: string; extensions: string[] }>
}): Promise<string | null> {
  if (isTauri()) {
    try {
      const { open } = await import('@tauri-apps/plugin-dialog')
      const selected = (await open(options as any)) as string | string[] | null
      if (typeof selected === 'string') return selected
      if (Array.isArray(selected) && selected.length > 0) return selected[0]
      return null
    } catch (err) {
      console.error('Failed to open native dialog', err)
      return null
    }
  }
  return null
}

export function safeOpenUrl(url: string): void {
  if (isTauri()) {
    safeInvoke('open_in_browser', { url }).catch(() => {
      if (typeof window !== 'undefined') {
        window.open(url, '_blank', 'noopener,noreferrer')
      }
    })
    return
  }

  if (typeof window !== 'undefined') {
    window.open(url, '_blank', 'noopener,noreferrer')
  }
}

export async function safeStartDrag(paths: string[], iconPath?: string): Promise<void> {
  if (isTauri()) {
    try {
      await tauriInvoke('start_drag', { paths, icon: iconPath || '' })
    } catch (e) {
      console.info('[DodaZIP] Native OS drag-and-drop out fallback:', e)
    }
  }
}

export async function safeStartArchiveDrag(archivePath: string, entryPaths: string[]): Promise<void> {
  if (isTauri()) {
    try {
      await tauriInvoke('start_archive_drag', { archivePath, entryPaths, password: null })
    } catch (e) {
      console.info('[DodaZIP] Native archive drag-and-drop out fallback:', e)
    }
  }
}


