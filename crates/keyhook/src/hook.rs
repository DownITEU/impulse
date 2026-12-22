//! The keyboard and mouse on a thread of their own: `WH_KEYBOARD_LL`, `WH_MOUSE_LL` (on when asked) and
//! the message loop that runs them.

use std::{
    cell::{Cell, RefCell},
    io, mem, ptr,
    sync::mpsc,
    thread,
};

use model::mouse::{LBUTTON, MBUTTON, RBUTTON, XBUTTON1, XBUTTON2};
use windows_sys::Win32::{
    Foundation::{LPARAM, LRESULT, WPARAM},
    System::{
        LibraryLoader::GetModuleHandleW,
        SystemInformation::GetTickCount,
        Threading::{
            GetCurrentThread, GetCurrentThreadId, SetThreadInformation, SetThreadPriority, THREAD_POWER_THROTTLING_CURRENT_VERSION,
            THREAD_POWER_THROTTLING_EXECUTION_SPEED, THREAD_POWER_THROTTLING_STATE, THREAD_PRIORITY_TIME_CRITICAL, ThreadPowerThrottling,
        },
    },
    UI::Input::KeyboardAndMouse::{GetAsyncKeyState, GetKeyState, VK_CAPITAL},
    UI::WindowsAndMessaging::{
        CallNextHookEx, GetForegroundWindow, GetMessageW, GetWindowThreadProcessId, HC_ACTION, HHOOK, KBDLLHOOKSTRUCT, MSG, MSLLHOOKSTRUCT,
        PM_NOREMOVE, PeekMessageW, PostThreadMessageW, SetWindowsHookExW, UnhookWindowsHookEx, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_KEYDOWN,
        WM_MOUSEMOVE, WM_QUIT, WM_SYSKEYDOWN, WM_USER,
    },
};

use crate::{lag::Lag, mouse};

type Handler = Box<dyn FnMut(Stroke) -> bool>;

// Asks the hook thread to install (wParam 1) or remove (0) the mouse hook.
const SET_MOUSE: u32 = WM_USER + 1;
// The hook's first late key, its lag in wParam: logged from the loop, never inside the hook.
const LATE: u32 = WM_USER + 2;

/// One key or button change, as the hook saw it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stroke {
    /// A virtual key, or `model::mouse`'s code for a button or a wheel notch.
    pub vk: u8,
    pub down: bool,
    /// Autorepeat of a key whose first down was shown to the handler.
    pub repeat: bool,
    /// A key already down as the hook started (`down` too): held from now on, nothing fires on it.
    pub held: bool,
    /// The keyboard's scan code; 0 for a mouse code.
    pub scan: u16,
}

thread_local! {
    static KEYS: RefCell<Option<Keys>> = const { RefCell::new(None) };
    static LAG: Cell<Lag> = Cell::new(Lag::default());
}

struct HookHandle(HHOOK);

impl Drop for HookHandle {
    fn drop(&mut self) {
        // SAFETY: a live hook handle installed on this thread, unhooked once.
        unsafe { UnhookWindowsHookEx(self.0) };
    }
}

/// Not the tao thread: that one runs WebView2 work, and Windows removes a hook that stalls.
/// Dropping it ends the thread and the hook with it, without waiting for them. Hooks started later see keys first.
/// Windows skips it while this process is in front if the process registered raw keyboard input.
pub struct Hook {
    thread: u32,
}

