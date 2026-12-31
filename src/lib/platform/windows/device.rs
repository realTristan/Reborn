use std::ffi::c_void;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows_sys::Win32::System::IO::DeviceIoControl;

// Asking a device about itself doesn't need any access to its data. This
// is why the program doesn't have to be started as an administrator
const NO_ACCESS: u32 = 0;

// A disk or network card
pub struct Device {
    handle: HANDLE,
}

impl Device {
    // Open a device with a path such as \\.\C:
    pub fn open(path: &str) -> Option<Self> {
        let path: Vec<u16> = path.encode_utf16().chain([0]).collect();

        // SAFETY: the path ends with a zero and lives until the function returns
        let handle: HANDLE = unsafe {
            CreateFileW(
                path.as_ptr(),
                NO_ACCESS,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                null(),
                OPEN_EXISTING,
                0,
                null_mut(),
            )
        };

        if handle == INVALID_HANDLE_VALUE {
            return None;
        }
        return Some(Self { handle });
    }

    // Ask the device a question, and return the bytes of the answer
    pub fn ask<T>(&self, code: u32, question: &T, max_length: usize) -> Option<Vec<u8>> {
        let mut answer: Vec<u8> = vec![0; max_length];
        let mut length: u32 = 0;

        // SAFETY: the pointers are valid for the lengths that are next to them
        let success: i32 = unsafe {
            DeviceIoControl(
                self.handle,
                code,
                (question as *const T).cast::<c_void>(),
                size_of::<T>() as u32,
                answer.as_mut_ptr().cast::<c_void>(),
                max_length as u32,
                &mut length,
                null_mut(),
            )
        };

        if success == 0 {
            return None;
        }
        answer.truncate(length as usize);
        return Some(answer);
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        // SAFETY: the handle was opened by this struct, and it's only closed here
        unsafe {
            CloseHandle(self.handle);
        }
    }
}
