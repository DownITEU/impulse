//! Keys the system acts on by itself.

use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    VK_BROWSER_BACK, VK_CAPITAL, VK_LAUNCH_APP2, VK_LMENU, VK_LWIN, VK_MENU, VK_NUMLOCK, VK_RMENU, VK_RWIN, VK_SCROLL, VK_SNAPSHOT,
};

/// Alt, Win, the locks, Print Screen, and the browser, media and launch keys: their press means something to the
/// system or another app whoever has the focus.
pub fn is_system_key(vk: u8) -> bool {
    let vk = u16::from(vk);
    [VK_MENU, VK_LMENU, VK_RMENU, VK_LWIN, VK_RWIN, VK_CAPITAL, VK_NUMLOCK, VK_SCROLL, VK_SNAPSHOT].contains(&vk)
        || (VK_BROWSER_BACK..=VK_LAUNCH_APP2).contains(&vk)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alt_win_locks_and_media_keys_are_the_system_s_and_letters_and_ctrl_are_not() {
        assert!([0x12, 0xA4, 0x5B, 0x14, 0x2C, 0xAD, 0xB3].into_iter().all(is_system_key));
        assert!(![0x41, 0x11, 0xA2, 0x10, 0x1B, 0x0D, 0x70].into_iter().any(is_system_key));
    }
}
