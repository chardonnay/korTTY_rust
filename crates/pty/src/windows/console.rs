//! Opens a pseudoconsole through the verified bundled host or the Windows API.

use std::ffi::CStr;
use std::fs::{File, OpenOptions};
use std::io;
use std::num::NonZeroUsize;
use std::os::windows::ffi::OsStrExt as _;
use std::os::windows::fs::OpenOptionsExt as _;
use std::os::windows::io::{AsRawHandle as _, OwnedHandle};
use std::path::Path;
use std::ptr::null_mut;
use std::sync::OnceLock;

use sha2::{Digest, Sha256};
use windows_sys::Win32::Foundation::{FARPROC, FreeLibrary, HANDLE, HMODULE};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_LIST_DIRECTORY,
    FILE_READ_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE,
};
use windows_sys::Win32::System::Console::{
    COORD, ClosePseudoConsole, CreatePseudoConsole, HPCON, ResizePseudoConsole,
};
use windows_sys::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows_sys::core::HRESULT;

use super::{Size, coordinate, hresult};

type Create = unsafe extern "system" fn(COORD, HANDLE, HANDLE, u32, *mut HPCON) -> HRESULT;
type Resize = unsafe extern "system" fn(HPCON, COORD) -> HRESULT;
type Close = unsafe extern "system" fn(HPCON);

struct Api {
    create: Create,
    resize: Resize,
    close: Close,
}

static SYSTEM: Api = Api {
    create: CreatePseudoConsole,
    resize: ResizePseudoConsole,
    close: ClosePseudoConsole,
};
static BUNDLED: OnceLock<Option<Bundled>> = OnceLock::new();

pub(super) struct Console {
    handle: HPCON,
    api: &'static Api,
}

impl Console {
    pub(super) fn new(size: Size, input: &OwnedHandle, output: &OwnedHandle) -> io::Result<Self> {
        if let Some(bundled) = BUNDLED.get_or_init(|| Bundled::load().ok())
            && let Ok(console) = Self::open(&bundled.api, size, input, output)
        {
            return Ok(console);
        }
        Self::open(&SYSTEM, size, input, output)
    }

    fn open(
        api: &'static Api,
        size: Size,
        input: &OwnedHandle,
        output: &OwnedHandle,
    ) -> io::Result<Self> {
        let mut handle = 0;
        // SAFETY: The input and output are live synchronous pipe endpoints.
        hresult(unsafe {
            (api.create)(
                coordinate(size),
                input.as_raw_handle(),
                output.as_raw_handle(),
                0,
                &mut handle,
            )
        })?;
        Ok(Self { handle, api })
    }

    pub(super) fn handle(&self) -> HPCON {
        self.handle
    }

    pub(super) fn resize(&self, size: Size) -> io::Result<()> {
        // SAFETY: The owning guard keeps the console and its API alive.
        hresult(unsafe { (self.api.resize)(self.handle, coordinate(size)) })
    }
}

impl Drop for Console {
    fn drop(&mut self) {
        // SAFETY: The handle is owned by this guard and uses its original API.
        unsafe { (self.api.close)(self.handle) };
    }
}

#[derive(serde::Deserialize)]
struct Component {
    bytes: u64,
    sha256: String,
}

#[derive(serde::Deserialize)]
struct Pair {
    dll: Component,
    host: Component,
}

struct Bundled {
    api: Api,
    _library: Library,
    _directory: File,
    _dll: File,
    _host: File,
}

impl Bundled {
    fn load() -> io::Result<Self> {
        let architecture = match std::env::consts::ARCH {
            "aarch64" => "arm64",
            "x86_64" => "x64",
            _ => return Err(unavailable()),
        };
        let manifest: serde_json::Value =
            serde_json::from_str(include_str!("../../conpty-package.json"))
                .map_err(io::Error::other)?;
        let pair: Pair =
            serde_json::from_value(manifest[architecture].clone()).map_err(io::Error::other)?;
        let current = std::env::current_exe()?.canonicalize()?;
        let directory = current.parent().ok_or_else(unavailable)?.join("conpty");
        let pinned = OpenOptions::new()
            .access_mode(FILE_LIST_DIRECTORY | FILE_READ_ATTRIBUTES)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(&directory)?;
        let metadata = pinned.metadata()?;
        if !metadata.is_dir() || kortty_files::tree::is_reparse_point(&metadata) {
            return Err(unavailable());
        }
        let dll_path = directory.join("conpty.dll");
        let dll = verify(&dll_path, &pair.dll)?;
        let host = verify(&directory.join("OpenConsole.exe"), &pair.host)?;
        let library = Library::open(&dll_path)?;
        // SAFETY: The module's bytes match the pinned Microsoft redistributable.
        // These are the documented Win32 signatures for its three exports.
        let api = unsafe {
            Api {
                create: std::mem::transmute::<unsafe extern "system" fn() -> isize, Create>(
                    library.export(c"ConptyCreatePseudoConsole")?,
                ),
                resize: std::mem::transmute::<unsafe extern "system" fn() -> isize, Resize>(
                    library.export(c"ConptyResizePseudoConsole")?,
                ),
                close: std::mem::transmute::<unsafe extern "system" fn() -> isize, Close>(
                    library.export(c"ConptyClosePseudoConsole")?,
                ),
            }
        };
        Ok(Self {
            api,
            _library: library,
            _directory: pinned,
            _dll: dll,
            _host: host,
        })
    }
}

fn verify(path: &Path, expected: &Component) -> io::Result<File> {
    // Keep the verified image bound to this path while it can be loaded.
    let mut file = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file()
        || kortty_files::tree::is_reparse_point(&metadata)
        || metadata.len() != expected.bytes
    {
        return Err(unavailable());
    }
    let mut hash = Sha256::new();
    io::copy(&mut file, &mut hash)?;
    if format!("{:x}", hash.finalize()) != expected.sha256 {
        return Err(unavailable());
    }
    Ok(file)
}

fn unavailable() -> io::Error {
    io::Error::other("The bundled Windows console host is unavailable")
}

struct Library(NonZeroUsize);

impl Library {
    fn open(path: &Path) -> io::Result<Self> {
        let path: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        // SAFETY: The absolute path is terminated, and dependencies are
        // resolved exclusively from the operating system.
        let handle =
            unsafe { LoadLibraryExW(path.as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32) };
        Ok(Self(
            NonZeroUsize::new(handle as usize).ok_or_else(io::Error::last_os_error)?,
        ))
    }

    fn export(&self, name: &CStr) -> io::Result<unsafe extern "system" fn() -> isize> {
        // SAFETY: The module and NUL-terminated export name are live.
        let proc: FARPROC =
            unsafe { GetProcAddress(self.0.get() as HMODULE, name.as_ptr().cast()) };
        proc.ok_or_else(io::Error::last_os_error)
    }
}

impl Drop for Library {
    fn drop(&mut self) {
        // SAFETY: This guard owns the reference returned by LoadLibraryExW.
        unsafe { FreeLibrary(self.0.get() as HMODULE) };
    }
}
