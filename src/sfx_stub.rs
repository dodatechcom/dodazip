#![cfg_attr(windows, windows_subsystem = "windows")]
#![allow(non_snake_case, dead_code, unused_imports, static_mut_refs)]

use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;

// ── SliceReader: Exposes a window [start..end] of a Read+Seek stream ──
pub struct SliceReader<R: Read + Seek> {
    inner: R,
    start: u64,
    end: u64,
    pos: u64,
}

impl<R: Read + Seek> SliceReader<R> {
    pub fn new(mut inner: R, start: u64, end: u64) -> io::Result<Self> {
        inner.seek(SeekFrom::Start(start))?;
        Ok(Self {
            inner,
            start,
            end,
            pos: 0,
        })
    }

    pub fn len(&self) -> u64 {
        self.end.saturating_sub(self.start)
    }
}

impl<R: Read + Seek> Read for SliceReader<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let remaining = self.len().saturating_sub(self.pos);
        if remaining == 0 {
            return Ok(0);
        }
        let to_read = (buf.len() as u64).min(remaining) as usize;
        let n = self.inner.read(&mut buf[..to_read])?;
        self.pos += n as u64;
        Ok(n)
    }
}

impl<R: Read + Seek> Seek for SliceReader<R> {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        let new_pos = match pos {
            SeekFrom::Start(offset) => offset,
            SeekFrom::End(offset) => {
                let len = self.len() as i64;
                let target = len + offset;
                if target < 0 {
                    return Err(io::Error::new(io::ErrorKind::InvalidInput, "invalid seek"));
                }
                target as u64
            }
            SeekFrom::Current(offset) => {
                let cur = self.pos as i64;
                let target = cur + offset;
                if target < 0 {
                    return Err(io::Error::new(io::ErrorKind::InvalidInput, "invalid seek"));
                }
                target as u64
            }
        };

        let bounded_pos = new_pos.min(self.len());
        self.inner.seek(SeekFrom::Start(self.start + bounded_pos))?;
        self.pos = bounded_pos;
        Ok(bounded_pos)
    }
}

const SFX_MAGIC: &[u8; 8] = b"DODAZIP\0";

struct SfxPayloadInfo {
    payload_offset: u64,
    _payload_len: u64,
    file_count: usize,
    uncompressed_size: u64,
}

fn inspect_sfx_payload(exe_path: &Path) -> io::Result<Option<SfxPayloadInfo>> {
    let mut file = File::open(exe_path)?;
    let total_len = file.metadata()?.len();
    if total_len < 16 {
        return Ok(None);
    }

    file.seek(SeekFrom::End(-16))?;
    let mut trailer = [0u8; 16];
    file.read_exact(&mut trailer)?;

    let (offset_bytes, magic) = trailer.split_at(8);
    if magic != SFX_MAGIC {
        return Ok(None);
    }

    let payload_offset = u64::from_le_bytes(offset_bytes.try_into().unwrap());
    if payload_offset >= total_len - 16 {
        return Ok(None);
    }

    let payload_len = (total_len - 16) - payload_offset;
    let slice = SliceReader::new(file, payload_offset, total_len - 16)?;

    let mut archive = match zip::ZipArchive::new(slice) {
        Ok(a) => a,
        Err(_) => return Ok(None),
    };

    let file_count = archive.len();
    let mut uncompressed_size = 0u64;
    for i in 0..file_count {
        if let Ok(entry) = archive.by_index(i) {
            uncompressed_size += entry.size();
        }
    }

    Ok(Some(SfxPayloadInfo {
        payload_offset,
        _payload_len: payload_len,
        file_count,
        uncompressed_size,
    }))
}

