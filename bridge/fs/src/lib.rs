//! Read-only filesystem boundary for Pruv. See SPEC.md for the wire values.
use std::fs::{self, File, OpenOptions};
use std::io;
use std::time::{SystemTime, UNIX_EPOCH};

mod path;
pub use path::*;

pub const FILE: i64 = 1;
pub const DIRECTORY: i64 = 2;
pub const LINK: i64 = 3;
pub const OTHER: i64 = 4;
pub const NOT_FOUND: i64 = 1;
pub const READ_FAILED: i64 = 2;
pub const IS_LINK: i64 = 3;

#[derive(Debug, Clone, PartialEq)]
pub struct Info {
    pub kind: i64,
    pub size: i64,
    pub mtime_ms: f64,
    pub dev_hi: i64,
    pub dev_lo: i64,
    pub ino_hi: i64,
    pub ino_lo: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub name: String,
    pub kind: i64,
}

pub fn same_file(a: &Info, b: &Info) -> bool {
    (a.dev_hi, a.dev_lo, a.ino_hi, a.ino_lo) == (b.dev_hi, b.dev_lo, b.ino_hi, b.ino_lo)
}

fn kind(t: fs::FileType) -> i64 {
    if t.is_symlink() {
        LINK
    } else if t.is_dir() {
        DIRECTORY
    } else if t.is_file() {
        FILE
    } else {
        OTHER
    }
}

fn info(kind: i64, size: u64, time: SystemTime, dev: u64, ino: u64) -> io::Result<Info> {
    let (sign, d) = match time.duration_since(UNIX_EPOCH) {
        Ok(d) => (1.0, d),
        Err(e) => (-1.0, e.duration()),
    };
    Ok(Info {
        kind,
        size: size.try_into().map_err(|_| io::ErrorKind::InvalidData)?,
        mtime_ms: sign * (d.as_secs() as f64 * 1000.0 + d.subsec_nanos() as f64 / 1e6),
        dev_hi: (dev >> 32) as i64,
        dev_lo: dev as u32 as i64,
        ino_hi: (ino >> 32) as i64,
        ino_lo: ino as u32 as i64,
    })
}

fn output<T>(result: io::Result<T>, err: &mut i64) -> Option<T> {
    *err = match &result {
        Ok(_) => 0,
        Err(e) if e.kind() == io::ErrorKind::NotFound => NOT_FOUND,
        Err(_) => READ_FAILED,
    };
    result.ok()
}

#[cfg(unix)]
fn metadata(m: fs::Metadata) -> io::Result<Info> {
    use std::os::unix::fs::MetadataExt;
    info(
        kind(m.file_type()),
        m.len(),
        m.modified()?,
        m.dev(),
        m.ino(),
    )
}

#[cfg(windows)]
mod win {
    use super::*;
    use std::os::windows::{
        fs::{MetadataExt, OpenOptionsExt},
        io::AsRawHandle,
    };
    use windows_sys::Win32::Storage::FileSystem::*;

    pub fn open(path: &str, data: bool) -> io::Result<File> {
        let mut opts = OpenOptions::new();
        if data {
            opts.read(true);
        } else {
            opts.access_mode(0);
        }
        opts.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS)
            .open(path)
    }

    pub fn entry_kind(m: &fs::Metadata) -> i64 {
        if m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            LINK
        } else {
            kind(m.file_type())
        }
    }

    pub fn metadata(file: &File) -> io::Result<Info> {
        let m = file.metadata()?;
        let mut data = std::mem::MaybeUninit::<BY_HANDLE_FILE_INFORMATION>::uninit();
        // SAFETY: file owns a live handle throughout the call. On success the
        // API initializes every field of the caller-provided output structure.
        let data = unsafe {
            if GetFileInformationByHandle(file.as_raw_handle(), data.as_mut_ptr()) == 0 {
                return Err(io::Error::last_os_error());
            }
            data.assume_init()
        };
        let index = (u64::from(data.nFileIndexHigh) << 32) | u64::from(data.nFileIndexLow);
        info(
            entry_kind(&m),
            m.len(),
            m.modified()?,
            data.dwVolumeSerialNumber.into(),
            index,
        )
    }
}

pub fn lstat(path: &str, err: &mut i64) -> Option<Info> {
    #[cfg(unix)]
    let result = fs::symlink_metadata(path).and_then(metadata);
    #[cfg(windows)]
    let result = win::open(path, false).and_then(|f| win::metadata(&f));
    output(result, err)
}

