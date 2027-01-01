use std::path::PathBuf;
use std::sync::Arc;

#[cfg(windows)]
mod windows_impl {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::thread::JoinHandle;

    use windows_sys::Win32::Foundation::{
        CloseHandle, GetLastError, ERROR_IO_PENDING, HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0,
    };
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, ReadDirectoryChangesW, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OVERLAPPED,
        FILE_LIST_DIRECTORY, FILE_NOTIFY_CHANGE_DIR_NAME, FILE_NOTIFY_CHANGE_FILE_NAME,
        FILE_NOTIFY_CHANGE_LAST_WRITE, FILE_NOTIFY_CHANGE_SIZE, FILE_SHARE_DELETE, FILE_SHARE_READ,
        FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    use windows_sys::Win32::System::Threading::{
        CreateEventW, SetEvent, WaitForMultipleObjects, INFINITE,
    };
    use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};

    pub struct Inner {
        stop_event: usize,
        threads: Vec<JoinHandle<()>>,
    }

    impl Drop for Inner {
        fn drop(&mut self) {
            unsafe {
                SetEvent(self.stop_event as HANDLE);
            }
            for thread in self.threads.drain(..) {
                let _ = thread.join();
            }
            unsafe {
                CloseHandle(self.stop_event as HANDLE);
            }
        }
    }

    pub fn start(paths: &[PathBuf], on_change: Arc<dyn Fn() + Send + Sync>) -> Option<Inner> {
        unsafe {
            let stop_event = CreateEventW(std::ptr::null(), 1, 0, std::ptr::null());
            if stop_event.is_null() {
                return None;
            }
            let mut threads = Vec::new();
            for path in paths {
                let Some((dir_handle, io_event)) = open_directory(path) else {
                    continue;
                };
                let callback = Arc::clone(&on_change);
                let stop = stop_event as usize;
                let dir = dir_handle as usize;
                let io = io_event as usize;
                let spawned = std::thread::Builder::new()
                    .name("comfy-dir-watch".to_owned())
                    .spawn(move || {
                        watch_thread(dir as HANDLE, io as HANDLE, stop as HANDLE, callback);
                    });
                match spawned {
                    Ok(handle) => threads.push(handle),
                    Err(_) => {
                        CloseHandle(dir_handle);
                        CloseHandle(io_event);
                    }
                }
            }
            if threads.is_empty() {
                CloseHandle(stop_event);
                return None;
            }
            Some(Inner {
                stop_event: stop_event as usize,
                threads,
            })
        }
    }

    unsafe fn open_directory(path: &Path) -> Option<(HANDLE, HANDLE)> {
        let wide: Vec<u16> = path
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let dir = CreateFileW(
            wide.as_ptr(),
            FILE_LIST_DIRECTORY,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            std::ptr::null(),
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OVERLAPPED,
            std::ptr::null_mut(),
        );
        if dir == INVALID_HANDLE_VALUE || dir.is_null() {
            return None;
        }
        let io_event = CreateEventW(std::ptr::null(), 0, 0, std::ptr::null());
        if io_event.is_null() {
            CloseHandle(dir);
            return None;
        }
        Some((dir, io_event))
    }

    unsafe fn watch_thread(
        dir: HANDLE,
        io_event: HANDLE,
        stop_event: HANDLE,
        callback: Arc<dyn Fn() + Send + Sync>,
    ) {
        let mut buffer = [0u32; 2048];
        let filter = FILE_NOTIFY_CHANGE_FILE_NAME
            | FILE_NOTIFY_CHANGE_DIR_NAME
            | FILE_NOTIFY_CHANGE_SIZE
            | FILE_NOTIFY_CHANGE_LAST_WRITE;
        loop {
            let mut overlapped: OVERLAPPED = std::mem::zeroed();
            overlapped.hEvent = io_event;
            let ok = ReadDirectoryChangesW(
                dir,
                buffer.as_mut_ptr() as *mut c_void,
                (buffer.len() * 4) as u32,
                1,
                filter,
                std::ptr::null_mut(),
                &mut overlapped,
                None,
            );
            if ok == 0 && GetLastError() != ERROR_IO_PENDING {
                break;
            }
            let handles = [stop_event, io_event];
            let wait = WaitForMultipleObjects(2, handles.as_ptr(), 0, INFINITE);
            if wait == WAIT_OBJECT_0 {
                CancelIoEx(dir, &overlapped);
                let mut bytes = 0u32;
                GetOverlappedResult(dir, &overlapped, &mut bytes, 1);
                break;
            } else if wait == WAIT_OBJECT_0 + 1 {
                let mut bytes = 0u32;
                if GetOverlappedResult(dir, &overlapped, &mut bytes, 0) == 0 {
                    break;
                }
                callback();
            } else {
                break;
            }
        }
        CloseHandle(io_event);
        CloseHandle(dir);
    }
}

pub struct DirectoryWatcher {
    #[cfg(windows)]
    _inner: windows_impl::Inner,
}

pub fn watch_directories<F>(paths: &[PathBuf], on_change: F) -> Option<DirectoryWatcher>
where
    F: Fn() + Send + Sync + 'static,
{
    #[cfg(windows)]
    {
        let inner = windows_impl::start(paths, Arc::new(on_change))?;
        Some(DirectoryWatcher { _inner: inner })
    }
    #[cfg(not(windows))]
    {
        let _ = (paths, on_change);
        None
    }
}
