use core::ptr::{null, null_mut};
use crate::actions_kernel::relayout;
use crate::config::{cfg_dword_get, cfg_dword_set};
use crate::consts::{HOTKEY_QUICK_ID, REG_VALUE_DBL_CTRL, WM_APP_QUICK_TOGGLE};
use crate::ini::dir_is_valid;
use crate::noteindex::{index_generation, index_notes_snapshot, known_generation, known_paths_snapshot, MAIN_HWND, note_norm_path, note_path_key, NoteItem, pinyin_initials, undo_log_shared};
use crate::shortcuts::ScKey;
use crate::state::State;
use crate::win32::{CallNextHookEx, DispatchMessageW, FindWindowW, GetMessageW, GetModuleHandleW, GetTickCount64, HWND, KBDLLHOOKSTRUCT, MSG, PostMessageW, RegisterHotKey, SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx, UnregisterHotKey, wide};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

/// 双击 Ctrl 呼出总开关（默认开启，交互与快捷键页可关）
pub static DOUBLE_CTRL_ON: AtomicBool = AtomicBool::new(true);

pub static HOOK_STARTED: AtomicBool = AtomicBool::new(false);
pub static LAST_CTRL_UP_TICK: AtomicU64 = AtomicU64::new(0);
pub static OTHER_KEY_BETWEEN: AtomicBool = AtomicBool::new(true);

pub const VK_CONTROL_LL: u32 = 0x11;
pub const VK_LCONTROL_LL: u32 = 0xA2;
pub const VK_RCONTROL_LL: u32 = 0xA3;

pub fn is_ctrl_vk(vk: u32) -> bool { matches!(vk, VK_CONTROL_LL | VK_LCONTROL_LL | VK_RCONTROL_LL) }

/// 低层键盘钩子过程：检测“两次 Ctrl 抬起间隔 ≤ 320ms 且中间无其它按键”。
/// 忽略系统注入的合成按键，避免辅助工具或远控造成循环误触。
pub extern "system" fn qp_kb_hook_proc(n_code: i32, wp: usize, lp: isize) -> isize {
    unsafe {
        if n_code >= 0 && lp != 0 {
            let kb = &*(lp as *const KBDLLHOOKSTRUCT);
            if kb.flags & 0x1 == 0 { // LLKHF_INJECTED == 1
                let msg = wp as u32;
                if msg == 0x0101 || msg == 0x0105 { // WM_KEYUP / WM_SYSKEYUP
                    if is_ctrl_vk(kb.vk_code) {
                        let now = GetTickCount64();
                        let last = LAST_CTRL_UP_TICK.load(Ordering::Relaxed);
                        if !OTHER_KEY_BETWEEN.load(Ordering::Relaxed) && last != 0 && now.saturating_sub(last) <= 320 {
                            LAST_CTRL_UP_TICK.store(0, Ordering::Relaxed);
                            OTHER_KEY_BETWEEN.store(true, Ordering::Relaxed);
                            let main_hwnd = MAIN_HWND.load(Ordering::Relaxed);
                            if main_hwnd != 0 {
                                PostMessageW(main_hwnd as HWND, WM_APP_QUICK_TOGGLE, 0, 0);
                            } else {
                                let cls = wide("FolderRemarkQuickPickWnd");
                                let q = FindWindowW(cls.as_ptr(), null());
                                if !q.is_null() { PostMessageW(q, WM_APP_QUICK_TOGGLE, 0, 0); }
                            }
                        } else {
                            LAST_CTRL_UP_TICK.store(now, Ordering::Relaxed);
                            OTHER_KEY_BETWEEN.store(false, Ordering::Relaxed);
                        }
                    }
                } else if msg == 0x0100 || msg == 0x0104 { // WM_KEYDOWN / WM_SYSKEYDOWN
                    if !is_ctrl_vk(kb.vk_code) {
                        OTHER_KEY_BETWEEN.store(true, Ordering::Relaxed);
                    }
                }
            }
        }
        CallNextHookEx(null_mut(), n_code, wp, lp)
    }
}

/// 在独立线程跑消息循环挂接 WH_KEYBOARD_LL（阻塞在 GetMessage 上，空闲零 CPU），进程退出时系统自动回收钩子
pub fn start_double_ctrl_hook() {
    let on = cfg_dword_get(REG_VALUE_DBL_CTRL).unwrap_or(1) != 0;
    DOUBLE_CTRL_ON.store(on, Ordering::Relaxed);
    if HOOK_STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(|| unsafe {
        let hinst = GetModuleHandleW(null_mut());
        let hh = SetWindowsHookExW(13 /* WH_KEYBOARD_LL */, qp_kb_hook_proc as *const () as usize, hinst, 0);
        if hh.is_null() {
            return;
        }
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        UnhookWindowsHookEx(hh);
    });
}

