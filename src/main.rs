#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, RichText, Stroke, StrokeKind, Vec2,
};
use std::collections::HashMap;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Receiver, Sender},
    Arc, Mutex, OnceLock,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Keyboard,
    Mouse,
    About,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum KeyboardLayoutType {
    K87,
    K104,
    K108,
}

impl KeyboardLayoutType {
    fn total_keys(self) -> usize {
        match self {
            KeyboardLayoutType::K87 => 87,
            KeyboardLayoutType::K104 => 104,
            KeyboardLayoutType::K108 => 108,
        }
    }

    fn total_units_w(self) -> f32 {
        match self {
            KeyboardLayoutType::K87 => 18.6,
            KeyboardLayoutType::K104 | KeyboardLayoutType::K108 => 22.8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum KeyState {
    Untested, // 白色
    Pressed,  // 深藍色
    Passed,   // 綠色
}

#[derive(Debug, Clone, Copy)]
struct KeyDef {
    id: &'static str,
    label: &'static str,
    bopomofo: &'static str,
    cangjie: &'static str,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

#[derive(Debug, Clone)]
struct KeyEventMsg {
    vk: u32,
    extended: bool,
    is_down: bool,
}

static HOOK_TX: OnceLock<Mutex<Sender<KeyEventMsg>>> = OnceLock::new();
static BLOCK_SPECIAL_KEYS: AtomicBool = AtomicBool::new(true);

/// 將 Windows Virtual-Key 對應到按鍵的唯一 ID
fn map_vk_to_key_id(vk: u32, extended: bool) -> Option<&'static str> {
    match vk {
        0x1B => Some("ESC"),
        0x70 => Some("F1"),
        0x71 => Some("F2"),
        0x72 => Some("F3"),
        0x73 => Some("F4"),
        0x74 => Some("F5"),
        0x75 => Some("F6"),
        0x76 => Some("F7"),
        0x77 => Some("F8"),
        0x78 => Some("F9"),
        0x79 => Some("F10"),
        0x7A => Some("F11"),
        0x7B => Some("F12"),
        0x2C => Some("PRTSC"),
        0x91 => Some("SCRLK"),
        0x13 => Some("PAUSE"),

        // 108 鍵多媒體鍵
        0xB7 => Some("MEDIA_CALC"),
        0xAD => Some("MEDIA_MUTE"),
        0xAE => Some("MEDIA_VOLDN"),
        0xAF => Some("MEDIA_VOLUP"),

        0xC0 => Some("GRAVE"),
        0x31 => Some("1"),
        0x32 => Some("2"),
        0x33 => Some("3"),
        0x34 => Some("4"),
        0x35 => Some("5"),
        0x36 => Some("6"),
        0x37 => Some("7"),
        0x38 => Some("8"),
        0x39 => Some("9"),
        0x30 => Some("0"),
        0xBD => Some("MINUS"),
        0xBB => Some("EQUAL"),
        0x08 => Some("BACKSPACE"),

        0x09 => Some("TAB"),
        0x51 => Some("Q"),
        0x57 => Some("W"),
        0x45 => Some("E"),
        0x52 => Some("R"),
        0x54 => Some("T"),
        0x59 => Some("Y"),
        0x55 => Some("U"),
        0x49 => Some("I"),
        0x4F => Some("O"),
        0x50 => Some("P"),
        0xDB => Some("LBRACKET"),
        0xDD => Some("RBRACKET"),
        0xDC => Some("BACKSLASH"),

        0x14 => Some("CAPS"),
        0x41 => Some("A"),
        0x53 => Some("S"),
        0x44 => Some("D"),
        0x46 => Some("F"),
        0x47 => Some("G"),
        0x48 => Some("H"),
        0x4A => Some("J"),
        0x4B => Some("K"),
        0x4C => Some("L"),
        0xBA => Some("SEMICOLON"),
        0xDE => Some("QUOTE"),
        0x0D => {
            if extended {
                Some("NUM_ENTER")
            } else {
                Some("ENTER")
            }
        }

        0xA0 => Some("LSHIFT"),
        0x5A => Some("Z"),
        0x58 => Some("X"),
        0x43 => Some("C"),
        0x56 => Some("V"),
        0x42 => Some("B"),
        0x4E => Some("N"),
        0x4D => Some("M"),
        0xBC => Some("COMMA"),
        0xBE => Some("PERIOD"),
        0xBF => Some("SLASH"),
        0xA1 => Some("RSHIFT"),

        0xA2 => Some("LCTRL"),
        0x5B => Some("LWIN"),
        0xA4 => Some("LALT"),
        0x20 => Some("SPACE"),
        0xA5 => Some("RALT"),
        0x5C => Some("RWIN"),
        0x5D => Some("MENU"),
        0xA3 => Some("RCTRL"),

        0x2D => Some("INS"),
        0x24 => Some("HOME"),
        0x21 => Some("PGUP"),
        0x2E => Some("DEL"),
        0x23 => Some("END"),
        0x22 => Some("PGDN"),
        0x26 => Some("UP"),
        0x28 => Some("DOWN"),
        0x25 => Some("LEFT"),
        0x27 => Some("RIGHT"),

        0x90 => Some("NUMLOCK"),
        0x6F => Some("NUM_DIV"),
        0x6A => Some("NUM_MUL"),
        0x6D => Some("NUM_SUB"),
        0x6B => Some("NUM_ADD"),
        0x67 => Some("NUM_7"),
        0x68 => Some("NUM_8"),
        0x69 => Some("NUM_9"),
        0x64 => Some("NUM_4"),
        0x65 => Some("NUM_5"),
        0x66 => Some("NUM_6"),
        0x61 => Some("NUM_1"),
        0x62 => Some("NUM_2"),
        0x63 => Some("NUM_3"),
        0x60 => Some("NUM_0"),
        0x6E => Some("NUM_DOT"),
        _ => None,
    }
}

/// 依據選擇的鍵盤類型建立對應的鍵位配置 (87 / 104 / 108 鍵，含注音與倉頡字根)
fn build_layout(layout_type: KeyboardLayoutType) -> Vec<KeyDef> {
    let mut k = Vec::with_capacity(layout_type.total_keys());
    let nav_x = 15.4;
    let num_x = 18.8;
    let has_numpad = matches!(
        layout_type,
        KeyboardLayoutType::K104 | KeyboardLayoutType::K108
    );
    let has_media = layout_type == KeyboardLayoutType::K108;

    let key = |id, label, x, y, w, h| KeyDef {
        id,
        label,
        bopomofo: "",
        cangjie: "",
        x,
        y,
        w,
        h,
    };

    // Row 0: Esc, F1-F12, PrtSc/ScrLk/Pause
    k.push(key("ESC", "Esc", 0.0, 0.0, 1.0, 1.0));
    for i in 0..4 {
        let label = ["F1", "F2", "F3", "F4"][i];
        k.push(key(label, label, 2.0 + i as f32, 0.0, 1.0, 1.0));
    }
    for i in 0..4 {
        let label = ["F5", "F6", "F7", "F8"][i];
        k.push(key(label, label, 6.5 + i as f32, 0.0, 1.0, 1.0));
    }
    for i in 0..4 {
        let label = ["F9", "F10", "F11", "F12"][i];
        k.push(key(label, label, 11.0 + i as f32, 0.0, 1.0, 1.0));
    }
    k.push(key("PRTSC", "PrtSc", nav_x, 0.0, 1.0, 1.0));
    k.push(key("SCRLK", "ScrLk", nav_x + 1.0, 0.0, 1.0, 1.0));
    k.push(key("PAUSE", "Pause", nav_x + 2.0, 0.0, 1.0, 1.0));

    // 108 鍵右上方 4 顆多媒體鍵
    if has_media {
        k.push(key("MEDIA_CALC", "計算機", num_x, 0.0, 1.0, 1.0));
        k.push(key("MEDIA_MUTE", "靜音", num_x + 1.0, 0.0, 1.0, 1.0));
        k.push(key("MEDIA_VOLDN", "音量-", num_x + 2.0, 0.0, 1.0, 1.0));
        k.push(key("MEDIA_VOLUP", "音量+", num_x + 3.0, 0.0, 1.0, 1.0));
    }

    // Row 1 (數字列：大千式注音)
    let y1 = 1.35;
    let r1 = [
        ("GRAVE", "` ~", "", ""),
        ("1", "1", "ㄅ", ""),
        ("2", "2", "ㄉ", ""),
        ("3", "3", "ˇ", ""),
        ("4", "4", "ˋ", ""),
        ("5", "5", "ㄓ", ""),
        ("6", "6", "ˊ", ""),
        ("7", "7", "˙", ""),
        ("8", "8", "ㄚ", ""),
        ("9", "9", "ㄞ", ""),
        ("0", "0", "ㄢ", ""),
        ("MINUS", "-", "ㄦ", ""),
        ("EQUAL", "=", "", ""),
    ];
    for (i, (id, lbl, bpmf, cj)) in r1.iter().enumerate() {
        k.push(KeyDef {
            id,
            label: lbl,
            bopomofo: bpmf,
            cangjie: cj,
            x: i as f32,
            y: y1,
            w: 1.0,
            h: 1.0,
        });
    }
    k.push(key("BACKSPACE", "Backspace", 13.0, y1, 2.0, 1.0));
    k.push(key("INS", "Ins", nav_x, y1, 1.0, 1.0));
    k.push(key("HOME", "Home", nav_x + 1.0, y1, 1.0, 1.0));
    k.push(key("PGUP", "PgUp", nav_x + 2.0, y1, 1.0, 1.0));
    if has_numpad {
        k.push(key("NUMLOCK", "Num", num_x, y1, 1.0, 1.0));
        k.push(key("NUM_DIV", "/", num_x + 1.0, y1, 1.0, 1.0));
        k.push(key("NUM_MUL", "*", num_x + 2.0, y1, 1.0, 1.0));
        k.push(key("NUM_SUB", "-", num_x + 3.0, y1, 1.0, 1.0));
    }

    // Row 2 (QWERTY 列：注音 + 倉頡)
    let y2 = 2.35;
    k.push(key("TAB", "Tab", 0.0, y2, 1.5, 1.0));
    let r2 = [
        ("Q", "Q", "ㄆ", "手"),
        ("W", "W", "ㄊ", "田"),
        ("E", "E", "ㄍ", "水"),
        ("R", "R", "ㄐ", "口"),
        ("T", "T", "ㄔ", "廿"),
        ("Y", "Y", "ㄗ", "卜"),
        ("U", "U", "ㄧ", "山"),
        ("I", "I", "ㄛ", "戈"),
        ("O", "O", "ㄟ", "人"),
        ("P", "P", "ㄣ", "心"),
        ("LBRACKET", "[", "", ""),
        ("RBRACKET", "]", "", ""),
    ];
    for (i, (id, lbl, bpmf, cj)) in r2.iter().enumerate() {
        k.push(KeyDef {
            id,
            label: lbl,
            bopomofo: bpmf,
            cangjie: cj,
            x: 1.5 + i as f32,
            y: y2,
            w: 1.0,
            h: 1.0,
        });
    }
    k.push(key("BACKSLASH", "\\", 13.5, y2, 1.5, 1.0));
    k.push(key("DEL", "Del", nav_x, y2, 1.0, 1.0));
    k.push(key("END", "End", nav_x + 1.0, y2, 1.0, 1.0));
    k.push(key("PGDN", "PgDn", nav_x + 2.0, y2, 1.0, 1.0));
    if has_numpad {
        k.push(key("NUM_7", "7", num_x, y2, 1.0, 1.0));
        k.push(key("NUM_8", "8", num_x + 1.0, y2, 1.0, 1.0));
        k.push(key("NUM_9", "9", num_x + 2.0, y2, 1.0, 1.0));
        k.push(key("NUM_ADD", "+", num_x + 3.0, y2, 1.0, 2.0));
    }

    // Row 3 (ASDF 列：注音 + 倉頡)
    let y3 = 3.35;
    k.push(key("CAPS", "Caps", 0.0, y3, 1.75, 1.0));
    let r3 = [
        ("A", "A", "ㄇ", "日"),
        ("S", "S", "ㄋ", "尸"),
        ("D", "D", "ㄎ", "木"),
        ("F", "F", "ㄑ", "火"),
        ("G", "G", "ㄕ", "土"),
        ("H", "H", "ㄘ", "竹"),
        ("J", "J", "ㄨ", "十"),
        ("K", "K", "ㄜ", "大"),
        ("L", "L", "ㄠ", "中"),
        ("SEMICOLON", ";", "ㄤ", ""),
        ("QUOTE", "'", "", ""),
    ];
    for (i, (id, lbl, bpmf, cj)) in r3.iter().enumerate() {
        k.push(KeyDef {
            id,
            label: lbl,
            bopomofo: bpmf,
            cangjie: cj,
            x: 1.75 + i as f32,
            y: y3,
            w: 1.0,
            h: 1.0,
        });
    }
    k.push(key("ENTER", "Enter", 12.75, y3, 2.25, 1.0));
    if has_numpad {
        k.push(key("NUM_4", "4", num_x, y3, 1.0, 1.0));
        k.push(key("NUM_5", "5", num_x + 1.0, y3, 1.0, 1.0));
        k.push(key("NUM_6", "6", num_x + 2.0, y3, 1.0, 1.0));
    }

    // Row 4 (ZXCV 列：注音 + 倉頡)
    let y4 = 4.35;
    k.push(key("LSHIFT", "Shift", 0.0, y4, 2.25, 1.0));
    let r4 = [
        ("Z", "Z", "ㄈ", "重"),
        ("X", "X", "ㄌ", "難"),
        ("C", "C", "ㄏ", "金"),
        ("V", "V", "ㄒ", "女"),
        ("B", "B", "ㄖ", "月"),
        ("N", "N", "ㄙ", "弓"),
        ("M", "M", "ㄩ", "一"),
        ("COMMA", ",", "ㄝ", ""),
        ("PERIOD", ".", "ㄡ", ""),
        ("SLASH", "/", "ㄥ", ""),
    ];
    for (i, (id, lbl, bpmf, cj)) in r4.iter().enumerate() {
        k.push(KeyDef {
            id,
            label: lbl,
            bopomofo: bpmf,
            cangjie: cj,
            x: 2.25 + i as f32,
            y: y4,
            w: 1.0,
            h: 1.0,
        });
    }
    k.push(key("RSHIFT", "Shift", 12.25, y4, 2.75, 1.0));
    k.push(key("UP", "↑", nav_x + 1.0, y4, 1.0, 1.0));
    if has_numpad {
        k.push(key("NUM_1", "1", num_x, y4, 1.0, 1.0));
        k.push(key("NUM_2", "2", num_x + 1.0, y4, 1.0, 1.0));
        k.push(key("NUM_3", "3", num_x + 2.0, y4, 1.0, 1.0));
        k.push(key("NUM_ENTER", "Enter", num_x + 3.0, y4, 1.0, 2.0));
    }

    // Row 5
    let y5 = 5.35;
    k.push(key("LCTRL", "Ctrl", 0.0, y5, 1.25, 1.0));
    k.push(key("LWIN", "Win", 1.25, y5, 1.25, 1.0));
    k.push(key("LALT", "Alt", 2.5, y5, 1.25, 1.0));
    k.push(key("SPACE", "Space", 3.75, y5, 6.25, 1.0));
    k.push(key("RALT", "Alt", 10.0, y5, 1.25, 1.0));
    k.push(key("RWIN", "Win", 11.25, y5, 1.25, 1.0));
    k.push(key("MENU", "選單", 12.5, y5, 1.25, 1.0));
    k.push(key("RCTRL", "Ctrl", 13.75, y5, 1.25, 1.0));
    k.push(key("LEFT", "←", nav_x, y5, 1.0, 1.0));
    k.push(key("DOWN", "↓", nav_x + 1.0, y5, 1.0, 1.0));
    k.push(key("RIGHT", "→", nav_x + 2.0, y5, 1.0, 1.0));
    if has_numpad {
        k.push(key("NUM_0", "0", num_x, y5, 2.0, 1.0));
        k.push(key("NUM_DOT", ".", num_x + 2.0, y5, 1.0, 1.0));
    }

    debug_assert_eq!(k.len(), layout_type.total_keys());
    k
}

#[cfg(windows)]
fn start_windows_keyboard_hook(tx: Sender<KeyEventMsg>) {
    use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_APPS, VK_LWIN, VK_RWIN, VK_SNAPSHOT};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, DispatchMessageW, GetMessageW, SetWindowsHookExW, TranslateMessage,
        KBDLLHOOKSTRUCT, LLKHF_EXTENDED, MSG, WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN,
        WM_SYSKEYUP,
    };

    let _ = HOOK_TX.set(Mutex::new(tx));

    unsafe extern "system" fn hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code >= 0 {
            let kb = &*(lparam as *const KBDLLHOOKSTRUCT);
            let vk = kb.vkCode;
            let extended = (kb.flags & LLKHF_EXTENDED) != 0;
            let msg = wparam as u32;
            let is_down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
            let is_up = msg == WM_KEYUP || msg == WM_SYSKEYUP;

            if (is_down || is_up) && BLOCK_SPECIAL_KEYS.load(Ordering::Relaxed) {
                if let Some(lock) = HOOK_TX.get() {
                    // 使用 try_lock 避免阻塞低階鉤子導致 Windows 逾時放棄攔截
                    if let Ok(sender) = lock.try_lock() {
                        let _ = sender.send(KeyEventMsg {
                            vk,
                            extended,
                            is_down,
                        });
                    }
                }
                // 攔截左/右 Win 鍵、選單鍵 (Menu/Apps)、PrtSc 鍵 (Snapshot)：
                // 按下與放開皆直接回傳 1，阻止彈出開始功能表、右鍵選單與系統截圖／剪取工具
                if vk == VK_LWIN as u32
                    || vk == VK_RWIN as u32
                    || vk == VK_APPS as u32
                    || vk == VK_SNAPSHOT as u32
                {
                    return 1;
                }
            }
        }
        CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
    }

