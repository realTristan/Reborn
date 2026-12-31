use crate::lib::detection::input::{Device, KeyStates, Press};
use std::cell::RefCell;
use std::ptr::null_mut;
use std::sync::mpsc::{self, Sender, SyncSender};
use std::thread::JoinHandle;
use std::time::Instant;
use windows_sys::Win32::Foundation::{GetLastError, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, HC_ACTION, HHOOK, HOOKPROC, KBDLLHOOKSTRUCT, LLKHF_INJECTED,
    LLKHF_LOWER_IL_INJECTED, LLMHF_INJECTED, LLMHF_LOWER_IL_INJECTED, MSG, MSLLHOOKSTRUCT,
    PM_NOREMOVE, PeekMessageW, PostThreadMessageW, SetWindowsHookExW, UnhookWindowsHookEx,
    WH_KEYBOARD_LL, WH_MOUSE_LL, WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MBUTTONDOWN, WM_MBUTTONUP, WM_QUIT, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SYSKEYDOWN,
    WM_SYSKEYUP, WM_XBUTTONDOWN, WM_XBUTTONUP,
};

// Programs type text with this key, such as the emoji panel. Games ignore it
const TEXT_KEY: u32 = 0xe7;

const LEFT_BUTTON: u8 = 0;
const RIGHT_BUTTON: u8 = 1;
const MIDDLE_BUTTON: u8 = 2;
const FIRST_SIDE_BUTTON: u8 = 3;

thread_local! {
    // Windows calls the hooks on the thread that installed them
    static STATE: RefCell<Option<HookState>> = const { RefCell::new(None) };
}

// What the hooks need to know. The key codes are only
// used to look up which keys are held down right now
struct HookState {
    started: Instant,
    presses: SyncSender<Press>,
    buttons: KeyStates,
    keys: KeyStates,
}

impl HookState {
    fn new(presses: SyncSender<Press>) -> Self {
        return Self {
            started: Instant::now(),
            presses,
            buttons: KeyStates::new(),
            keys: KeyStates::new(),
        };
    }

    // Send the press to the anti-cheat thread, which does all of the checks. If
    // that thread is too slow the press is skipped, so that the input never lags
    fn handle(&mut self, device: Device, code: u8, is_pressed: bool, injected: bool) {
        let states: &mut KeyStates = match device {
            Device::Mouse => &mut self.buttons,
            Device::Keyboard => &mut self.keys,
        };

        if !is_pressed {
            states.release(code);
            return;
        }

        if let Some(slot) = states.press(code) {
            let time = self.started.elapsed();
            let _ = self.presses.try_send(Press {
                device,
                slot,
                time,
                injected,
            });
        }
    }
}

// Watches the mouse and keyboard until it's dropped. Windows ends
// the hooks by itself if the program closes in any other way
pub struct InputMonitor {
    thread_id: u32,
    handle: Option<JoinHandle<()>>,
}

impl InputMonitor {
    pub fn start(presses: SyncSender<Press>) -> Result<Self, String> {
        let (ready_sender, ready) = mpsc::channel();
        let handle = std::thread::spawn(move || run_hooks(presses, &ready_sender));

        // Wait until the hooks are installed
        let thread_id: u32 = ready
            .recv()
            .map_err(|_| "The input thread stopped".to_string())??;

        return Ok(Self {
            thread_id,
            handle: Some(handle),
        });
    }
}

