//! Global shortcuts registered with `RegisterHotKey`. Windows only tells the program when one of
//! the registered combinations is pressed; nothing else that is typed reaches it.
use std::sync::mpsc;

use serde::{Deserialize, Serialize};
use windows_sys::Win32::Foundation::CloseHandle;
use windows_sys::Win32::System::Threading::{
    GetCurrentThreadId, OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, SendInput, UnregisterHotKey, INPUT, INPUT_KEYBOARD, KEYEVENTF_EXTENDEDKEY,
    KEYEVENTF_KEYUP, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetMessageW, GetWindowThreadProcessId, PeekMessageW, PostThreadMessageW,
    SetTimer, MSG, PM_NOREMOVE, WM_APP, WM_HOTKEY, WM_TIMER,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Action {
    VolumeUp,
    VolumeDown,
    Mute,
    PlayPause,
    Next,
    Previous,
    Stop,
    Launcher,
    /// An application id from the launcher's list.
    OpenApp(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    pub keys: String,
    pub action: Action,
}

/// `Ctrl+Alt+K` to modifier flags and virtual key. A modifier is required except for function keys.
pub fn parse(keys: &str) -> Option<(u32, u32)> {
    let mut modifiers = 0;
    let mut key = None;
    for part in keys.split('+') {
        let part = part.trim().to_ascii_uppercase();
        match part.as_str() {
            "CTRL" => modifiers |= MOD_CONTROL,
            "ALT" => modifiers |= MOD_ALT,
            "SHIFT" => modifiers |= MOD_SHIFT,
            "WIN" => modifiers |= MOD_WIN,
            _ if key.is_some() => return None,
            _ => key = Some(virtual_key(&part)?),
        }
    }
    let key = key?;
    // F1..F11 can stand alone; F12 is reserved by Windows for debuggers.
    let function = (0x70..0x7B).contains(&key);
    // Shift alone would swallow ordinary typing.
    let strong = modifiers & (MOD_CONTROL | MOD_ALT | MOD_WIN) != 0;
    (function || strong).then_some((modifiers, key))
}

fn virtual_key(name: &str) -> Option<u32> {
    let mut characters = name.chars();
    let first = characters.next()?;
    if characters.next().is_none() && first.is_ascii_alphanumeric() {
        return Some(u32::from(first));
    }
    if let Some(number) = name.strip_prefix('F').and_then(|n| n.parse::<u32>().ok()) {
        return (1..=12).contains(&number).then_some(0x6F + number);
    }
    Some(match name {
        "SPACE" => 0x20,
        "PAGEUP" => 0x21,
        "PAGEDOWN" => 0x22,
        "END" => 0x23,
        "HOME" => 0x24,
        "LEFT" => 0x25,
        "UP" => 0x26,
        "RIGHT" => 0x27,
        "DOWN" => 0x28,
        "INSERT" => 0x2D,
        "DELETE" => 0x2E,
        _ => return None,
    })
}

/// Presses and releases the multimedia key for an action.
pub fn send_media(action: &Action) {
    let key: u16 = match action {
        Action::Mute => 0xAD,
        Action::VolumeDown => 0xAE,
        Action::VolumeUp => 0xAF,
        Action::Next => 0xB0,
        Action::Previous => 0xB1,
        Action::Stop => 0xB2,
        Action::PlayPause => 0xB3,
        Action::Launcher | Action::OpenApp(_) => return,
    };
    // SAFETY: plain data, fully set below.
    let mut inputs: [INPUT; 2] = unsafe { std::mem::zeroed() };
    for (input, flags) in inputs.iter_mut().zip([0, KEYEVENTF_KEYUP]) {
        input.r#type = INPUT_KEYBOARD;
        input.Anonymous.ki.wVk = key;
        input.Anonymous.ki.dwFlags = flags | KEYEVENTF_EXTENDEDKEY;
    }
    // SAFETY: two initialized structures with their size.
    unsafe { SendInput(2, inputs.as_ptr(), std::mem::size_of::<INPUT>() as i32) };
}

/// Executable name, lower case, of the window in front.
fn foreground() -> Option<String> {
    // SAFETY: the handles and buffers are used as documented; the process handle is closed.
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(GetForegroundWindow(), &mut pid);
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        let mut buffer = [0u16; 520];
        let mut length = buffer.len() as u32;
        let ok = QueryFullProcessImageNameW(process, 0, buffer.as_mut_ptr(), &mut length);
        CloseHandle(process);
        (ok != 0).then(|| {
            let path = String::from_utf16_lossy(&buffer[..length as usize]);
            path.rsplit('\\').next().unwrap_or("").to_lowercase()
        })
    }
}

struct Set {
    bindings: Vec<Binding>,
    excluded: Vec<String>,
    /// Receives the shortcuts another program already owns.
    reply: mpsc::Sender<Vec<String>>,
}

/// The thread that owns the registered shortcuts.
pub struct Listener {
    thread: u32,
    sets: mpsc::Sender<Set>,
}

fn register(bindings: &[Binding]) -> Vec<String> {
    let mut failed = Vec::new();
    for (id, binding) in bindings.iter().enumerate() {
        let done = parse(&binding.keys).is_some_and(|(modifiers, key)| {
            // SAFETY: a thread hotkey; no window is involved.
            unsafe {
                RegisterHotKey(
                    std::ptr::null_mut(),
                    id as i32 + 1,
                    modifiers | MOD_NOREPEAT,
                    key,
                ) != 0
            }
        });
        if !done {
            failed.push(binding.keys.clone());
        }
    }
    failed
}

fn unregister(count: usize) {
    for id in 1..=count {
        // SAFETY: ids registered by this thread; unknown ones are ignored by Windows.
        unsafe { UnregisterHotKey(std::ptr::null_mut(), id as i32) };
    }
}

fn serve(sets: &mpsc::Receiver<Set>, on_press: &dyn Fn(&Action)) {
    let mut bindings: Vec<Binding> = Vec::new();
    let mut excluded: Vec<String> = Vec::new();
    let mut active = false;
    // SAFETY: MSG is plain data.
    let mut message: MSG = unsafe { std::mem::zeroed() };
    // SAFETY: a thread timer, used to notice when an excluded program comes to the front.
    unsafe { SetTimer(std::ptr::null_mut(), 0, 500, None) };
    // SAFETY: standard message loop of this thread.
    while unsafe { GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) } > 0 {
        match message.message {
            WM_APP => {
                while let Ok(set) = sets.try_recv() {
                    unregister(bindings.len());
                    bindings = set.bindings;
                    excluded = set.excluded;
                    // Registered now even if an excluded program is in front, to report conflicts.
                    let failed = register(&bindings);
                    active = true;
                    let _ = set.reply.send(failed);
                }
            }
            WM_TIMER if !bindings.is_empty() => {
                let wanted = excluded.is_empty()
                    || foreground().is_none_or(|name| !excluded.contains(&name));
                if wanted != active {
                    if wanted {
                        register(&bindings);
                    } else {
                        unregister(bindings.len());
                    }
                    active = wanted;
                }
            }
            WM_HOTKEY => {
                if let Some(binding) = bindings.get(message.wParam.wrapping_sub(1)) {
                    on_press(&binding.action);
                }
            }
            _ => {}
        }
    }
}