    std::thread::spawn(move || unsafe {
        // 先傳入 null_mut()（Windows 10/11 跨執行緒最穩定），失敗再改用 GetModuleHandleW
        let mut hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), std::ptr::null_mut(), 0);
        if hook.is_null() {
            let h_mod = GetModuleHandleW(std::ptr::null());
            hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), h_mod, 0);
        }
        if hook.is_null() {
            return;
        }
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    });
}

/// 透過 GetAsyncKeyState 直接偵測修飾鍵、功能鍵、數字鍵盤與 108 鍵多媒體鍵
#[cfg(windows)]
fn poll_special_windows_keys(
    states: &mut HashMap<&'static str, KeyState>,
    prev_down: &mut HashMap<&'static str, bool>,
) {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;

    const SPECIAL_KEYS: &[(&str, i32)] = &[
        ("PRTSC", 0x2C),
        ("SCRLK", 0x91),
        ("PAUSE", 0x13),
        ("CAPS", 0x14),
        ("LSHIFT", 0xA0),
        ("RSHIFT", 0xA1),
        ("LCTRL", 0xA2),
        ("RCTRL", 0xA3),
        ("LALT", 0xA4),
        ("RALT", 0xA5),
        ("LWIN", 0x5B),
        ("RWIN", 0x5C),
        ("MENU", 0x5D),
        ("NUMLOCK", 0x90),
        ("NUM_DIV", 0x6F),
        ("NUM_MUL", 0x6A),
        ("NUM_SUB", 0x6D),
        ("NUM_ADD", 0x6B),
        ("NUM_7", 0x67),
        ("NUM_8", 0x68),
        ("NUM_9", 0x69),
        ("NUM_4", 0x64),
        ("NUM_5", 0x65),
        ("NUM_6", 0x66),
        ("NUM_1", 0x61),
        ("NUM_2", 0x62),
        ("NUM_3", 0x63),
        ("NUM_0", 0x60),
        ("NUM_DOT", 0x6E),
        ("NUM_ENTER", 0x0D),
        ("MEDIA_CALC", 0xB7),
        ("MEDIA_MUTE", 0xAD),
        ("MEDIA_VOLDN", 0xAE),
        ("MEDIA_VOLUP", 0xAF),
    ];

    for &(id, vk) in SPECIAL_KEYS {
        if !states.contains_key(id) {
            continue;
        }
        let is_down = unsafe { (GetAsyncKeyState(vk) as u16 & 0x8000) != 0 };
        let was_down = *prev_down.get(id).unwrap_or(&false);

        if is_down && !was_down {
            states.insert(id, KeyState::Pressed);
        } else if !is_down && was_down {
            states.insert(id, KeyState::Passed);
        }
        prev_down.insert(id, is_down);
    }
}