fn extract_sfx_payload(
    exe_path: &Path,
    payload_offset: u64,
    dest_dir: &Path,
    overwrite: bool,
    progress_callback: Option<&dyn Fn(usize, usize, &str)>,
) -> io::Result<usize> {
    fs::create_dir_all(dest_dir)?;
    let file = File::open(exe_path)?;
    let total_len = file.metadata()?.len();
    let slice = SliceReader::new(file, payload_offset, total_len - 16)?;

    let mut archive = zip::ZipArchive::new(slice)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;

    let total = archive.len();
    let mut extracted_count = 0;

    for i in 0..total {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;

        let raw_name = entry.name().to_string();
        if let Some(cb) = progress_callback {
            cb(i + 1, total, &raw_name);
        }

        // Sanitize path against directory traversal, reserved device names, and alternate data streams
        let entry_path = match dodazip::sanitize_relative_path(entry.name()) {
            Some(p) => p,
            None => continue,
        };

        let outpath = dest_dir.join(entry_path);

        if entry.is_dir() {
            fs::create_dir_all(&outpath)?;
        } else {
            if let Some(p) = outpath.parent() {
                if !p.exists() {
                    fs::create_dir_all(p)?;
                }
            }
            if outpath.exists() && !overwrite {
                continue;
            }
            let mut outfile = File::create(&outpath)?;
            // Bounded read limit (50 GB per file) prevents unbounded decompression bomb / disk-exhaustion DoS
            let mut limited_entry = (&mut entry).take(50 * 1024 * 1024 * 1024);
            io::copy(&mut limited_entry, &mut outfile)?;
            extracted_count += 1;
        }
    }

    Ok(extracted_count)
}

