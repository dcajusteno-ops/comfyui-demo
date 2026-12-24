//! Global hotkey registration (Windows `RegisterHotKey`) on a dedicated message-loop thread.

use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct HotkeySpec {
    pub action: String,
    pub label: String,
    pub accelerator: String,
}

#[cfg(windows)]
mod imp {
    use super::*;
    use std::ptr::null_mut;
    use std::thread;

    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{PeekMessageW, MSG, PM_REMOVE, WM_HOTKEY};

    #[derive(Debug, Clone)]
    struct HotkeyBinding {
        id: i32,
        action: String,
        accelerator: String,
        modifiers: u32,
        key: u32,
    }

    enum HotkeyCommand {
        Apply {
            specs: Vec<HotkeySpec>,
            resp: Sender<Result<(), String>>,
        },
        Close {
            resp: Sender<()>,
        },
    }

    pub struct HotkeyManager {
        cmd_tx: Sender<HotkeyCommand>,
        event_rx: Receiver<String>,
    }

    impl HotkeyManager {
        pub fn new() -> Self {
            let (cmd_tx, cmd_rx) = mpsc::channel::<HotkeyCommand>();
            let (event_tx, event_rx) = mpsc::channel::<String>();
            let _ = thread::Builder::new()
                .name("comfy-hotkeys".to_owned())
                .spawn(move || run_loop(cmd_rx, event_tx));
            Self { cmd_tx, event_rx }
        }

        pub fn apply(&self, specs: &[HotkeySpec]) -> Result<(), String> {
            let (resp_tx, resp_rx) = mpsc::channel();
            self.cmd_tx
                .send(HotkeyCommand::Apply {
                    specs: specs.to_vec(),
                    resp: resp_tx,
                })
                .map_err(|_| "快捷键管理器未运行".to_owned())?;
            resp_rx
                .recv_timeout(Duration::from_secs(2))
                .map_err(|_| "快捷键管理器响应超时".to_owned())?
        }

        pub fn try_recv_action(&self) -> Option<String> {
            self.event_rx.try_recv().ok()
        }
    }

    impl Default for HotkeyManager {
        fn default() -> Self {
            Self::new()
        }
    }

    impl Drop for HotkeyManager {
        fn drop(&mut self) {
            let (resp_tx, resp_rx) = mpsc::channel();
            if self
                .cmd_tx
                .send(HotkeyCommand::Close { resp: resp_tx })
                .is_ok()
            {
                let _ = resp_rx.recv_timeout(Duration::from_millis(500));
            }
        }
    }