#[derive(Default)]
struct MouseStats {
    left_down: bool,
    left_clicks: u32,
    middle_down: bool,
    middle_clicks: u32,
    right_down: bool,
    right_clicks: u32,
    extra1_clicks: u32,
    extra2_clicks: u32,
    scroll_up: u32,
    scroll_down: u32,
    last_pos: Option<Pos2>,
}

struct TesterApp {
    tab: Tab,
    layout_type: KeyboardLayoutType,
    keys: Vec<KeyDef>,
    key_states: HashMap<&'static str, KeyState>,
    prev_special_down: HashMap<&'static str, bool>,
    key_rx: Receiver<KeyEventMsg>,
    mouse: MouseStats,
}

impl TesterApp {
    fn new(cc: &eframe::CreationContext<'_>, key_rx: Receiver<KeyEventMsg>) -> Self {
        load_cjk_font(&cc.egui_ctx);
        let layout_type = KeyboardLayoutType::K104;
        let keys = build_layout(layout_type);
        let mut key_states = HashMap::new();
        for k in &keys {
            key_states.insert(k.id, KeyState::Untested);
        }
        Self {
            tab: Tab::Keyboard,
            layout_type,
            keys,
            key_states,
            prev_special_down: HashMap::new(),
            key_rx,
            mouse: MouseStats::default(),
        }
    }