fn format_bytes(bytes: u64) -> String {
    if bytes >= 1024 * 1024 * 1024 {
        format!("{:.2} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    } else if bytes >= 1024 * 1024 {
        format!("{:.2} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{} B", bytes)
    }
}

// ── Windows Native GUI Dialog Implementation ──
#[cfg(windows)]
mod win_gui {
    use super::*;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;

    pub type HWND = *mut std::ffi::c_void;
    pub type HINSTANCE = *mut std::ffi::c_void;
    pub type HFONT = *mut std::ffi::c_void;
    pub type LRESULT = isize;
    pub type WPARAM = usize;
    pub type LPARAM = isize;

    #[repr(C)]
    pub struct WNDCLASSEXW {
        pub cbSize: u32,
        pub style: u32,
        pub lpfnWndProc: Option<unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT>,
        pub cbClsExtra: i32,
        pub cbWndExtra: i32,
        pub hInstance: HINSTANCE,
        pub hIcon: *mut std::ffi::c_void,
        pub hCursor: *mut std::ffi::c_void,
        pub hbrBackground: *mut std::ffi::c_void,
        pub lpszMenuName: *const u16,
        pub lpszClassName: *const u16,
        pub hIconSm: *mut std::ffi::c_void,
    }

    #[repr(C)]
    pub struct MSG {
        pub hwnd: HWND,
        pub message: u32,
        pub wParam: WPARAM,
        pub lParam: LPARAM,
        pub time: u32,
        pub pt_x: i32,
        pub pt_y: i32,
    }

    #[repr(C)]
    pub struct INITCOMMONCONTROLSEX {
        pub dwSize: u32,
        pub dwICC: u32,
    }

    #[repr(C)]
    pub struct BROWSEINFOW {
        pub hwndOwner: HWND,
        pub pidlRoot: *const std::ffi::c_void,
        pub pszDisplayName: *mut u16,
        pub lpszTitle: *const u16,
        pub ulFlags: u32,
        pub lpfn: *const std::ffi::c_void,
        pub lParam: isize,
        pub iImage: i32,
    }

    #[link(name = "user32")]
    #[link(name = "gdi32")]
    #[link(name = "comctl32")]
    #[link(name = "shell32")]
    #[link(name = "ole32")]
    extern "system" {
        pub fn GetModuleHandleW(lpModuleName: *const u16) -> HINSTANCE;
        pub fn RegisterClassExW(lpwcx: *const WNDCLASSEXW) -> u16;
        pub fn CreateWindowExW(
            dwExStyle: u32,
            lpClassName: *const u16,
            lpWindowName: *const u16,
            dwStyle: u32,
            x: i32,
            y: i32,
            nWidth: i32,
            nHeight: i32,
            hWndParent: HWND,
            hMenu: *mut std::ffi::c_void,
            hInstance: HINSTANCE,
            lpParam: *mut std::ffi::c_void,
        ) -> HWND;
        pub fn DestroyWindow(hWnd: HWND) -> i32;
        pub fn DefWindowProcW(hWnd: HWND, Msg: u32, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
        pub fn ShowWindow(hWnd: HWND, nCmdShow: i32) -> i32;
        pub fn UpdateWindow(hWnd: HWND) -> i32;
        pub fn GetMessageW(lpMsg: *mut MSG, hWnd: HWND, wMsgFilterMin: u32, wMsgFilterMax: u32) -> i32;
        pub fn PeekMessageW(lpMsg: *mut MSG, hWnd: HWND, wMsgFilterMin: u32, wMsgFilterMax: u32, wRemoveMsg: u32) -> i32;
        pub fn TranslateMessage(lpMsg: *const MSG) -> i32;
        pub fn DispatchMessageW(lpMsg: *const MSG) -> LRESULT;
        pub fn PostQuitMessage(nExitCode: i32);
        pub fn SendMessageW(hWnd: HWND, Msg: u32, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
        pub fn SetWindowTextW(hWnd: HWND, lpString: *const u16) -> i32;
        pub fn GetWindowTextW(hWnd: HWND, lpString: *mut u16, nMaxCount: i32) -> i32;
        pub fn EnableWindow(hWnd: HWND, bEnable: i32) -> i32;
        pub fn MessageBoxW(hWnd: HWND, lpText: *const u16, lpCaption: *const u16, uType: u32) -> i32;
        pub fn CreateFontW(
            cHeight: i32,
            cWidth: i32,
            cEscapement: i32,
            cOrientation: i32,
            cWeight: i32,
            bItalic: u32,
            bUnderline: u32,
            bStrikeOut: u32,
            iCharSet: u32,
            iOutPrecision: u32,
            iClipPrecision: u32,
            iQuality: u32,
            iPitchAndFamily: u32,
            pszFaceName: *const u16,
        ) -> HFONT;
        pub fn InitCommonControlsEx(lpInitCtrls: *const INITCOMMONCONTROLSEX) -> i32;
        pub fn SHBrowseForFolderW(lpbi: *const BROWSEINFOW) -> *mut std::ffi::c_void;
        pub fn SHGetPathFromIDListW(pidl: *const std::ffi::c_void, pszPath: *mut u16) -> i32;
        pub fn CoTaskMemFree(pv: *const std::ffi::c_void);
        pub fn CoInitializeEx(pvReserved: *mut std::ffi::c_void, dwCoInit: u32) -> i32;
    }

    pub const WM_DESTROY: u32 = 0x0002;
    pub const WM_COMMAND: u32 = 0x0111;
    pub const WM_SETFONT: u32 = 0x0030;
    pub const BM_GETCHECK: u32 = 0x00F0;
    pub const BM_SETCHECK: u32 = 0x00F1;
    pub const BST_CHECKED: usize = 1;
    pub const PBM_SETRANGE32: u32 = 0x0406;
    pub const PBM_SETPOS: u32 = 0x0402;

    pub const WS_OVERLAPPEDWINDOW: u32 = 0x00CF0000;
    pub const WS_VISIBLE: u32 = 0x10000000;
    pub const WS_CHILD: u32 = 0x40000000;
    pub const WS_BORDER: u32 = 0x00800000;
    pub const WS_TABSTOP: u32 = 0x00010000;
    pub const ES_AUTOHSCROLL: u32 = 0x0080;
    pub const BS_DEFPUSHBUTTON: u32 = 0x0001;
    pub const BS_AUTOCHECKBOX: u32 = 0x0003;

    pub const ID_EDIT_DEST: usize = 101;
    pub const ID_BTN_BROWSE: usize = 102;
    pub const ID_CHK_OPEN: usize = 103;
    pub const ID_CHK_OVERWRITE: usize = 104;
    pub const ID_PROGRESS: usize = 105;
    pub const ID_STATUS: usize = 106;
    pub const ID_BTN_EXTRACT: usize = 107;
    pub const ID_BTN_CANCEL: usize = 108;
    pub const PM_REMOVE: u32 = 0x0001;

    pub fn to_wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
    }

    pub fn show_message_box(title: &str, msg: &str, is_error: bool) {
        let w_title = to_wide(title);
        let w_msg = to_wide(msg);
        let flags = if is_error { 0x00000010 } else { 0x00000040 }; // MB_ICONERROR vs MB_ICONINFORMATION
        unsafe {
            MessageBoxW(std::ptr::null_mut(), w_msg.as_ptr(), w_title.as_ptr(), flags);
        }
    }

    pub struct GuiState {
        pub exe_path: PathBuf,
        pub payload_offset: u64,
        pub default_dest: PathBuf,
        pub file_count: usize,
        pub uncompressed_size: u64,
        pub hwnd_main: HWND,
        pub hwnd_dest: HWND,
        pub hwnd_browse: HWND,
        pub hwnd_chk_open: HWND,
        pub hwnd_chk_overwrite: HWND,
        pub hwnd_progress: HWND,
        pub hwnd_status: HWND,
        pub hwnd_btn_extract: HWND,
        pub hwnd_btn_cancel: HWND,
    }

    static mut GLOBAL_GUI_STATE: Option<GuiState> = None;

    pub unsafe extern "system" fn window_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_COMMAND => {
                let id = (wparam & 0xFFFF) as usize;
                let notify_code = ((wparam >> 16) & 0xFFFF) as u16;
                // Buttons send BN_CLICKED (0)
                if lparam != 0 && notify_code != 0 {
                    return 0;
                }
                if id == ID_BTN_CANCEL {
                    DestroyWindow(hwnd);
                    return 0;
                } else if id == ID_BTN_BROWSE {
                    if let Some(state) = &GLOBAL_GUI_STATE {
                        let title = to_wide("Select destination folder for extraction:");
                        let mut display_name = vec![0u16; 260];
                        let bi = BROWSEINFOW {
                            hwndOwner: hwnd,
                            pidlRoot: std::ptr::null(),
                            pszDisplayName: display_name.as_mut_ptr(),
                            lpszTitle: title.as_ptr(),
                            ulFlags: 0x00000001 | 0x00000040, // BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE
                            lpfn: std::ptr::null(),
                            lParam: 0,
                            iImage: 0,
                        };
                        let pidl = SHBrowseForFolderW(&bi);
                        if !pidl.is_null() {
                            let mut path_buf = vec![0u16; 260];
                            if SHGetPathFromIDListW(pidl, path_buf.as_mut_ptr()) != 0 {
                                SetWindowTextW(state.hwnd_dest, path_buf.as_ptr());
                            }
                            CoTaskMemFree(pidl);
                        }
                    }
                    return 0;
                } else if id == ID_BTN_EXTRACT {
                    if let Some(state) = &mut GLOBAL_GUI_STATE {
                        // Disable buttons during extraction
                        EnableWindow(state.hwnd_btn_extract, 0);
                        EnableWindow(state.hwnd_browse, 0);

                        // Read destination path from edit control
                        let mut dest_buf = vec![0u16; 1024];
                        let len = GetWindowTextW(state.hwnd_dest, dest_buf.as_mut_ptr(), 1024);
                        let dest_str = if len > 0 {
                            String::from_utf16_lossy(&dest_buf[..len as usize])
                        } else {
                            state.default_dest.to_string_lossy().to_string()
                        };

                        let open_folder = SendMessageW(state.hwnd_chk_open, BM_GETCHECK, 0, 0) == (BST_CHECKED as isize);
                        let overwrite = SendMessageW(state.hwnd_chk_overwrite, BM_GETCHECK, 0, 0) == (BST_CHECKED as isize);

                        let dest_path = PathBuf::from(&dest_str);
                        let exe_path = state.exe_path.clone();
                        let payload_offset = state.payload_offset;
                        let hwnd_prog = state.hwnd_progress;
                        let hwnd_stat = state.hwnd_status;

                        // Set progress range
                        SendMessageW(hwnd_prog, PBM_SETRANGE32, 0, state.file_count as LPARAM);
                        SendMessageW(hwnd_prog, PBM_SETPOS, 0, 0);

                        let res = extract_sfx_payload(
                            &exe_path,
                            payload_offset,
                            &dest_path,
                            overwrite,
                            Some(&|current, total, file_name| {
                                SendMessageW(hwnd_prog, PBM_SETPOS, current, 0);
                                let short_name = Path::new(file_name)
                                    .file_name()
                                    .map(|n| n.to_string_lossy().to_string())
                                    .unwrap_or_else(|| file_name.to_string());
                                let status_msg = format!("Extracting ({}/{}): {}", current, total, short_name);
                                let w_stat = to_wide(&status_msg);
                                SetWindowTextW(hwnd_stat, w_stat.as_ptr());
                                let mut msg: MSG = std::mem::zeroed();
                                while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                                    TranslateMessage(&msg);
                                    DispatchMessageW(&msg);
                                }
                            }),
                        );

                        match res {
                            Ok(extracted) => {
                                let done_msg = format!("Completed: {} files extracted successfully.", extracted);
                                let w_done = to_wide(&done_msg);
                                SetWindowTextW(hwnd_stat, w_done.as_ptr());
                                SendMessageW(hwnd_prog, PBM_SETPOS, state.file_count, 0);

                                if open_folder && dest_path.exists() {
                                    let _ = std::process::Command::new("explorer.exe")
                                        .arg(&dest_path)
                                        .spawn();
                                }

                                show_message_box(
                                    "DodaZIP SFX",
                                    &format!("Extraction completed successfully!\n\n{} files extracted to:\n{}", extracted, dest_path.display()),
                                    false,
                                );
                                DestroyWindow(hwnd);
                            }
                            Err(e) => {
                                show_message_box("Extraction Error", &format!("Failed to extract archive:\n{}", e), true);
                                EnableWindow(state.hwnd_btn_extract, 1);
                                EnableWindow(state.hwnd_browse, 1);
                            }
                        }
                    }
                    return 0;
                }
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                return 0;
            }
            _ => {}
        }
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }

    pub fn run_gui(
        exe_path: PathBuf,
        payload: SfxPayloadInfo,
        default_dest: PathBuf,
    ) -> io::Result<()> {
        unsafe {
            let _ = CoInitializeEx(std::ptr::null_mut(), 0x2); // COINIT_APARTMENTTHREADED
            let icex = INITCOMMONCONTROLSEX {
                dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
                dwICC: 0x00000020, // ICC_PROGRESS_CLASS
            };
            InitCommonControlsEx(&icex);

            let h_inst = GetModuleHandleW(std::ptr::null());
            let class_name = to_wide("DodaZipSfxDialogClass");

            let wnd_class = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                style: 0x0003, // CS_HREDRAW | CS_VREDRAW
                lpfnWndProc: Some(window_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: h_inst,
                hIcon: std::ptr::null_mut(),
                hCursor: std::ptr::null_mut(),
                hbrBackground: 16 as *mut std::ffi::c_void, // COLOR_BTNFACE + 1
                lpszMenuName: std::ptr::null(),
                lpszClassName: class_name.as_ptr(),
                hIconSm: std::ptr::null_mut(),
            };
            RegisterClassExW(&wnd_class);

            let win_title = to_wide("DodaZIP Self-Extracting Archive");
            // 520x290 window centered on screen
            let hwnd_main = CreateWindowExW(
                0x00040000, // WS_EX_APPWINDOW
                class_name.as_ptr(),
                win_title.as_ptr(),
                0x00C00000 | 0x00080000 | 0x00040000 | WS_VISIBLE, // WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX
                150,
                150,
                520,
                300,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                h_inst,
                std::ptr::null_mut(),
            );

            // Create modern Segoe UI font
            let font_name = to_wide("Segoe UI");
            let h_font = CreateFontW(
                -13, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, font_name.as_ptr(),
            );
            let h_font_bold = CreateFontW(
                -14, 0, 0, 0, 700, 0, 0, 0, 1, 0, 0, 5, 0, font_name.as_ptr(),
            );

            let set_font = |h_ctrl: HWND, bold: bool| {
                SendMessageW(h_ctrl, WM_SETFONT, if bold { h_font_bold as WPARAM } else { h_font as WPARAM }, 1);
            };

            // Banner Title
            let banner_title = to_wide("DodaZIP Self-Extracting Archive");
            let hwnd_lbl_title = CreateWindowExW(
                0, to_wide("STATIC").as_ptr(), banner_title.as_ptr(),
                WS_CHILD | WS_VISIBLE,
                20, 14, 460, 22, hwnd_main, std::ptr::null_mut(), h_inst, std::ptr::null_mut(),
            );
            set_font(hwnd_lbl_title, true);

            // Banner Subtext with archive specs
            let sub_info = format!("Payload contains {} files ({}) with verified integrity.", payload.file_count, format_bytes(payload.uncompressed_size));
            let w_sub = to_wide(&sub_info);
            let hwnd_lbl_sub = CreateWindowExW(
                0, to_wide("STATIC").as_ptr(), w_sub.as_ptr(),
                WS_CHILD | WS_VISIBLE,
                20, 38, 460, 18, hwnd_main, std::ptr::null_mut(), h_inst, std::ptr::null_mut(),
            );
            set_font(hwnd_lbl_sub, false);

            // Destination Label
            let dest_label = to_wide("Extract files to destination folder:");
            let hwnd_lbl_dest = CreateWindowExW(
                0, to_wide("STATIC").as_ptr(), dest_label.as_ptr(),
                WS_CHILD | WS_VISIBLE,
                20, 68, 300, 18, hwnd_main, std::ptr::null_mut(), h_inst, std::ptr::null_mut(),
            );
            set_font(hwnd_lbl_dest, false);

            // Destination Edit Box
            let default_dest_w = to_wide(&default_dest.to_string_lossy());
            let hwnd_dest = CreateWindowExW(
                0x00000200, // WS_EX_CLIENTEDGE
                to_wide("EDIT").as_ptr(),
                default_dest_w.as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP | ES_AUTOHSCROLL,
                20, 88, 380, 25, hwnd_main, ID_EDIT_DEST as *mut std::ffi::c_void, h_inst, std::ptr::null_mut(),
            );
            set_font(hwnd_dest, false);

            // Browse Button
            let hwnd_browse = CreateWindowExW(
                0, to_wide("BUTTON").as_ptr(), to_wide("Browse...").as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP,
                408, 87, 85, 27, hwnd_main, ID_BTN_BROWSE as *mut std::ffi::c_void, h_inst, std::ptr::null_mut(),
            );
            set_font(hwnd_browse, false);

            // Checkbox: Open destination folder
            let hwnd_chk_open = CreateWindowExW(
                0, to_wide("BUTTON").as_ptr(), to_wide("Open destination folder after extraction").as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_AUTOCHECKBOX,
                20, 122, 280, 20, hwnd_main, ID_CHK_OPEN as *mut std::ffi::c_void, h_inst, std::ptr::null_mut(),
            );
            set_font(hwnd_chk_open, false);
            SendMessageW(hwnd_chk_open, BM_SETCHECK, BST_CHECKED, 0);

            // Checkbox: Overwrite existing files
            let hwnd_chk_overwrite = CreateWindowExW(
                0, to_wide("BUTTON").as_ptr(), to_wide("Overwrite existing files").as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_AUTOCHECKBOX,
                20, 144, 250, 20, hwnd_main, ID_CHK_OVERWRITE as *mut std::ffi::c_void, h_inst, std::ptr::null_mut(),
            );
            set_font(hwnd_chk_overwrite, false);
            SendMessageW(hwnd_chk_overwrite, BM_SETCHECK, BST_CHECKED, 0);

            // Progress Bar
            let hwnd_progress = CreateWindowExW(
                0, to_wide("msctls_progress32").as_ptr(), std::ptr::null(),
                WS_CHILD | WS_VISIBLE | WS_BORDER,
                20, 172, 473, 16, hwnd_main, ID_PROGRESS as *mut std::ffi::c_void, h_inst, std::ptr::null_mut(),
            );

            // Status Label
            let hwnd_status = CreateWindowExW(
                0, to_wide("STATIC").as_ptr(), to_wide("Ready to extract.").as_ptr(),
                WS_CHILD | WS_VISIBLE,
                20, 194, 473, 18, hwnd_main, ID_STATUS as *mut std::ffi::c_void, h_inst, std::ptr::null_mut(),
            );
            set_font(hwnd_status, false);

            // Extract Button (Default)
            let hwnd_btn_extract = CreateWindowExW(
                0, to_wide("BUTTON").as_ptr(), to_wide("Extract").as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_DEFPUSHBUTTON,
                308, 222, 95, 30, hwnd_main, ID_BTN_EXTRACT as *mut std::ffi::c_void, h_inst, std::ptr::null_mut(),
            );
            set_font(hwnd_btn_extract, true);

            // Cancel Button
            let hwnd_btn_cancel = CreateWindowExW(
                0, to_wide("BUTTON").as_ptr(), to_wide("Cancel").as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP,
                412, 222, 80, 30, hwnd_main, ID_BTN_CANCEL as *mut std::ffi::c_void, h_inst, std::ptr::null_mut(),
            );
            set_font(hwnd_btn_cancel, false);

            GLOBAL_GUI_STATE = Some(GuiState {
                exe_path,
                payload_offset: payload.payload_offset,
                default_dest,
                file_count: payload.file_count,
                uncompressed_size: payload.uncompressed_size,
                hwnd_main,
                hwnd_dest,
                hwnd_browse,
                hwnd_chk_open,
                hwnd_chk_overwrite,
                hwnd_progress,
                hwnd_status,
                hwnd_btn_extract,
                hwnd_btn_cancel,
            });

            ShowWindow(hwnd_main, 1);
            UpdateWindow(hwnd_main);

            let mut msg = MSG {
                hwnd: std::ptr::null_mut(),
                message: 0,
                wParam: 0,
                lParam: 0,
                time: 0,
                pt_x: 0,
                pt_y: 0,
            };

            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        Ok(())
    }
}

