use crossbeam_channel::Sender;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::thread;

#[cfg(windows)]
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
#[cfg(windows)]
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_F24,
    VK_LWIN, VK_RWIN, VK_SPACE,
};
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, SetWindowsHookExW, TranslateMessage,
    UnhookWindowsHookEx, HHOOK, KBDLLHOOKSTRUCT, MSG, WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP,
    WM_SYSKEYDOWN, WM_SYSKEYUP,
};

#[derive(Debug, Clone, Copy)]
pub enum HotkeyEvent {
    Toggle,
}

static TOGGLE_SENDER: OnceLock<Sender<HotkeyEvent>> = OnceLock::new();
static LWIN_DOWN: AtomicBool = AtomicBool::new(false);
static RWIN_DOWN: AtomicBool = AtomicBool::new(false);
static WIN_COMBO_USED: AtomicBool = AtomicBool::new(false);

/// Starts a background thread with a low-level Windows keyboard hook (`WH_KEYBOARD_LL`)
/// that intercepts `Win+Space`, prevents Windows from switching the input language,
/// and sends `HotkeyEvent::Toggle` over the provided channel.
pub fn start_hotkey_listener(tx: Sender<HotkeyEvent>) {
    let _ = TOGGLE_SENDER.set(tx);

    #[cfg(windows)]
    thread::spawn(|| unsafe {
        let hook: HHOOK = match SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), None, 0) {
            Ok(h) => h,
            Err(_) => return,
        };

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        let _ = UnhookWindowsHookEx(hook);
    });
}

#[cfg(windows)]
unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let kb = *(lparam.0 as *const KBDLLHOOKSTRUCT);
        let msg = wparam.0 as u32;
        let is_down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
        let is_up = msg == WM_KEYUP || msg == WM_SYSKEYUP;
        let vk = VIRTUAL_KEY(kb.vkCode as u16);

        if vk == VK_LWIN {
            if is_down {
                LWIN_DOWN.store(true, Ordering::SeqCst);
            } else if is_up {
                LWIN_DOWN.store(false, Ordering::SeqCst);
                if WIN_COMBO_USED.swap(false, Ordering::SeqCst) {
                    // Send a harmless unassigned key (VK_F24) before Win release
                    // so Windows does not pop open the Start menu.
                    tap_dummy_key();
                }
            }
        } else if vk == VK_RWIN {
            if is_down {
                RWIN_DOWN.store(true, Ordering::SeqCst);
            } else if is_up {
                RWIN_DOWN.store(false, Ordering::SeqCst);
                if WIN_COMBO_USED.swap(false, Ordering::SeqCst) {
                    tap_dummy_key();
                }
            }
        } else if vk == VK_SPACE {
            let win_down = LWIN_DOWN.load(Ordering::SeqCst) || RWIN_DOWN.load(Ordering::SeqCst);
            if win_down && is_down {
                WIN_COMBO_USED.store(true, Ordering::SeqCst);
                if let Some(tx) = TOGGLE_SENDER.get() {
                    let _ = tx.try_send(HotkeyEvent::Toggle);
                }
                // Swallow Win+Space so Windows does NOT switch the input language.
                return LRESULT(1);
            }
            if win_down && is_up {
                return LRESULT(1);
            }
        }
    }

    CallNextHookEx(None, code, wparam, lparam)
}

#[cfg(windows)]
unsafe fn tap_dummy_key() {
    let inputs = [
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VK_F24,
                    ..Default::default()
                },
            },
        },
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VK_F24,
                    dwFlags: KEYEVENTF_KEYUP,
                    ..Default::default()
                },
            },
        },
    ];
    let _ = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
}
