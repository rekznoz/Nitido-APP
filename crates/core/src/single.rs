//! One running copy per session: a second start asks the first to show itself and exits.
use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
use windows_sys::Win32::System::Threading::{
    CreateEventW, SetEvent, WaitForSingleObject, INFINITE,
};

/// `false` when another copy is already running (it is signalled). Otherwise `on_signal` runs every
/// time a later copy starts.
pub fn claim(name: &str, on_signal: impl Fn() + Send + 'static) -> bool {
    let wide: Vec<u16> = format!("Local\\{name}").encode_utf16().chain([0]).collect();
    // SAFETY: NUL-terminated name. The handle lives as long as the process.
    let event = unsafe { CreateEventW(std::ptr::null(), 0, 0, wide.as_ptr()) };
    if event.is_null() {
        return true;
    }
    // SAFETY: read right after the call that sets it.
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        // SAFETY: a valid event handle.
        unsafe { SetEvent(event) };
        return false;
    }
    let handle = event as usize;
    std::thread::spawn(move || loop {
        // SAFETY: the event is never closed.
        if unsafe { WaitForSingleObject(handle as _, INFINITE) } != 0 {
            return;
        }
        on_signal();
    });
    true
}