    fn switch_layout(&mut self, new_layout: KeyboardLayoutType) {
        if self.layout_type != new_layout {
            self.layout_type = new_layout;
            self.keys = build_layout(new_layout);
            self.key_states.clear();
            for k in &self.keys {
                self.key_states.insert(k.id, KeyState::Untested);
            }
            self.prev_special_down.clear();
        }
    }

    fn reset_keyboard(&mut self) {
        for state in self.key_states.values_mut() {
            *state = KeyState::Untested;
        }
        self.prev_special_down.clear();
    }

    fn poll_key_events(&mut self) {
        while let Ok(ev) = self.key_rx.try_recv() {
            if let Some(id) = map_vk_to_key_id(ev.vk, ev.extended) {
                if let Some(state) = self.key_states.get_mut(id) {
                    *state = if ev.is_down {
                        KeyState::Pressed
                    } else {
                        KeyState::Passed
                    };
                }
            }
        }
    }

    fn poll_egui_key_events(&mut self, ctx: &egui::Context) {
        use egui::{Event, Key};
        if self.tab != Tab::Keyboard {
            return;
        }
        ctx.input(|i| {
            for ev in &i.events {
                if let Event::Key { key, pressed, .. } = ev {
                    let id = match key {
                        Key::Escape => Some("ESC"),
                        Key::F1 => Some("F1"),
                        Key::F2 => Some("F2"),
                        Key::F3 => Some("F3"),
                        Key::F4 => Some("F4"),
                        Key::F5 => Some("F5"),
                        Key::F6 => Some("F6"),
                        Key::F7 => Some("F7"),
                        Key::F8 => Some("F8"),
                        Key::F9 => Some("F9"),
                        Key::F10 => Some("F10"),
                        Key::F11 => Some("F11"),
                        Key::F12 => Some("F12"),
                        Key::Backtick => Some("GRAVE"),
                        Key::Num0 => Some("0"),
                        Key::Num1 => Some("1"),
                        Key::Num2 => Some("2"),
                        Key::Num3 => Some("3"),
                        Key::Num4 => Some("4"),
                        Key::Num5 => Some("5"),
                        Key::Num6 => Some("6"),
                        Key::Num7 => Some("7"),
                        Key::Num8 => Some("8"),
                        Key::Num9 => Some("9"),
                        Key::Minus => Some("MINUS"),
                        Key::Equals => Some("EQUAL"),
                        Key::Backspace => Some("BACKSPACE"),
                        Key::Tab => Some("TAB"),
                        Key::Q => Some("Q"),
                        Key::W => Some("W"),
                        Key::E => Some("E"),
                        Key::R => Some("R"),
                        Key::T => Some("T"),
                        Key::Y => Some("Y"),
                        Key::U => Some("U"),
                        Key::I => Some("I"),
                        Key::O => Some("O"),
                        Key::P => Some("P"),
                        Key::OpenBracket => Some("LBRACKET"),
                        Key::CloseBracket => Some("RBRACKET"),
                        Key::Backslash => Some("BACKSLASH"),
                        Key::A => Some("A"),
                        Key::S => Some("S"),
                        Key::D => Some("D"),
                        Key::F => Some("F"),
                        Key::G => Some("G"),
                        Key::H => Some("H"),
                        Key::J => Some("J"),
                        Key::K => Some("K"),
                        Key::L => Some("L"),
                        Key::Semicolon => Some("SEMICOLON"),
                        Key::Quote => Some("QUOTE"),
                        Key::Enter => Some("ENTER"),
                        Key::Z => Some("Z"),
                        Key::X => Some("X"),
                        Key::C => Some("C"),
                        Key::V => Some("V"),
                        Key::B => Some("B"),
                        Key::N => Some("N"),
                        Key::M => Some("M"),
                        Key::Comma => Some("COMMA"),
                        Key::Period => Some("PERIOD"),
                        Key::Slash => Some("SLASH"),
                        Key::Space => Some("SPACE"),
                        Key::Insert => Some("INS"),
                        Key::Home => Some("HOME"),
                        Key::PageUp => Some("PGUP"),
                        Key::Delete => Some("DEL"),
                        Key::End => Some("END"),
                        Key::PageDown => Some("PGDN"),
                        Key::ArrowUp => Some("UP"),
                        Key::ArrowDown => Some("DOWN"),
                        Key::ArrowLeft => Some("LEFT"),
                        Key::ArrowRight => Some("RIGHT"),
                        _ => None,
                    };
                    if let Some(key_id) = id {
                        if let Some(state) = self.key_states.get_mut(key_id) {
                            *state = if *pressed {
                                KeyState::Pressed
                            } else {
                                KeyState::Passed
                            };
                        }
                    }
                }
            }
        });
    }

