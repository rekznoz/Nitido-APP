//! COM set-up for the current thread, undone when the guard is dropped.
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};

pub struct Com(bool);

impl Com {
    pub fn start() -> Self {
        // SAFETY: balanced by CoUninitialize only when this call succeeded.
        Self(unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok())
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: matches the successful initialization on this thread.
            unsafe { CoUninitialize() };
        }
    }
}