pub fn set_double_ctrl_enabled(st: &mut State, on: bool) {
    DOUBLE_CTRL_ON.store(on, Ordering::Relaxed);
    cfg_dword_set(REG_VALUE_DBL_CTRL, if on { 1 } else { 0 });
    st.status = if on { "已开启双击 Ctrl 呼出快捷搜索".to_string() } else { "已关闭双击 Ctrl 呼出快捷搜索".to_string() };
    st.status_ok = true;
    relayout(st);
}

pub fn sc_key_hotkey_mods(k: &ScKey) -> u32 {
    let mut m = 0x4000u32; // MOD_NOREPEAT：按住不连发
    if k.alt { m |= 0x0001; }
    if k.ctrl { m |= 0x0002; }
    if k.shift { m |= 0x0004; }
    m
}

/// 重新绑定全局快捷搜索热键。安全限制：全局注册必须含 Ctrl 或 Alt，避免把裸 F1/Esc 劫持为全局热键。
pub fn rebind_quick_hotkey(hwnd: HWND, key: ScKey) -> bool {
    if hwnd.is_null() { return false; }
    unsafe {
        UnregisterHotKey(hwnd, HOTKEY_QUICK_ID);
        if !key.ctrl && !key.alt { return false; }
        RegisterHotKey(hwnd, HOTKEY_QUICK_ID, sc_key_hotkey_mods(&key), key.vk) != 0
    }
}

// =========================================================================
// 快捷搜索浮窗本体（无边框圆角置顶、单行搜索框 + 标签色条结果列表）
// =========================================================================

#[derive(Clone)]
pub struct QuickResult {
    pub item: NoteItem,
    pub has_note: bool,
    pub score: i32,
}

pub struct QuickEntry {
    pub path: String,
    pub note: String,
    pub has_note: bool,
    pub note_lc: String,
    pub path_lc: String,
    pub py_note: String,
    pub py_path: String,
}

pub struct QpCache {
    pub idx_gen: u64,
    pub known_gen: u64,
    pub entries: std::sync::Arc<Vec<QuickEntry>>,
}

pub static QP_CACHE: OnceLock<Mutex<QpCache>> = OnceLock::new();

pub fn standard_known_dirs() -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if let Ok(up) = std::env::var("USERPROFILE") {
        for rel in ["Desktop", "Downloads", "Documents", "Pictures", "Music", "Videos"] {
            out.push(format!("{}\\{}", up, rel));
        }
    }
    if let Ok(od) = std::env::var("OneDrive") {
        if !od.trim().is_empty() {
            for rel in ["Desktop", "Documents", "Pictures"] {
                out.push(format!("{}\\{}", od, rel));
            }
        }
    }
    out
}

pub fn quick_entries() -> std::sync::Arc<Vec<QuickEntry>> {
    let idx_gen = index_generation();
    let kg = known_generation();
    let cell = QP_CACHE.get_or_init(|| Mutex::new(QpCache { idx_gen: u64::MAX, known_gen: u64::MAX, entries: std::sync::Arc::new(Vec::new()) }));
    if let Ok(mut g) = cell.lock() {
        if g.idx_gen == idx_gen && g.known_gen == kg {
            return g.entries.clone();
        }
        let items = index_notes_snapshot();
        let mut entries: Vec<QuickEntry> = Vec::with_capacity(items.len() + 64);
        let mut seen: std::collections::HashSet<String> = std::collections::HashSet::with_capacity(items.len() + 64);
        for it in items.iter() {
            let key = note_path_key(&it.path);
            seen.insert(key);
            entries.push(QuickEntry {
                path: it.path.clone(),
                note: it.note.clone(),
                has_note: true,
                note_lc: it.note.to_lowercase(),
                path_lc: it.path.to_lowercase(),
                py_note: pinyin_initials(&it.note),
                py_path: pinyin_initials(&it.path),
            });
        }
        // 已知但当前没有备注的文件夹：KnownPaths + 标准用户目录 + 历史撤销里出现过的目录
        let mut extra_paths: Vec<String> = Vec::new();
        extra_paths.extend(known_paths_snapshot());
        extra_paths.extend(standard_known_dirs());
        for e in undo_log_shared().iter() { extra_paths.push(e.dir.clone()); }
        let mut added = 0usize;
        for raw in extra_paths {
            if added >= 3000 { break; }
            let np = note_norm_path(&raw);
            if np.is_empty() { continue; }
            let key = note_path_key(&np);
            if seen.contains(&key) { continue; }
            if !dir_is_valid(&np) { continue; }
            seen.insert(key);
            entries.push(QuickEntry {
                path: np.clone(),
                note: String::new(),
                has_note: false,
                note_lc: String::new(),
                path_lc: np.to_lowercase(),
                py_note: String::new(),
                py_path: pinyin_initials(&np),
            });
            added += 1;
        }
        let entries = std::sync::Arc::new(entries);
        g.idx_gen = idx_gen;
        g.known_gen = kg;
        g.entries = entries.clone();
        return entries;
    }
    std::sync::Arc::new(Vec::new())
}