    fn draw_keycap(painter: &egui::Painter, rect: Rect, key: &KeyDef, state: KeyState, unit: f32) {
        let (bg, fg, sub_fg, border) = match state {
            KeyState::Untested => (
                Color32::WHITE,
                Color32::from_rgb(30, 41, 59),
                Color32::from_rgb(71, 85, 105),
                Color32::from_rgb(148, 163, 184),
            ),
            KeyState::Pressed => (
                Color32::from_rgb(30, 58, 138), // 深藍色
                Color32::WHITE,
                Color32::from_rgb(219, 234, 254),
                Color32::from_rgb(23, 37, 84),
            ),
            KeyState::Passed => (
                Color32::from_rgb(22, 163, 74), // 綠色
                Color32::WHITE,
                Color32::from_rgb(220, 252, 231),
                Color32::from_rgb(21, 128, 61),
            ),
        };

        painter.rect_filled(rect, CornerRadius::same(6), bg);
        painter.rect_stroke(
            rect,
            CornerRadius::same(6),
            Stroke::new(1.5, border),
            StrokeKind::Inside,
        );

        let has_sub = !key.bopomofo.is_empty() || !key.cangjie.is_empty();
        if has_sub {
            let pad_x = (unit * 0.10).max(4.0);
            let pad_y = (unit * 0.08).max(3.0);
            let main_font = (unit * 0.27).max(11.0);
            let sub_font = (unit * 0.24).max(10.0);

            // 左上：英文/數字符號
            painter.text(
                Pos2::new(rect.left() + pad_x, rect.top() + pad_y),
                Align2::LEFT_TOP,
                key.label,
                FontId::proportional(main_font),
                fg,
            );

            // 右上：注音符號
            if !key.bopomofo.is_empty() {
                painter.text(
                    Pos2::new(rect.right() - pad_x, rect.top() + pad_y),
                    Align2::RIGHT_TOP,
                    key.bopomofo,
                    FontId::proportional(sub_font),
                    sub_fg,
                );
            }

            // 左下：倉頡字根
            if !key.cangjie.is_empty() {
                painter.text(
                    Pos2::new(rect.left() + pad_x, rect.bottom() - pad_y),
                    Align2::LEFT_BOTTOM,
                    key.cangjie,
                    FontId::proportional(sub_font),
                    sub_fg,
                );
            }
        } else {
            let font_size = if key.label.chars().count() > 3 {
                unit * 0.25
            } else {
                unit * 0.30
            };
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                key.label,
                FontId::proportional(font_size),
                fg,
            );
        }
    }

    fn render_keyboard_tab(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("鍵盤類型：").size(15.0).strong());
            if ui
                .selectable_label(self.layout_type == KeyboardLayoutType::K87, " 87 鍵 ")
                .clicked()
            {
                self.switch_layout(KeyboardLayoutType::K87);
            }
            if ui
                .selectable_label(self.layout_type == KeyboardLayoutType::K104, " 104 鍵 ")
                .clicked()
            {
                self.switch_layout(KeyboardLayoutType::K104);
            }
            if ui
                .selectable_label(self.layout_type == KeyboardLayoutType::K108, " 108 鍵 ")
                .clicked()
            {
                self.switch_layout(KeyboardLayoutType::K108);
            }

            ui.separator();

            let passed_count = self
                .key_states
                .values()
                .filter(|s| **s == KeyState::Passed)
                .count();
            let total = self.layout_type.total_keys();
            ui.label(
                RichText::new(format!("已通過：{passed_count} / {total} 鍵"))
                    .size(16.0)
                    .strong(),
            );

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add_sized([100.0, 34.0], egui::Button::new("重新測試"))
                    .clicked()
                {
                    self.reset_keyboard();
                }
            });
        });

        ui.add_space(6.0);
        ui.horizontal(|ui| {
            for (color, text) in [
                (Color32::WHITE, "未測試"),
                (Color32::from_rgb(30, 58, 138), "按下中"),
                (Color32::from_rgb(22, 163, 74), "測試通過"),
            ] {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(15.0), egui::Sense::hover());
                ui.painter().rect_filled(rect, CornerRadius::same(3), color);
                ui.painter().rect_stroke(
                    rect,
                    CornerRadius::same(3),
                    Stroke::new(1.0, Color32::GRAY),
                    StrokeKind::Inside,
                );
                ui.label(text);
                ui.add_space(8.0);
            }
            ui.separator();
            ui.label(
                RichText::new("提示：按鍵左上為英文/數字、右上為注音、左下為倉頡。「Win」、「選單」與「PrtSc」已攔截系統功能。")
                    .size(13.0)
                    .color(Color32::from_rgb(100, 116, 139)),
            );
        });
        ui.add_space(10.0);

        let avail_w = ui.available_width();
        let total_units_w = self.layout_type.total_units_w();
        let total_units_h = 6.35_f32;
        let unit = ((avail_w - 32.0) / total_units_w).clamp(36.0, 58.0);
        let gap = (unit * 0.08).max(3.0);

        let board_size = Vec2::new(total_units_w * unit + 24.0, total_units_h * unit + 24.0);
        let (board_rect, _) = ui.allocate_exact_size(board_size, egui::Sense::hover());
        let painter = ui.painter();

        painter.rect_filled(
            board_rect,
            CornerRadius::same(12),
            Color32::from_rgb(51, 65, 85),
        );

        let origin = board_rect.min + Vec2::splat(12.0);
        for key in &self.keys {
            let rect = Rect::from_min_size(
                origin + Vec2::new(key.x * unit + gap * 0.5, key.y * unit + gap * 0.5),
                Vec2::new(key.w * unit - gap, key.h * unit - gap),
            );
            let state = self
                .key_states
                .get(key.id)
                .copied()
                .unwrap_or(KeyState::Untested);
            Self::draw_keycap(painter, rect, key, state, unit);
        }
    }

    fn render_mouse_tab(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading("滑鼠按鍵與滾輪測試");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("清除紀錄").clicked() {
                    self.mouse = MouseStats::default();
                }
            });
        });
        ui.add_space(10.0);

        let area_size = Vec2::new(ui.available_width(), 220.0);
        let (rect, response) = ui.allocate_exact_size(area_size, egui::Sense::click_and_drag());
        let painter = ui.painter();
        painter.rect_filled(
            rect,
            CornerRadius::same(10),
            Color32::from_rgb(241, 245, 249),
        );
        painter.rect_stroke(
            rect,
            CornerRadius::same(10),
            Stroke::new(1.5, Color32::from_rgb(148, 163, 184)),
            StrokeKind::Inside,
        );
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            "請在此區域移動滑鼠、點擊各按鍵或捲動滾輪",
            FontId::proportional(18.0),
            Color32::from_rgb(71, 85, 105),
        );

        ui.input(|i| {
            self.mouse.left_down = i.pointer.button_down(egui::PointerButton::Primary);
            self.mouse.right_down = i.pointer.button_down(egui::PointerButton::Secondary);
            self.mouse.middle_down = i.pointer.button_down(egui::PointerButton::Middle);

            if response.hovered() {
                if i.pointer.button_pressed(egui::PointerButton::Primary) {
                    self.mouse.left_clicks += 1;
                }
                if i.pointer.button_pressed(egui::PointerButton::Secondary) {
                    self.mouse.right_clicks += 1;
                }
                if i.pointer.button_pressed(egui::PointerButton::Middle) {
                    self.mouse.middle_clicks += 1;
                }
                if i.pointer.button_pressed(egui::PointerButton::Extra1) {
                    self.mouse.extra1_clicks += 1;
                }
                if i.pointer.button_pressed(egui::PointerButton::Extra2) {
                    self.mouse.extra2_clicks += 1;
                }
                if i.smooth_scroll_delta.y > 0.0 {
                    self.mouse.scroll_up += 1;
                } else if i.smooth_scroll_delta.y < 0.0 {
                    self.mouse.scroll_down += 1;
                }
                self.mouse.last_pos = i.pointer.hover_pos();
            }
        });

        ui.add_space(16.0);
        ui.columns(3, |cols| {
            self.mouse_card(
                &mut cols[0],
                "左鍵",
                self.mouse.left_down,
                self.mouse.left_clicks,
            );
            self.mouse_card(
                &mut cols[1],
                "中鍵",
                self.mouse.middle_down,
                self.mouse.middle_clicks,
            );
            self.mouse_card(
                &mut cols[2],
                "右鍵",
                self.mouse.right_down,
                self.mouse.right_clicks,
            );
        });
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.label(format!("滾輪上滾：{} 次", self.mouse.scroll_up));
            ui.separator();
            ui.label(format!("滾輪下滾：{} 次", self.mouse.scroll_down));
            ui.separator();
            ui.label(format!(
                "側鍵(上/下頁)：{} / {}",
                self.mouse.extra1_clicks, self.mouse.extra2_clicks
            ));
            ui.separator();
            if let Some(p) = self.mouse.last_pos {
                ui.label(format!("座標：({:.0}, {:.0})", p.x, p.y));
            }
        });
    }

    fn mouse_card(&self, ui: &mut egui::Ui, name: &str, down: bool, clicks: u32) {
        let color = if down {
            Color32::from_rgb(30, 58, 138)
        } else if clicks > 0 {
            Color32::from_rgb(22, 163, 74)
        } else {
            Color32::WHITE
        };
        let fg = if down || clicks > 0 {
            Color32::WHITE
        } else {
            Color32::from_rgb(30, 41, 59)
        };
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 80.0), egui::Sense::hover());
        ui.painter().rect_filled(rect, CornerRadius::same(8), color);
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(8),
            Stroke::new(1.5, Color32::from_rgb(148, 163, 184)),
            StrokeKind::Inside,
        );
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            format!("{name}\n點擊：{clicks} 次"),
            FontId::proportional(17.0),
            fg,
        );
    }

    fn render_about_tab(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.add_space(10.0);
            ui.label(
                RichText::new("程式設計：新北市立正德國民中學 林明緯")
                    .size(18.0)
                    .strong(),
            );
            ui.add_space(4.0);
            ui.label(RichText::new("程式版本：0.0.2").size(16.0));
            ui.add_space(16.0);
            ui.separator();
            ui.add_space(12.0);

            ui.label(
                RichText::new("版權聲明與使用條款 (Copyright & License Notice)")
                    .size(17.0)
                    .strong(),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new("Copyright © 2026 林明緯. All Rights Reserved.（保留一切權利）")
                    .size(15.0)
                    .strong(),
            );
            ui.add_space(8.0);
            ui.label(
                RichText::new(
                    "本軟體（含執行檔、原始碼及相關文件）受中華民國《著作權法》及國際著作權公約保護，其完整著作人格權與著作財產權均歸開發者 林明緯 所有。",
                )
                .size(15.0),
            );
            ui.add_space(8.0);
            ui.label(
                RichText::new("依《著作權法》第 37 條規定，開發者授權使用者遵守以下條件：")
                    .size(15.0),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new(
                    "1.允許事項：任何人皆可免費下載、安裝及執行本軟體（僅限個人及非商業用途）。",
                )
                .size(15.0),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(
                    "2.禁止修改：依《著作權法》第 28 條規定，未經開發者事前書面同意，嚴禁對本軟體進行任何形式之修改、改作、反編譯（Decompile）、逆向工程或衍生創作。",
                )
                .size(15.0),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(
                    "3.禁止轉售與未經授權散布：未經同意，不得將本軟體用於販售、租賃，或移除本版權聲明後重新散布。",
                )
                .size(15.0),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(
                    "4.免責聲明：本軟體依「現況」提供，開發者不對使用本軟體所生之任何直接或間接損害負賠償責任。",
                )
                .size(15.0),
            );
        });
    }
}