    fn run_loop(cmd_rx: Receiver<HotkeyCommand>, event_tx: Sender<String>) {
        let mut current: Vec<HotkeyBinding> = Vec::new();
        loop {
            while let Ok(command) = cmd_rx.try_recv() {
                match command {
                    HotkeyCommand::Apply { specs, resp } => {
                        let result = apply_bindings(&mut current, &specs);
                        let _ = resp.send(result);
                    }
                    HotkeyCommand::Close { resp } => {
                        unregister_bindings(&current);
                        current.clear();
                        let _ = resp.send(());
                        return;
                    }
                }
            }
            unsafe {
                let mut message = MSG::default();
                while PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    if message.message == WM_HOTKEY {
                        let id = message.wParam as i32;
                        if let Some(binding) = current.iter().find(|item| item.id == id) {
                            let _ = event_tx.send(binding.action.clone());
                        }
                    }
                }
            }
            thread::sleep(Duration::from_millis(20));
        }
    }

    fn apply_bindings(
        current: &mut Vec<HotkeyBinding>,
        specs: &[HotkeySpec],
    ) -> Result<(), String> {
        let next = build_bindings(specs)?;
        let previous = current.clone();
        unregister_bindings(current);
        current.clear();
        if next.is_empty() {
            return Ok(());
        }
        if let Err(error) = register_bindings(&next) {
            unregister_bindings(&next);
            if let Err(restore_error) = register_bindings(&previous) {
                current.clear();
                return Err(format!("{error}；回滚旧快捷键失败：{restore_error}"));
            }
            *current = previous;
            return Err(error);
        }
        *current = next;
        Ok(())
    }

    fn build_bindings(specs: &[HotkeySpec]) -> Result<Vec<HotkeyBinding>, String> {
        let mut bindings = Vec::with_capacity(specs.len());
        for spec in specs {
            let accelerator = spec.accelerator.trim();
            if accelerator.is_empty() {
                continue;
            }
            let (modifiers, key) = parse_windows_accelerator(accelerator)
                .map_err(|error| format!("{} 的快捷键无效: {error}", spec.label))?;
            bindings.push(HotkeyBinding {
                id: bindings.len() as i32 + 1,
                action: spec.action.clone(),
                accelerator: accelerator.to_owned(),
                modifiers: modifiers | MOD_NOREPEAT,
                key,
            });
        }
        Ok(bindings)
    }

    fn register_bindings(bindings: &[HotkeyBinding]) -> Result<(), String> {
        for (index, binding) in bindings.iter().enumerate() {
            if let Err(error) = register_binding(binding) {
                unregister_bindings(&bindings[..index]);
                return Err(error);
            }
        }
        Ok(())
    }

    fn unregister_bindings(bindings: &[HotkeyBinding]) {
        for binding in bindings {
            unsafe {
                UnregisterHotKey(null_mut(), binding.id);
            }
        }
    }

    fn register_binding(binding: &HotkeyBinding) -> Result<(), String> {
        let result =
            unsafe { RegisterHotKey(null_mut(), binding.id, binding.modifiers, binding.key) };
        if result != 0 {
            return Ok(());
        }
        let error = std::io::Error::last_os_error();
        let raw = error.raw_os_error().unwrap_or(0);
        if raw == 0 {
            Err(format!(
                "无法注册 {}: 该快捷键可能已被系统或其他程序占用",
                binding.accelerator
            ))
        } else {
            Err(format!("无法注册 {}: {error}", binding.accelerator))
        }
    }

    pub fn parse_windows_accelerator(accelerator: &str) -> Result<(u32, u32), String> {
        let mut modifiers = 0u32;
        let mut key_part = String::new();
        for part in accelerator.split('+') {
            let token = part.trim();
            if token.is_empty() {
                continue;
            }
            match token {
                "Ctrl" => modifiers |= MOD_CONTROL,
                "Alt" => modifiers |= MOD_ALT,
                "Shift" => modifiers |= MOD_SHIFT,
                "Win" => modifiers |= MOD_WIN,
                _ => {
                    if !key_part.is_empty() {
                        return Err("只能包含一个主按键".to_owned());
                    }
                    key_part = token.to_ascii_uppercase();
                }
            }
        }
        if modifiers == 0 {
            return Err("至少需要一个修饰键".to_owned());
        }
        if key_part.is_empty() {
            return Err("缺少主按键".to_owned());
        }
        let Some(key) = virtual_key(&key_part) else {
            return Err(format!("暂不支持按键 {key_part}"));
        };
        Ok((modifiers, key))
    }

    fn virtual_key(key: &str) -> Option<u32> {
        let special = match key {
            "SPACE" => Some(0x20),
            "ENTER" => Some(0x0D),
            "TAB" => Some(0x09),
            "ESCAPE" => Some(0x1B),
            "BACKSPACE" => Some(0x08),
            "DELETE" => Some(0x2E),
            "INSERT" => Some(0x2D),
            "HOME" => Some(0x24),
            "END" => Some(0x23),
            "PAGEUP" => Some(0x21),
            "PAGEDOWN" => Some(0x22),
            "UP" => Some(0x26),
            "DOWN" => Some(0x28),
            "LEFT" => Some(0x25),
            "RIGHT" => Some(0x27),
            _ => None,
        };
        if special.is_some() {
            return special;
        }
        if key.len() == 1 {
            let byte = key.as_bytes()[0];
            if byte.is_ascii_uppercase() || byte.is_ascii_digit() {
                return Some(byte as u32);
            }
        }
        if let Some(rest) = key.strip_prefix('F') {
            if let Ok(number) = rest.parse::<u32>() {
                if (1..=12).contains(&number) {
                    return Some(0x70 + number - 1);
                }
            }
        }
        None
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn parses_modifiers_and_keys() {
            let (modifiers, key) = parse_windows_accelerator("Ctrl+Shift+F1").unwrap();
            assert_eq!(modifiers, MOD_CONTROL | MOD_SHIFT);
            assert_eq!(key, 0x70);
            let (modifiers, key) = parse_windows_accelerator("Ctrl+Alt+R").unwrap();
            assert_eq!(modifiers, MOD_CONTROL | MOD_ALT);
            assert_eq!(key, b'R' as u32);
            let (modifiers, key) = parse_windows_accelerator("Win+Space").unwrap();
            assert_eq!(modifiers, MOD_WIN);
            assert_eq!(key, 0x20);
        }

        #[test]
        fn rejects_invalid_accelerators() {
            assert!(parse_windows_accelerator("F1")
                .unwrap_err()
                .contains("修饰键"));
            assert!(parse_windows_accelerator("Ctrl")
                .unwrap_err()
                .contains("主按键"));
            assert!(parse_windows_accelerator("Ctrl+A+B")
                .unwrap_err()
                .contains("一个主按键"));
            assert!(parse_windows_accelerator("Ctrl+F13")
                .unwrap_err()
                .contains("暂不支持"));
        }

        #[test]
        fn manager_applies_empty_bindings() {
            let manager = HotkeyManager::new();
            manager.apply(&[]).unwrap();
            assert!(manager.try_recv_action().is_none());
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;

    pub struct HotkeyManager;

    impl HotkeyManager {
        pub fn new() -> Self {
            Self
        }

        pub fn apply(&self, _specs: &[HotkeySpec]) -> Result<(), String> {
            Ok(())
        }

        pub fn try_recv_action(&self) -> Option<String> {
            None
        }
    }

    impl Default for HotkeyManager {
        fn default() -> Self {
            Self::new()
        }
    }
}

#[cfg(windows)]
pub use imp::parse_windows_accelerator;
pub use imp::HotkeyManager;