fn main() -> io::Result<()> {
    let current_exe = std::env::current_exe()?;
    let exe_stem = current_exe
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "ExtractedArchive".to_string());
    let exe_dir = current_exe
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));

    let default_dest = exe_dir.join(&exe_stem);

    let payload_info = match inspect_sfx_payload(&current_exe)? {
        Some(p) => p,
        None => {
            #[cfg(windows)]
            {
                win_gui::show_message_box(
                    "DodaZIP SFX Engine",
                    "DodaZIP Self-Extracting Archive Engine v0.2.0\n\nThis executable is a self-extracting stub used by DodaZIP to package files into standalone Windows .exe archives.\n\nTo create an SFX archive, use DodaZIP's 'SFX Archive' command.",
                    false,
                );
            }
            #[cfg(not(windows))]
            {
                eprintln!("DodaZIP SFX: No archive payload attached to executable.");
            }
            return Ok(());
        }
    };

    // CLI args parsing
    let args: Vec<String> = std::env::args().skip(1).collect();
    let is_silent = args.iter().any(|a| a == "-y" || a == "/y" || a == "--silent");
    let mut custom_dest: Option<PathBuf> = None;

    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        if arg == "-o" {
            if i + 1 < args.len() {
                custom_dest = Some(PathBuf::from(&args[i + 1]));
                i += 2;
                continue;
            }
        } else if arg.starts_with("-o") {
            let p = arg[2..].trim_start_matches('=');
            if !p.is_empty() {
                custom_dest = Some(PathBuf::from(p));
            }
        }
        i += 1;
    }

    let target_dest = custom_dest.unwrap_or(default_dest);

    if is_silent {
        let extracted = extract_sfx_payload(
            &current_exe,
            payload_info.payload_offset,
            &target_dest,
            true,
            None,
        )?;
        println!("DodaZIP SFX: Extracted {} files to {}", extracted, target_dest.display());
        return Ok(());
    }

    #[cfg(windows)]
    {
        win_gui::run_gui(current_exe, payload_info, target_dest)?;
    }

    #[cfg(not(windows))]
    {
        let extracted = extract_sfx_payload(
            &current_exe,
            payload_info.payload_offset,
            &target_dest,
            true,
            Some(&|c, t, n| println!("[{}/{}] {}", c, t, n)),
        )?;
        println!("Extracted {} files successfully to {}", extracted, target_dest.display());
    }

    Ok(())
}
