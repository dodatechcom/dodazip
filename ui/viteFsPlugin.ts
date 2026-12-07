import type { Plugin } from 'vite'
import fs from 'node:fs'
import path from 'node:path'
import os from 'node:os'

function getFriendlyFileType(fileName: string): string {
  const ext = path.extname(fileName).toLowerCase().slice(1)
  switch (ext) {
    case 'dzip': return 'DodaZIP Vault'
    case 'zip': return 'ZIP Archive'
    case '7z': return '7-Zip Archive'
    case 'rar': return 'WinRAR Archive'
    case 'tar': return 'Tape Archive (TAR)'
    case 'gz': return 'GZip Archive'
    case 'bz2': return 'BZip2 Archive'
    case 'xz': return 'XZ Archive'
    case 'pdf': return 'PDF Document'
    case 'doc':
    case 'docx': return 'Word Document'
    case 'xls':
    case 'xlsx': return 'Excel Spreadsheet'
    case 'ppt':
    case 'pptx': return 'PowerPoint Presentation'
    case 'txt': return 'Text Document'
    case 'md': return 'Markdown File'
    case 'json': return 'JSON File'
    case 'exe': return 'Application'
    case 'msi': return 'Windows Installer'
    case 'png': return 'PNG Image'
    case 'jpg':
    case 'jpeg': return 'JPEG Image'
    case 'webp': return 'WebP Image'
    case 'svg': return 'SVG Vector'
    case 'mp3': return 'MP3 Audio'
    case 'wav': return 'WAV Audio'
    case 'mp4': return 'MP4 Video'
    case 'mkv': return 'MKV Video'
    case 'lnk': return 'Shortcut'
    case 'url': return 'Internet Shortcut'
    case 'bat':
    case 'cmd': return 'Windows Batch File'
    default: return ext ? `${ext.toUpperCase()} File` : 'File'
  }
}

async function handleListDirectory(targetPath?: string) {
  let resolvedPath = targetPath
    ? path.resolve(targetPath.replace(/\//g, path.sep))
    : path.join(os.homedir(), 'Downloads')

  if (!fs.existsSync(resolvedPath)) {
    resolvedPath = os.homedir()
  }

  const stat = await fs.promises.stat(resolvedPath)
  if (!stat.isDirectory()) {
    throw new Error(`Path is not a directory: ${resolvedPath}`)
  }

  const entries = await fs.promises.readdir(resolvedPath, { withFileTypes: true })
  const items = []

  const parent = path.dirname(resolvedPath)
  if (parent && parent !== resolvedPath) {
    items.push({
      name: '..',
      path: parent,
      size: 0,
      is_dir: true,
      is_file: false,
      modified: null,
      file_type: 'File folder',
      attributes: 'D',
    })
  }

  for (const entry of entries) {
    const fullPath = path.join(resolvedPath, entry.name)
    let size = 0
    let mtime: number | null = null
    let isDir = entry.isDirectory()
    let isFile = entry.isFile()

    try {
      const s = await fs.promises.stat(fullPath)
      isDir = s.isDirectory()
      isFile = s.isFile()
      size = isDir ? 0 : s.size
      mtime = Math.floor(s.mtimeMs / 1000)
    } catch {
      // Permission denied or locked system file
    }

    items.push({
      name: entry.name,
      path: fullPath,
      size,
      is_dir: isDir,
      is_file: isFile,
      modified: mtime,
      file_type: isDir ? 'File folder' : getFriendlyFileType(entry.name),
      attributes: isDir ? 'D' : 'A',
    })
  }

  items.sort((a, b) => {
    if (a.name === '..') return -1
    if (b.name === '..') return 1
    if (a.is_dir && !b.is_dir) return -1
    if (!a.is_dir && b.is_dir) return 1
    return a.name.localeCompare(b.name, undefined, { sensitivity: 'base' })
  })

  return items
}

function handleGetUserDirectories() {
  const home = os.homedir()
  return {
    home: home.replace(/\\/g, '/'),
    desktop: path.join(home, 'Desktop').replace(/\\/g, '/'),
    documents: path.join(home, 'Documents').replace(/\\/g, '/'),
    downloads: path.join(home, 'Downloads').replace(/\\/g, '/'),
    pictures: path.join(home, 'Pictures').replace(/\\/g, '/'),
    music: path.join(home, 'Music').replace(/\\/g, '/'),
    videos: path.join(home, 'Videos').replace(/\\/g, '/'),
  }
}

function handleGetSystemDrives() {
  const drives = []
  if (process.platform === 'win32') {
    for (let i = 65; i <= 90; i++) {
      const letter = String.fromCharCode(i)
      const drivePath = `${letter}:\\`
      try {
        if (fs.existsSync(drivePath)) {
          drives.push({
            letter,
            path: drivePath,
            label: letter === 'C' ? 'OS (C:)' : `Local Disk (${letter}:)`,
            drive_type: 'fixed',
          })
        }
      } catch {}
    }
  } else {
    drives.push({
      letter: '/',
      path: '/',
      label: 'Root (/)',
      drive_type: 'fixed',
    })
  }
  return drives
}

export function viteRealFsPlugin(): Plugin {
  return {
    name: 'vite-real-fs-bridge',
    configureServer(server) {
      server.middlewares.use(async (req, res, next) => {
        if (req.url === '/api/invoke' && req.method === 'POST') {
          let body = ''
          req.on('data', chunk => { body += chunk })
          req.on('end', async () => {
            try {
              const { cmd, args } = JSON.parse(body || '{}')
              let result: any = null

              switch (cmd) {
                case 'list_directory':
                  result = await handleListDirectory(args?.path)
                  break
                case 'get_user_directories':
                  result = handleGetUserDirectories()
                  break
                case 'get_system_drives':
                  result = handleGetSystemDrives()
                  break
                case 'delete_file':
                case 'delete_file_secure':
                  throw new Error('Web Preview Safe Mode: Real disk deletion is disabled in browser preview to protect your files. Your files remain safe.')
                default:
                  res.statusCode = 404
                  res.setHeader('Content-Type', 'application/json')
                  res.end(JSON.stringify({ success: false, unhandled: true }))
                  return
              }

              res.statusCode = 200
              res.setHeader('Content-Type', 'application/json')
              res.end(JSON.stringify({ success: true, result }))
            } catch (err: any) {
              res.statusCode = 200
              res.setHeader('Content-Type', 'application/json')
              res.end(JSON.stringify({ success: false, error: err.message || String(err) }))
            }
          })
          return
        }
        next()
      })
    },
  }
}