impl eframe::App for TesterApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        BLOCK_SPECIAL_KEYS.store(self.tab == Tab::Keyboard, Ordering::Relaxed);
        self.poll_key_events();
        self.poll_egui_key_events(&ctx);

        #[cfg(windows)]
        if self.tab == Tab::Keyboard {
            poll_special_windows_keys(&mut self.key_states, &mut self.prev_special_down);
        }

        ctx.request_repaint_after(std::time::Duration::from_millis(16));

        egui::Panel::top("tabs_bar").show(ui, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.selectable_value(
                    &mut self.tab,
                    Tab::Keyboard,
                    RichText::new("  鍵盤測試  ").size(16.0),
                );
                ui.selectable_value(
                    &mut self.tab,
                    Tab::Mouse,
                    RichText::new("  滑鼠測試  ").size(16.0),
                );
                ui.selectable_value(
                    &mut self.tab,
                    Tab::About,
                    RichText::new("  程式設計  ").size(16.0),
                );
            });
            ui.add_space(6.0);
        });

        egui::CentralPanel::default().show(ui, |ui| {
            ui.add_space(8.0);
            match self.tab {
                Tab::Keyboard => self.render_keyboard_tab(ui),
                Tab::Mouse => self.render_mouse_tab(ui),
                Tab::About => self.render_about_tab(ui),
            }
        });
    }
}