pub fn stat(file: &File, err: &mut i64) -> Option<Info> {
    #[cfg(unix)]
    let result = file.metadata().and_then(metadata);
    #[cfg(windows)]
    let result = win::metadata(file);
    output(result, err)
}

pub fn open_read(path: &str, err: &mut i64) -> Option<File> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        // OpenOptionsExt takes raw ABI flags. O_NONBLOCK also prevents a
        // substituted FIFO from waiting for a writer before the handle check.
        #[cfg(target_os = "macos")]
        const OPEN: (i32, i32) = (0x100 | 0x4, 62); // flags, ELOOP
        #[cfg(target_os = "linux")]
        const OPEN: (i32, i32) = (
            if cfg!(any(target_arch = "arm", target_arch = "aarch64")) {
                0x8000
            } else {
                0x20000
            } | 0x800,
            40,
        );
        let result = OpenOptions::new()
            .read(true)
            .custom_flags(OPEN.0)
            .open(path);
        if let Err(e) = &result {
            // An intermediate loop also reports ELOOP. Only classify a
            // confirmed final link as refused. Never reopen the path.
            if e.raw_os_error() == Some(OPEN.1)
                && fs::symlink_metadata(path).is_ok_and(|m| m.is_symlink())
            {
                *err = IS_LINK;
                return None;
            }
        }
        output(result, err)
    }
    #[cfg(windows)]
    {
        let file = output(win::open(path, true), err)?;
        if win::entry_kind(&output(file.metadata(), err)?) == LINK {
            *err = IS_LINK;
            return None;
        }
        Some(file)
    }
}

pub fn close(file: File) {
    drop(file);
}

pub fn pread(file: &mut File, offset: i64, len: i64, err: &mut i64) -> Option<Vec<u8>> {
    if offset < 0 || !(0..=1 << 40).contains(&len) {
        *err = READ_FAILED;
        return None;
    }
    #[cfg(windows)]
    {
        // Windows seek_read moves the synchronous handle's cursor. Pruv
        // lends the handle exclusively, including the restore on failure.
        use std::io::{Seek, SeekFrom};
        let saved = output(file.stream_position(), err)?;
        let result = read_bytes(file, offset, len, err);
        if file.seek(SeekFrom::Start(saved)).is_err() {
            *err = READ_FAILED;
            return None;
        }
        result
    }
    #[cfg(unix)]
    read_bytes(file, offset, len, err)
}

fn read_bytes(file: &File, offset: i64, len: i64, err: &mut i64) -> Option<Vec<u8>> {
    *err = 0;
    let mut bytes = Vec::new();
    // A large requested length need not imply a large file. Grow on demand
    // and stop at the first short read, including EOF.
    while bytes.len() < len as usize {
        let start = bytes.len();
        let count = (len as usize - start).min(8 * 1024 * 1024);
        if bytes.try_reserve(count).is_err() {
            *err = READ_FAILED;
            return None;
        }
        bytes.resize(start + count, 0);
        let position = offset as u64 + start as u64;
        let n = loop {
            #[cfg(unix)]
            let read = std::os::unix::fs::FileExt::read_at(file, &mut bytes[start..], position);
            #[cfg(windows)]
            let read =
                std::os::windows::fs::FileExt::seek_read(file, &mut bytes[start..], position);
            match read {
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                other => break output(other, err)?,
            }
        };
        if n < count {
            bytes.truncate(start + n);
            break;
        }
    }
    Some(bytes)
}

fn utf8(name: std::ffi::OsString) -> io::Result<String> {
    name.into_string()
        .map_err(|_| io::ErrorKind::InvalidData.into())
}

pub fn realpath(path: &str, err: &mut i64) -> String {
    let result = fs::canonicalize(path).and_then(|p| utf8(p.into_os_string()));
    let resolved = output(result, err).unwrap_or_default();
    #[cfg(windows)]
    if let Some(path) = resolved.strip_prefix(r"\\?\") {
        if let Some(share) = path.strip_prefix(r"UNC\") {
            return format!(r"\\{share}");
        }
        if path.as_bytes().get(1) == Some(&b':') {
            return path.to_owned();
        }
    }
    resolved
}

pub fn readdir(path: &str, err: &mut i64) -> Vec<Entry> {
    let result = fs::read_dir(path).and_then(|dir| {
        dir.map(|item| {
            let e = item?;
            #[cfg(unix)]
            let kind = kind(e.file_type()?);
            #[cfg(windows)]
            let kind = win::entry_kind(&e.metadata()?);
            Ok(Entry {
                name: utf8(e.file_name())?,
                kind,
            })
        })
        .collect()
    });
    output(result, err).unwrap_or_default()
}