impl Drop for InputMonitor {
    fn drop(&mut self) {
        // SAFETY: this only sends a message to our own thread
        unsafe {
            PostThreadMessageW(self.thread_id, WM_QUIT, 0, 0);
        }

        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

// An installed hook, which is removed when it's dropped
struct Hook {
    handle: HHOOK,
}

impl Hook {
    fn install(kind: i32, function: HOOKPROC) -> Result<Self, String> {
        // SAFETY: the function has the right type for the kind of hook. Low
        // level hooks run inside of this program and not in other ones
        let handle: HHOOK = unsafe { SetWindowsHookExW(kind, function, null_mut(), 0) };

        if handle.is_null() {
            // SAFETY: this only reads the last error of the thread
            let error: u32 = unsafe { GetLastError() };
            return Err(format!("Windows error {error}"));
        }
        return Ok(Self { handle });
    }
}

impl Drop for Hook {
    fn drop(&mut self) {
        // SAFETY: the hook was installed by this struct, and it's only removed here
        unsafe {
            UnhookWindowsHookEx(self.handle);
        }
    }
}

// Install the hooks, then wait until the monitor is dropped. The
// thread does nothing else, so Windows never has to wait for it
fn run_hooks(presses: SyncSender<Press>, ready: &Sender<Result<u32, String>>) {
    STATE.set(Some(HookState::new(presses)));
    create_message_queue();

    let mouse = Hook::install(WH_MOUSE_LL, Some(mouse_hook));
    let keyboard = Hook::install(WH_KEYBOARD_LL, Some(keyboard_hook));

    if let Some(error) = [&mouse, &keyboard]
        .into_iter()
        .find_map(|hook| hook.as_ref().err())
    {
        let _ = ready.send(Err(error.clone()));
        return;
    }

    // SAFETY: this only returns a number
    let thread_id: u32 = unsafe { GetCurrentThreadId() };
    let _ = ready.send(Ok(thread_id));
    wait_until_quit();
}

// The thread can't receive the message to stop without a queue
fn create_message_queue() {
    let mut message = MSG::default();

    // SAFETY: the message is valid until the function returns
    unsafe {
        PeekMessageW(&mut message, null_mut(), 0, 0, PM_NOREMOVE);
    }
}

// Windows calls the hooks while this is waiting
fn wait_until_quit() {
    let mut message = MSG::default();

    // SAFETY: the message is valid until the function returns. It
    // returns 0 for WM_QUIT and -1 for an error
    while unsafe { GetMessageW(&mut message, null_mut(), 0, 0) } > 0 {}
}

fn handle(device: Device, code: u8, is_pressed: bool, injected: bool) {
    STATE.with_borrow_mut(|state| {
        if let Some(state) = state {
            state.handle(device, code, is_pressed, injected);
        }
    });
}

unsafe extern "system" fn mouse_hook(code: i32, message: WPARAM, data: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        // SAFETY: Windows passes a pointer to this struct to every mouse hook
        let info: &MSLLHOOKSTRUCT = unsafe { &*(data as *const MSLLHOOKSTRUCT) };
        let injected: bool = info.flags & (LLMHF_INJECTED | LLMHF_LOWER_IL_INJECTED) != 0;

        if let Some((button, is_pressed)) = get_button(message as u32, info.mouseData) {
            handle(Device::Mouse, button, is_pressed, injected);
        }
    }

    // SAFETY: these are the values that Windows passed to this hook
    return unsafe { CallNextHookEx(null_mut(), code, message, data) };
}

unsafe extern "system" fn keyboard_hook(code: i32, message: WPARAM, data: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        // SAFETY: Windows passes a pointer to this struct to every keyboard hook
        let info: &KBDLLHOOKSTRUCT = unsafe { &*(data as *const KBDLLHOOKSTRUCT) };
        let injected: bool = info.flags & (LLKHF_INJECTED | LLKHF_LOWER_IL_INJECTED) != 0;

        if let Some(is_pressed) = is_key_press(message as u32)
            && info.vkCode != TEXT_KEY
            && let Ok(key) = u8::try_from(info.vkCode)
        {
            handle(Device::Keyboard, key, is_pressed, injected);
        }
    }

    // SAFETY: these are the values that Windows passed to this hook
    return unsafe { CallNextHookEx(null_mut(), code, message, data) };
}

// Get the button, and whether it was pressed or released.
// Moving and scrolling the mouse is ignored
fn get_button(message: u32, mouse_data: u32) -> Option<(u8, bool)> {
    return match message {
        WM_LBUTTONDOWN => Some((LEFT_BUTTON, true)),
        WM_LBUTTONUP => Some((LEFT_BUTTON, false)),
        WM_RBUTTONDOWN => Some((RIGHT_BUTTON, true)),
        WM_RBUTTONUP => Some((RIGHT_BUTTON, false)),
        WM_MBUTTONDOWN => Some((MIDDLE_BUTTON, true)),
        WM_MBUTTONUP => Some((MIDDLE_BUTTON, false)),
        WM_XBUTTONDOWN => Some((get_side_button(mouse_data), true)),
        WM_XBUTTONUP => Some((get_side_button(mouse_data), false)),
        _ => None,
    };
}

// The number of the side button is in the upper half of the data
fn get_side_button(mouse_data: u32) -> u8 {
    let number: u8 = (mouse_data >> 16) as u8;
    return FIRST_SIDE_BUTTON.wrapping_add(number);
}

fn is_key_press(message: u32) -> Option<bool> {
    return match message {
        WM_KEYDOWN | WM_SYSKEYDOWN => Some(true),
        WM_KEYUP | WM_SYSKEYUP => Some(false),
        _ => None,
    };
}
