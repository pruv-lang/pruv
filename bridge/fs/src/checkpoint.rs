use super::*;

pub fn readlink(path: &str, err: &mut i64) -> String {
    // std can report a long or dot-ended target in verbatim form.
    let target = output(
        fs::read_link(&*native(entry_path(path))).and_then(|p| utf8(p.into_os_string())),
        err,
    )
    .unwrap_or_default();
    path::canonical(cfg!(windows), target)
}

pub fn symlink(target: &str, path: &str, directory: bool, err: &mut i64) {
    #[cfg(unix)]
    let result = {
        let _ = directory;
        std::os::unix::fs::symlink(target, path)
    };
    #[cfg(windows)]
    let result = {
        let (target, path) = (path::link_target(target), native(path));
        if directory {
            std::os::windows::fs::symlink_dir(&*target, &*path)
        } else {
            std::os::windows::fs::symlink_file(&*target, &*path)
        }
    };
    output(result, err);
}

pub fn unlink(path: &str, err: &mut i64) {
    let path = &*native(entry_path(path));
    #[cfg(unix)]
    let result = fs::remove_file(path);
    #[cfg(windows)]
    let result = (|| {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Storage::FileSystem::*;
        // Inspect and delete through one handle, including directory symlinks.
        let f = win::open(path, DELETE | FILE_READ_ATTRIBUTES)?;
        if !matches!(win::file_kind(&f)?, FILE | LINK) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let extended = FILE_DISPOSITION_INFO_EX {
            Flags: FILE_DISPOSITION_FLAG_DELETE
                | FILE_DISPOSITION_FLAG_POSIX_SEMANTICS
                | FILE_DISPOSITION_FLAG_IGNORE_READONLY_ATTRIBUTE,
        };
        // SAFETY: the typed disposition and file handle live through this call.
        if unsafe {
            SetFileInformationByHandle(
                f.as_raw_handle(),
                FileDispositionInfoEx,
                (&extended as *const FILE_DISPOSITION_INFO_EX).cast(),
                std::mem::size_of_val(&extended) as u32,
            )
        } != 0
        {
            return Ok(());
        }
        // Older filesystems may support only delete-on-close.
        let disposition = FILE_DISPOSITION_INFO { DeleteFile: true };
        // SAFETY: the live handle and typed input remain valid for this call.
        if unsafe {
            SetFileInformationByHandle(
                f.as_raw_handle(),
                FileDispositionInfo,
                (&disposition as *const FILE_DISPOSITION_INFO).cast(),
                std::mem::size_of_val(&disposition) as u32,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    })();
    output(result, err);
}

pub fn rmdir_if_empty(path: &str, err: &mut i64) -> bool {
    let path = entry_path(path);
    let result = (|| {
        let last = path
            .rsplit(std::path::is_separator)
            .next()
            .unwrap_or_default();
        #[cfg(windows)]
        let last = last.rsplit(':').next().unwrap_or_default();
        if matches!(last, "." | "..") {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        // Resolving would remove the dot components refused above.
        let path = &*native(path);
        #[cfg(windows)]
        if win::entry_kind(&fs::symlink_metadata(path)?, path)? != DIRECTORY {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        match fs::remove_dir(path) {
            Ok(()) => Ok(true),
            Err(e) if e.kind() == io::ErrorKind::DirectoryNotEmpty => Ok(false),
            Err(e) => Err(e),
        }
    })();
    output(result, err).unwrap_or(false)
}

pub fn chmod(path: &str, mode: i64, err: &mut i64) {
    output(
        (|| {
            if !(0..=0o7777).contains(&mode) {
                return Err(io::ErrorKind::InvalidInput.into());
            }
            #[cfg(unix)]
            let permissions =
                <fs::Permissions as std::os::unix::fs::PermissionsExt>::from_mode(mode as u32);
            #[cfg(windows)]
            {
                use std::os::windows::{fs::MetadataExt, io::AsRawHandle};
                use windows_sys::Win32::Storage::FileSystem::*;
                // Follow the target once and update that same handle.
                let access = FILE_READ_ATTRIBUTES | FILE_WRITE_ATTRIBUTES;
                let file = win::open_following(&native(path), access)?;
                let mut attrs = file.metadata()?.file_attributes() & !FILE_ATTRIBUTE_NORMAL;
                if mode & 0o200 == 0 {
                    attrs |= FILE_ATTRIBUTE_READONLY;
                } else {
                    attrs &= !FILE_ATTRIBUTE_READONLY;
                }
                // Zero means no change. NORMAL clears the last attribute.
                let basic = FILE_BASIC_INFO {
                    FileAttributes: if attrs == 0 {
                        FILE_ATTRIBUTE_NORMAL
                    } else {
                        attrs
                    },
                    ..Default::default()
                };
                // SAFETY: the handle and typed basic information live through the call.
                if unsafe {
                    SetFileInformationByHandle(
                        file.as_raw_handle(),
                        FileBasicInfo,
                        (&basic as *const FILE_BASIC_INFO).cast(),
                        std::mem::size_of_val(&basic) as u32,
                    )
                } == 0
                {
                    return Err(io::Error::last_os_error());
                }
                Ok(())
            }
            #[cfg(unix)]
            fs::set_permissions(path, permissions)
        })(),
        err,
    );
}

/// The last millisecond since 1970 that `Info.mtime_ns` holds (year 2262).
const MAX_MTIME_MS: i64 = i64::MAX / 1_000_000;

/// Sets the modification time of the entry at `path` to `ms` milliseconds since
/// 1970 (0 through `MAX_MTIME_MS`). A final link is not followed: the link's own
/// time changes. The access time stays.
pub fn set_mtime(path: &str, ms: i64, err: &mut i64) {
    if !(0..=MAX_MTIME_MS).contains(&ms) {
        refuse(err);
        return;
    }
    let path = entry_path(path);
    #[cfg(unix)]
    let result = {
        use rustix::fs::{utimensat, AtFlags, Timespec, Timestamps, CWD, UTIME_OMIT};
        let times = Timestamps {
            last_access: Timespec {
                tv_sec: 0,
                tv_nsec: UTIME_OMIT,
            },
            last_modification: Timespec {
                tv_sec: ms / 1000,
                tv_nsec: (ms % 1000 * 1_000_000) as _,
            },
        };
        utimensat(CWD, path, &times, AtFlags::SYMLINK_NOFOLLOW).map_err(io::Error::from)
    };
    // win::open takes a reparse point itself, not its target.
    #[cfg(windows)]
    let result = win::open(
        &native(path),
        windows_sys::Win32::Storage::FileSystem::FILE_WRITE_ATTRIBUTES,
    )
    .and_then(|f| f.set_modified(UNIX_EPOCH + std::time::Duration::from_millis(ms as u64)));
    output(result, err);
}

pub fn umask(err: &mut i64) -> i64 {
    #[cfg(windows)]
    let result = Ok(0);
    #[cfg(unix)]
    let result = (|| {
        // Never temporarily change the process mask in a multithreaded host.
        #[cfg(target_os = "linux")]
        if let Ok(status) = fs::read_to_string("/proc/thread-self/status") {
            if let Some(value) = status.lines().find_map(|line| line.strip_prefix("Umask:")) {
                return i64::from_str_radix(value.trim(), 8)
                    .map_err(|_| io::ErrorKind::InvalidData.into());
            }
        }
        let child = std::process::Command::new("/bin/sh")
            .env_clear()
            .args(["-c", "umask"])
            .output()?;
        if !child.status.success() {
            return Err(io::ErrorKind::Other.into());
        }
        i64::from_str_radix(String::from_utf8_lossy(&child.stdout).trim(), 8)
            .map_err(|_| io::ErrorKind::InvalidData.into())
    })();
    output(result, err).unwrap_or(0)
}

pub fn statfs_free(path: &str, err: &mut i64) -> i64 {
    #[cfg(unix)]
    let result = rustix::fs::statvfs(path)
        .map(|s| s.f_bavail.saturating_mul(s.f_frsize))
        .map_err(io::Error::from);
    #[cfg(windows)]
    let result = (|| {
        use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
        let resolved = fs::canonicalize(&*native(path))?;
        let dir = if resolved.is_dir() {
            &resolved
        } else {
            resolved.parent().ok_or(io::ErrorKind::InvalidInput)?
        };
        let name = wide(dir.to_str().ok_or(io::ErrorKind::InvalidData)?)?;
        let mut available = 0;
        // SAFETY: name is terminated and available is a writable u64.
        if unsafe {
            GetDiskFreeSpaceExW(
                name.as_ptr(),
                &mut available,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(available)
    })();
    output(result, err).unwrap_or(0).min(i64::MAX as u64) as i64
}

/// The type of the file system that holds an existing file or folder, following
/// links: the name the system gives (macOS, Windows), or on Linux the name
/// fstype.pruv gives the magic number. Empty on failure.
pub fn statfs_type(path: &str, err: &mut i64) -> String {
    #[cfg(any(target_os = "linux", target_os = "android"))]
    let result = rustix::fs::statfs(path)
        // f_type's width and sign differ between ABIs; the magic is 32 bits.
        .map(|s| super::fstype::fs_type_name((s.f_type as u64 & 0xffff_ffff) as i64))
        .map_err(io::Error::from);
    #[cfg(target_vendor = "apple")]
    let result = rustix::fs::statfs(path)
        .map_err(io::Error::from)
        .and_then(|s| {
            let name = s.f_fstypename.iter().take_while(|&&c| c != 0);
            String::from_utf8(name.map(|&c| c as u8).collect())
                .map_err(|_| io::ErrorKind::InvalidData.into())
        });
    #[cfg(windows)]
    let result = (|| {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Storage::FileSystem::GetVolumeInformationByHandleW;
        let file = win::open_following(&native(path), 0)?;
        let mut name = [0u16; 261];
        // SAFETY: the handle is live, the name buffer has the given length and
        // every other output is declined with a null pointer.
        if unsafe {
            GetVolumeInformationByHandleW(
                file.as_raw_handle(),
                std::ptr::null_mut(),
                0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                name.as_mut_ptr(),
                name.len() as u32,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        let end = name.iter().position(|&c| c == 0).unwrap_or(name.len());
        String::from_utf16(&name[..end]).map_err(|_| io::ErrorKind::InvalidData.into())
    })();
    #[cfg(not(any(
        target_os = "linux",
        target_os = "android",
        target_vendor = "apple",
        windows
    )))]
    let result: io::Result<String> = {
        let _ = path;
        Err(io::ErrorKind::Unsupported.into())
    };
    output(result, err).unwrap_or_default()
}

pub fn lock_file(file: &File, err: &mut i64) -> bool {
    output(
        match file.try_lock() {
            Ok(()) => Ok(true),
            Err(fs::TryLockError::WouldBlock) => Ok(false),
            Err(fs::TryLockError::Error(e)) => Err(e),
        },
        err,
    )
    .unwrap_or(false)
}

pub fn clone_file(src: &str, dst: &str, err: &mut i64) {
    let Some(input) = open_read(src, err) else {
        return;
    };
    let Some(meta) = output(input.metadata(), err) else {
        return;
    };
    if !meta.is_file() {
        refuse(err);
        return;
    }
    if clone_at(&input, dst) {
        return;
    }
    let Some(dest) = create_new(dst, err) else {
        return;
    };
    fill(input, dest, meta.len(), err);
}

/// clone_file that also gives the new file the source permissions (like copyFile with
/// COPYFILE_EXCL) and removes the file it created when the copy fails.
pub fn copy_exclusive(src: &str, dst: &str, err: &mut i64) {
    let Some(input) = open_read(src, err) else {
        return;
    };
    let Some(meta) = output(input.metadata(), err) else {
        return;
    };
    if !meta.is_file() {
        refuse(err);
        return;
    }
    if clone_at(&input, dst) {
        return;
    }
    let Some(dest) = create_new(dst, err) else {
        return;
    };
    let permissions = output(dest.0.set_permissions(meta.permissions()), err);
    if permissions.is_some() {
        fill(input, dest, meta.len(), err);
    } else {
        drop(dest);
    }
    if *err != 0 {
        let _ = fs::remove_file(&*native(dst));
    }
}

// macOS fclonefileat creates the destination with the source metadata, or fails on an existing name.
fn clone_at(_input: &File, _dst: &str) -> bool {
    #[cfg(target_os = "macos")]
    return rustix::fs::fclonefileat(
        _input,
        rustix::fs::CWD,
        _dst,
        rustix::fs::CloneFlags::empty(),
    )
    .is_ok();
    #[cfg(not(target_os = "macos"))]
    false
}

fn fill(mut input: File, mut dest: WriteFile, len: u64, err: &mut i64) {
    #[cfg(target_os = "linux")]
    if rustix::fs::ioctl_ficlone(&dest.0, &input).is_ok() {
        return;
    }
    #[cfg(windows)]
    {
        use std::io::Seek;
        let copied = duplicate_extents(&input, &dest.0, len);
        if copied == len {
            return;
        }
        if output(
            (|| {
                dest.0.set_len(copied)?;
                if copied != 0 {
                    input.seek(io::SeekFrom::Start(copied))?;
                    dest.0.seek(io::SeekFrom::Start(copied))?;
                }
                Ok(())
            })(),
            err,
        )
        .is_none()
        {
            return;
        }
    }
    #[cfg(not(windows))]
    let _ = len;
    output(io::copy(&mut input, &mut dest.0), err);
}

#[cfg(windows)]
fn duplicate_extents(src: &File, dst: &File, size: u64) -> u64 {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::System::{
        Ioctl::{DUPLICATE_EXTENTS_DATA, FSCTL_DUPLICATE_EXTENTS_TO_FILE},
        IO::DeviceIoControl,
    };
    // ReFS uses 64 KiB or 4 KiB clusters. Keep each completed prefix and
    // copy just the remainder if the smaller alignment is unsupported.
    if size < 4096 || dst.set_len(size).is_err() {
        return 0;
    }
    let mut offset = 0;
    while size - offset >= 4096 {
        let remaining = (size - offset).min(1 << 30);
        let alignment = if remaining >= 65536 { 65536 } else { 4096 };
        let count = remaining / alignment * alignment;
        let data = DUPLICATE_EXTENTS_DATA {
            FileHandle: src.as_raw_handle(),
            SourceFileOffset: offset as i64,
            TargetFileOffset: offset as i64,
            ByteCount: count as i64,
        };
        let mut returned = 0;
        // SAFETY: synchronous request, both files and the typed input live until return.
        if unsafe {
            DeviceIoControl(
                dst.as_raw_handle(),
                FSCTL_DUPLICATE_EXTENTS_TO_FILE,
                (&data as *const DUPLICATE_EXTENTS_DATA).cast(),
                std::mem::size_of_val(&data) as u32,
                std::ptr::null_mut(),
                0,
                &mut returned,
                std::ptr::null_mut(),
            )
        } == 0
        {
            break;
        }
        offset += count;
    }
    offset
}
