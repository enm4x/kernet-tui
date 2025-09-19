use windows::core::PCWSTR;
use std::{ffi::OsStr, os::windows::ffi::OsStrExt, ptr};
use windows::Win32::{
    Foundation::{CloseHandle, HANDLE},
    System::Memory::{
        MapViewOfFile, OpenFileMappingW, UnmapViewOfFile,
        FILE_MAP_READ, MEMORY_MAPPED_VIEW_ADDRESS,
    },
};

use crate::{shared::stats_data::WorkingLoopData, tui::logger::UiLogs};

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

pub struct SharedMemoryReader {
    pub mapping: HANDLE,
    pub view: MEMORY_MAPPED_VIEW_ADDRESS,
}

impl Drop for SharedMemoryReader {
    fn drop(&mut self) {
        unsafe {
            if self.view.Value != ptr::null_mut() {
                let _ = UnmapViewOfFile(self.view);
            }
            if self.mapping != HANDLE(std::ptr::null_mut()) {
                let _ = CloseHandle(self.mapping);
            }
        }
    }
}

pub fn open_shared_memory(name: &str, logs: &mut UiLogs) -> windows::core::Result<SharedMemoryReader> {
    logs.push(format!("[DEBUG] Attempting to open shared memory: {}", name));
    let wide_name = to_wide(name);

    // Open the existing mapping
    let mapping: HANDLE = unsafe { OpenFileMappingW(FILE_MAP_READ.0, false.into(), PCWSTR(wide_name.as_ptr())).unwrap() };
    if mapping == HANDLE(std::ptr::null_mut()) {
        let err = windows::core::Error::from_thread();
        logs.push(format!("[ERROR] OpenFileMappingW failed: {:?}", err));
        return Err(windows::core::Error::from_thread());
    }

    logs.push(format!("[DEBUG] OpenFileMappingW succeeded, HANDLE={:?}", mapping));
    // Map a read-only view
    let view = unsafe {
        MapViewOfFile(
            mapping,
            FILE_MAP_READ,
            0,
            0,
            std::mem::size_of::<WorkingLoopData>(),
        )
    };

    if view.Value.is_null() {
        let err = windows::core::Error::from_thread();
        logs.push(format!("[ERROR] MapViewOfFile failed: {:?}", err));
        unsafe { CloseHandle(mapping) };
        return Err(windows::core::Error::from_thread());
    }

    logs.push(format!("[DEBUG] MapViewOfFile succeeded, address={:?}", view.Value));
    Ok(SharedMemoryReader { mapping, view })
}

impl SharedMemoryReader {
    pub fn as_ptr(&self) -> *const WorkingLoopData {
        self.view.Value as *const WorkingLoopData
    }
}