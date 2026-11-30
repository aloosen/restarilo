use std::fs::File;
use std::os::windows::io::AsRawHandle;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Storage::FileSystem::{
    LockFileEx, UnlockFileEx, LOCKFILE_EXCLUSIVE_LOCK, LOCKFILE_FAIL_IMMEDIATELY,
};
use windows::Win32::System::IO::OVERLAPPED;

pub(super) fn try_lock(file: &File) -> Result<bool, String> {
    let mut overlapped = OVERLAPPED::default();
    let ok = unsafe {
        LockFileEx(
            HANDLE(file.as_raw_handle() as isize),
            LOCKFILE_EXCLUSIVE_LOCK | LOCKFILE_FAIL_IMMEDIATELY,
            0,
            u32::MAX,
            u32::MAX,
            &mut overlapped,
        )
    };
    match ok {
        Ok(()) => Ok(true),
        Err(e) if e.code().0 as u32 == 0x80070021 || e.code().0 as i32 == 33 => Ok(false),
        Err(e) => Err(format!("LockFileEx: {e}")),
    }
}

pub(super) fn unlock(file: &File) -> std::io::Result<()> {
    let mut overlapped = OVERLAPPED::default();
    unsafe {
        UnlockFileEx(
            HANDLE(file.as_raw_handle() as isize),
            0,
            u32::MAX,
            u32::MAX,
            &mut overlapped,
        )
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e.to_string()))
    }
}