impl Hook {
    /// `handler(stroke)` runs on the hook thread for every change and every repeat (`repeat`, its answer ignored).
    /// The keys down as it starts come first (`held`), then only at their release. Returning true on a down hides
    /// that key, its repeats and its release from every other app. It must return at once (Windows times it out):
    /// forward to a channel. With `mouse`, the buttons and wheel notches come too, in `mouse`'s codes; see
    /// `set_mouse`.
    pub fn start(mouse: bool, handler: impl FnMut(Stroke) -> bool + Send + 'static) -> io::Result<Self> {
        let (ready, started) = mpsc::sync_channel(1);
        thread::Builder::new().name("keyhook".into()).spawn(move || {
            KEYS.set(Some(Keys { handler: Box::new(handler), state: [State::Up; 256], up: is_up }));
            hurry();
            // SAFETY: plain Win32 calls on this thread; `msg` outlives them.
            let ran = unsafe {
                let mut msg: MSG = mem::zeroed();
                // Creates the queue `Drop` posts to.
                PeekMessageW(&mut msg, ptr::null_mut(), WM_USER, WM_USER, PM_NOREMOVE);
                let raw_keys = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard), GetModuleHandleW(ptr::null()), 0);
                let _keys = (!raw_keys.is_null()).then_some(HookHandle(raw_keys));
                // After the hook and before the loop that runs it: a release from now on reaches it.
                for vk in held_keys() {
                    KEYS.with_borrow_mut(|keys| keys.as_mut().map(|keys| keys.seed(vk)));
                }
                let mut pointer_hook: Option<HookHandle> = None;
                let started = if _keys.is_none() { Err(io::Error::last_os_error()) } else { set_pointer(&mut pointer_hook, mouse) };
                let ok = started.is_ok();
                let _ = ready.send(started.map(|()| GetCurrentThreadId()));
                while ok && GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
                    match msg.message {
                        SET_MOUSE => {
                            let on = msg.wParam != 0;
                            // A mouse hook refused leaves the buttons unseen: their chords do not fire.
                            let _ = set_pointer(&mut pointer_hook, on);
                            if !on {
                                release_buttons();
                            }
                        }
                        LATE => log::warn!("keyhook: a key came {} ms late; every app's keys wait for the hook", msg.wParam),
                        _ => {}
                    }
                }
                ok
            };
            if ran {
                let lag = LAG.get();
                log::log!(if lag.any_late() { log::Level::Warn } else { log::Level::Debug }, "keyhook: {lag}");
            }
        })?;
        let thread = started.recv().map_err(|_| io::Error::other("the hook thread ended"))??;
        Ok(Self { thread })
    }

    /// Installs or removes the mouse hook, on the hook thread and without waiting for it; it runs on every
    /// move, so keep it off unless a binding uses the mouse. A button held when it goes off is released.
    pub fn set_mouse(&self, on: bool) -> io::Result<()> {
        // SAFETY: posts to the hook thread's queue, made before `start` returned.
        if unsafe { PostThreadMessageW(self.thread, SET_MOUSE, usize::from(on), 0) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
}

/// Windows holds every app's keys until the hook answers: its thread must run at once, on a busy or throttled CPU too.
fn hurry() {
    let state = THREAD_POWER_THROTTLING_STATE {
        Version: THREAD_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: THREAD_POWER_THROTTLING_EXECUTION_SPEED,
        StateMask: 0,
    };
    // SAFETY: plain calls on this thread's pseudo-handle; `state` outlives them.
    unsafe {
        let me = GetCurrentThread();
        if SetThreadPriority(me, THREAD_PRIORITY_TIME_CRITICAL) == 0 {
            log::debug!("keyhook: the priority stays: {}", io::Error::last_os_error());
        }
        if SetThreadInformation(me, ThreadPowerThrottling, ptr::from_ref(&state).cast(), mem::size_of_val(&state) as u32) == 0 {
            log::debug!("keyhook: power throttling stays: {}", io::Error::last_os_error());
        }
    }
}

/// Notes how late a key came; the first late one is told to the loop.
fn time(at: u32) {
    // SAFETY: a plain read of the tick count.
    let now = unsafe { GetTickCount() };
    let first = LAG.with(|cell| {
        let mut lag = cell.get();
        let first = lag.note(at, now);
        cell.set(lag);
        first
    });
    if let Some(ms) = first {
        // SAFETY: posts to this thread's own queue.
        unsafe { PostThreadMessageW(GetCurrentThreadId(), LATE, ms as usize, 0) };
    }
}

// The keyboard keys down now, by the sided codes the hook reports.
fn held_keys() -> impl Iterator<Item = u8> {
    let keyboard = (1..=0xFE).filter(|&vk| !model::mouse::is_mouse(vk) && !model::is_generic(vk));
    // SAFETY: a plain query of the system's key state.
    keyboard.filter(|&vk| unsafe { GetAsyncKeyState(i32::from(vk)) } < 0)
}

/// Whether Caps Lock is on, as the system has it; read on a thread that takes no keyboard messages (the hook's).
pub fn caps_lock() -> bool {
    // SAFETY: a plain query of this thread's key state.
    unsafe { GetKeyState(i32::from(VK_CAPITAL)) & 1 != 0 }
}

impl Drop for Hook {
    fn drop(&mut self) {
        // SAFETY: posts to the hook thread's queue, made before `start` returned.
        unsafe { PostThreadMessageW(self.thread, WM_QUIT, 0, 0) };
    }
}

/// The process that owns the foreground window; 0 for none.
pub fn foreground_pid() -> u32 {
    let mut pid = 0;
    // SAFETY: plain Win32 calls; `pid` outlives them.
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut pid) };
    pid
}

/// Idempotent: `hook` holds the mouse hook while it is on.
fn set_pointer(hook: &mut Option<HookHandle>, on: bool) -> io::Result<()> {
    if on == hook.is_some() {
        return Ok(());
    }
    if on {
        // SAFETY: plain Win32 call on the hook thread.
        let made = unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(pointer), GetModuleHandleW(ptr::null()), 0) };
        if made.is_null() {
            return Err(io::Error::last_os_error());
        }
        *hook = Some(HookHandle(made));
    } else {
        *hook = None;
    }
    Ok(())
}