impl Listener {
    pub fn start(on_press: impl Fn(&Action) + Send + 'static) -> Listener {
        let (sets, receiver) = mpsc::channel();
        let (ready, started) = mpsc::channel();
        std::thread::spawn(move || {
            // SAFETY: creates this thread's message queue before others post to it.
            unsafe {
                let mut message: MSG = std::mem::zeroed();
                PeekMessageW(&mut message, std::ptr::null_mut(), 0, 0, PM_NOREMOVE);
                let _ = ready.send(GetCurrentThreadId());
            }
            serve(&receiver, &on_press);
        });
        Listener {
            thread: started.recv().unwrap_or(0),
            sets,
        }
    }

    /// Replaces every shortcut. Returns those that could not be registered.
    pub fn set(&self, bindings: Vec<Binding>, excluded: Vec<String>) -> Vec<String> {
        let (reply, answer) = mpsc::channel();
        let excluded = excluded.iter().map(|e| e.to_lowercase()).collect();
        let sent = self.sets.send(Set {
            bindings,
            excluded,
            reply,
        });
        // SAFETY: posting a message to the listener thread.
        if sent.is_err() || unsafe { PostThreadMessageW(self.thread, WM_APP, 0, 0) } == 0 {
            return Vec::new();
        }
        answer
            .recv_timeout(std::time::Duration::from_secs(2))
            .unwrap_or_default()
    }
}