fn load_cjk_font(ctx: &egui::Context) {
    let font_candidates = [
        "C:\\Windows\\Fonts\\msjh.ttc",
        "C:\\Windows\\Fonts\\msjh.ttf",
        "C:\\Windows\\Fonts\\mingliu.ttc",
        "/System/Library/Fonts/PingFang.ttc",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    ];
    for path in font_candidates {
        if let Ok(bytes) = std::fs::read(path) {
            let mut fonts = egui::FontDefinitions::default();
            fonts.font_data.insert(
                "cjk".to_owned(),
                Arc::new(egui::FontData::from_owned(bytes)),
            );
            fonts
                .families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .insert(0, "cjk".to_owned());
            fonts
                .families
                .entry(egui::FontFamily::Monospace)
                .or_default()
                .push("cjk".to_owned());
            ctx.set_fonts(fonts);
            break;
        }
    }
}

fn load_app_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../app.ico");
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Ico).ok()?;
    let rgba = img.to_rgba8();
    let (width, height) = rgba.dimensions();
    Some(egui::IconData {
        rgba: rgba.into_raw(),
        width,
        height,
    })
}

fn main() -> eframe::Result<()> {
    let (tx, rx) = mpsc::channel();

    #[cfg(windows)]
    start_windows_keyboard_hook(tx);

    #[cfg(not(windows))]
    let _ = tx;

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("鍵盤滑鼠測試工具")
        .with_inner_size([1240.0, 540.0])
        .with_min_inner_size([900.0, 480.0]);

    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "鍵盤滑鼠測試工具",
        options,
        Box::new(move |cc| Ok(Box::new(TesterApp::new(cc, rx)))),
    )
}