// A button held when the mouse hook goes off would never be seen up.
fn release_buttons() {
    for vk in [LBUTTON, RBUTTON, MBUTTON, XBUTTON1, XBUTTON2] {
        feed(vk, false, 0);
    }
}

unsafe extern "system" fn keyboard(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        // SAFETY: for HC_ACTION, `lparam` points to the event.
        let info = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
        time(info.time);
        let down = matches!(wparam as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
        // Injected input can put anything in `vkCode`.
        if let Ok(vk @ 1..) = u8::try_from(info.vkCode)
            && feed(vk, down, info.scanCode as u16)
        {
            return 1;
        }
    }
    // SAFETY: passes the event on unchanged.
    unsafe { CallNextHookEx(ptr::null_mut(), code, wparam, lparam) }
}

unsafe extern "system" fn pointer(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // Moves are most of the traffic: they leave first.
    if code == HC_ACTION as i32 && wparam as u32 != WM_MOUSEMOVE {
        // SAFETY: for HC_ACTION, `lparam` points to the event.
        let info = unsafe { &*(lparam as *const MSLLHOOKSTRUCT) };
        if let Some((vk, down)) = mouse::input(wparam as u32, info.mouseData) {
            let hide = feed(vk, down, 0);
            if mouse::is_notch(vk) {
                feed(vk, false, 0);
            }
            if hide {
                return 1;
            }
        }
    }
    // SAFETY: passes the event on unchanged.
    unsafe { CallNextHookEx(ptr::null_mut(), code, wparam, lparam) }
}

fn feed(vk: u8, down: bool, scan: u16) -> bool {
    KEYS.with_borrow_mut(|keys| keys.as_mut().is_some_and(|keys| keys.key(vk, down, scan)))
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    Up,
    Shown,
    Hidden,
    /// Down before the hook: its repeats go nowhere, its release comes.
    Held,
}

/// The hook reports autorepeat as more downs: a repeat and the release keep the first down's verdict.
struct Keys {
    handler: Handler,
    state: [State; 256],
    up: fn(u8) -> bool,
}

impl Keys {
    fn key(&mut self, vk: u8, down: bool, scan: u16) -> bool {
        let current = self.state[usize::from(vk)];
        if down && (current == State::Up || stale(self.up, vk, current)) {
            self.release_stale();
        }
        let state = &mut self.state[usize::from(vk)];
        let stroke = |repeat| Stroke { vk, down, repeat, held: false, scan };
        match (down, *state) {
            (true, State::Up) => {
                let hide = (self.handler)(stroke(false));
                *state = if hide { State::Hidden } else { State::Shown };
                hide
            }
            (true, shown @ (State::Shown | State::Hidden)) => {
                (self.handler)(stroke(true));
                shown == State::Hidden
            }
            (true, State::Held) | (false, State::Up) => false,
            (false, was) => {
                *state = State::Up;
                (self.handler)(stroke(false));
                // The system never saw its down.
                was == State::Hidden
            }
        }
    }

    fn seed(&mut self, vk: u8) {
        self.state[usize::from(vk)] = State::Held;
        (self.handler)(Stroke { vk, down: true, repeat: false, held: true, scan: 0 });
    }

    /// A key let go where the hook does not see (the lock screen, a UAC prompt) would stay held. Only the
    /// shown ones: a hidden down never reached the system's state.
    fn release_stale(&mut self) {
        for vk in 1..=u8::MAX {
            let state = &mut self.state[usize::from(vk)];
            if stale(self.up, vk, *state) {
                *state = State::Up;
                (self.handler)(Stroke { vk, down: false, repeat: false, held: false, scan: 0 });
            }
        }
    }
}

/// Down as far as the hook knows, yet up for the system.
fn stale(up: fn(u8) -> bool, vk: u8, state: State) -> bool {
    matches!(state, State::Shown | State::Held) && !model::mouse::is_mouse(vk) && up(vk)
}

fn is_up(vk: u8) -> bool {
    // SAFETY: a plain query of the system's key state.
    (unsafe { GetAsyncKeyState(i32::from(vk)) }) >= 0
}

#[cfg(test)]
mod tests {
    use std::{
        sync::{Arc, Mutex},
        time::Duration,
    };

    use super::*;

    #[test]
    fn a_hidden_key_hides_its_repeats_and_release_and_stray_releases_are_dropped() {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = seen.clone();
        let handler = move |stroke: Stroke| {
            log.lock().unwrap().push((stroke.vk, stroke.down, stroke.repeat));
            stroke.vk == 0x70
        };
        let mut keys = Keys { handler: Box::new(handler), state: [State::Up; 256], up: |_| false };
        let verdicts: Vec<bool> = [(0x41, false), (0x70, true), (0x70, true), (0x70, false), (0x41, true), (0x41, true)]
            .into_iter()
            .map(|(vk, down)| keys.key(vk, down, 0))
            .collect();
        assert_eq!(verdicts, [false, true, true, true, false, false]);
        let strokes = [(0x70, true, false), (0x70, true, true), (0x70, false, false), (0x41, true, false), (0x41, true, true)];
        assert_eq!(*seen.lock().unwrap(), strokes);
    }

    // Each stroke's key, down and held.
    type Log = Arc<Mutex<Vec<(u8, bool, bool)>>>;

    fn logged(up: fn(u8) -> bool) -> (Keys, Log) {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = seen.clone();
        let handler = move |stroke: Stroke| {
            log.lock().unwrap().push((stroke.vk, stroke.down, stroke.held));
            false
        };
        (Keys { handler: Box::new(handler), state: [State::Up; 256], up }, seen)
    }

    #[test]
    fn a_key_held_before_the_hook_comes_as_held_then_only_at_its_release() {
        let (mut keys, seen) = logged(|_| false);
        keys.seed(0x41);
        assert_eq!([keys.key(0x41, true, 0), keys.key(0x41, false, 0)], [false, false]);
        assert_eq!(*seen.lock().unwrap(), [(0x41, true, true), (0x41, false, false)]);
    }

    #[test]
    fn a_shown_key_the_system_has_up_is_released_at_the_next_press() {
        // Nobody holds F23 or F24 while the tests run.
        let (mut keys, seen) = logged(is_up);
        keys.key(0x86, true, 0);
        keys.key(0x87, true, 0);
        assert_eq!(*seen.lock().unwrap(), [(0x86, true, false), (0x86, false, false), (0x87, true, false)]);
    }

    #[test]
    fn a_stale_shown_key_pressed_first_reconciles_instead_of_repeating() {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = seen.clone();
        let mut keys = Keys {
            handler: Box::new(move |s: Stroke| {
                log.lock().unwrap().push((s.vk, s.down, s.repeat));
                false
            }),
            state: [State::Up; 256],
            up: |vk| vk == 0x86,
        };
        keys.key(0x86, true, 0);
        // Same key pressed again while system sees it up (release happened on lock screen).
        keys.key(0x86, true, 0);
        assert_eq!(*seen.lock().unwrap(), [(0x86, true, false), (0x86, false, false), (0x86, true, false)]);
    }

    #[test]
    fn a_dropped_hook_ends_its_thread() {
        // The thread owns the handler, so its end closes the channel.
        let (held, ended) = mpsc::channel::<()>();
        let hook = Hook::start(false, move |_| {
            let _held = &held;
            false
        })
        .unwrap();
        for on in [true, true, false, false] {
            hook.set_mouse(on).unwrap();
        }
        drop(hook);
        assert_eq!(ended.recv_timeout(Duration::from_secs(5)), Err(mpsc::RecvTimeoutError::Disconnected));
    }

    /// Injects F24 and a wheel notch up; the hook hides the press and the notch, and the lone F24 release
    /// reaches nothing bound to it. Run with `cargo test -p keyhook -- --ignored`.
    #[test]
    #[ignore = "injects input"]
    fn the_hook_sees_injected_keys_and_notches() {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
            INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYEVENTF_KEYUP, MOUSEEVENTF_WHEEL, MOUSEINPUT, SendInput, VK_F24,
        };

        const OURS: [u8; 2] = [VK_F24 as u8, 0x0A];
        let (tx, seen) = mpsc::channel();
        let hook = Hook::start(true, move |Stroke { vk, down, .. }| {
            let ours = OURS.contains(&vk);
            if ours {
                let _ = tx.send((vk, down));
            }
            ours
        })
        .unwrap();
        let key = |flags| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VK_F24, wScan: 0, dwFlags: flags, time: 0, dwExtraInfo: 0 } },
        };
        let notch = MOUSEINPUT { dx: 0, dy: 0, mouseData: 120, dwFlags: MOUSEEVENTF_WHEEL, time: 0, dwExtraInfo: 0 };
        let inputs = [key(0), key(KEYEVENTF_KEYUP), INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: notch } }];
        // SAFETY: a valid array of `INPUT`.
        assert_eq!(unsafe { SendInput(3, inputs.as_ptr(), mem::size_of::<INPUT>() as i32) }, 3);
        let seen: Vec<_> = (0..4).map_while(|_| seen.recv_timeout(Duration::from_secs(2)).ok()).collect();
        assert_eq!(seen, [(OURS[0], true), (OURS[0], false), (OURS[1], true), (OURS[1], false)]);
        drop(hook);
    }
}
