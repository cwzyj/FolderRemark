use core::ptr::null;
use crate::actions_kernel::hide_main_to_tray;
use crate::activefolder::rebind_active_hotkey;
use crate::consts::{BTN_CANCEL, BTN_DELETE, BTN_IMPORT_CANCEL, BTN_IMPORT_CONFIRM, BTN_SAVE};
use crate::events::on_button;
use crate::quickpick::{quickpick_toggle, rebind_quick_hotkey};
use crate::shortcuts::{is_modifier_vk, mods_down, save_shortcut, sc_active_note_default, sc_cancel_default, sc_delete_default, sc_quick_default, sc_save_default, ScKey, ScSlot, shortcut_conflict, shortcut_matches, shortcut_valid, slot_title, vk_to_name};
use crate::state::State;
use crate::ui_types::Mode;
use crate::win32::InvalidateRect;

pub fn toggle_record(st: &mut State, slot: ScSlot) {
    st.rec_preview = None;
    st.rec_state = 0;
    st.rec_msg.clear();
    st.rec_flash_until = 0;
    st.rec_flash_slot = None;
    if st.recording == Some(slot) {
        st.recording = None;
        st.status = "已取消录制".to_string();
        st.status_ok = true;
    } else {
        st.recording = Some(slot);
        st.status = format!("正在录制「{}」：按下新快捷键，Esc 取消", slot_title(slot));
        st.status_ok = true;
    }
    st.layout();
    unsafe { InvalidateRect(st.hwnd, null(), 0); }
}

pub fn reset_shortcuts(st: &mut State) {
    let mut saved_all = true;
    for (slot, key) in [(ScSlot::Save, sc_save_default()), (ScSlot::Cancel, sc_cancel_default()), (ScSlot::Delete, sc_delete_default()), (ScSlot::Quick, sc_quick_default()), (ScSlot::ActiveNote, sc_active_note_default())] {
        if !save_shortcut(slot, &key) { saved_all = false; }
    }
    st.sc_save = sc_save_default();
    st.sc_cancel = sc_cancel_default();
    st.sc_delete = sc_delete_default();
    st.sc_quick = sc_quick_default();
    st.sc_active = sc_active_note_default();
    rebind_quick_hotkey(st.hwnd, st.sc_quick);
    rebind_active_hotkey(st.hwnd, st.sc_active);
    st.recording = None;
    st.rec_preview = None;
    st.rec_state = 0;
    st.rec_msg.clear();
    st.sc_reset_until = st.now_ms() + 1500;
    st.status = if saved_all {
        "已恢复默认快捷键（含快捷搜索 Alt + Q）".to_string()
    } else {
        "已恢复默认快捷键，但写入配置失败，重启后可能还原".to_string()
    };
    st.status_ok = saved_all;
    st.ensure_timer();
    st.layout();
    unsafe { InvalidateRect(st.hwnd, null(), 0); }
}

/// 录制态按键处理（返回 true 表示已消费）：修饰键实时点亮键帽；非法/冲突就地变红或琥珀；成功绿色确认
pub fn handle_record_key(st: &mut State, vk: u32) -> bool {
    let slot = match st.recording {
        Some(s) => s,
        None => return false,
    };
    let (mut c, mut a, mut s) = mods_down();
    if matches!(vk, 0x10 | 0xA0 | 0xA1) { s = true; }
    if matches!(vk, 0x11 | 0xA2 | 0xA3) { c = true; }
    if matches!(vk, 0x12 | 0xA4 | 0xA5) { a = true; }
    if is_modifier_vk(vk) {
        st.rec_preview = Some(ScKey { ctrl: c, alt: a, shift: s, vk: 0 });
        st.rec_state = 0;
        st.rec_msg.clear();
        st.ensure_timer();
        st.layout();
        unsafe { InvalidateRect(st.hwnd, null(), 0); }
        return true;
    }
    if vk == 27 && !c && !a && !s {
        st.recording = None;
        st.rec_preview = None;
        st.rec_state = 0;
        st.rec_msg.clear();
        st.rec_flash_until = 0;
        st.rec_flash_slot = None;
        st.status = "已取消录制".to_string();
        st.status_ok = true;
        st.layout();
        unsafe { InvalidateRect(st.hwnd, null(), 0); }
        return true;
    }
    if vk_to_name(vk).is_none() {
        return true;
    }
    let key = ScKey { ctrl: c, alt: a, shift: s, vk };
    if !shortcut_valid(&key) {
        st.rec_state = 1;
        st.rec_bad_key = Some(key);
        st.rec_preview = None;
        st.rec_flash_slot = Some(slot);
        st.rec_flash_until = st.now_ms() + 1800;
        st.rec_msg = "该键需搭配 Ctrl 或 Alt（Esc、F1–F12 可单按）".to_string();
        st.status = "该键会抢占文字输入：请搭配 Ctrl 或 Alt（Esc / F1–F12 可单按）".to_string();
        st.status_ok = false;
        st.ensure_timer();
        st.layout();
        unsafe { InvalidateRect(st.hwnd, null(), 0); }
        return true;
    }
    if let Some(other) = shortcut_conflict(st, slot, &key) {
        st.rec_state = 2;
        st.rec_bad_key = Some(key);
        st.rec_preview = None;
        st.rec_flash_slot = Some(slot);
        st.rec_flash_until = st.now_ms() + 2000;
        st.rec_msg = format!("与「{}」冲突，请换一个", other);
        st.status = format!("与「{}」快捷键冲突，请换一个", other);
        st.status_ok = false;
        st.ensure_timer();
        st.layout();
        unsafe { InvalidateRect(st.hwnd, null(), 0); }
        return true;
    }
    if !save_shortcut(slot, &key) {
        st.rec_state = 1;
        st.rec_msg = "保存失败：无法写入注册表".to_string();
        st.status = "设置失败：无法写入注册表".to_string();
        st.status_ok = false;
        unsafe { InvalidateRect(st.hwnd, null(), 0); }
        return true;
    }
    match slot {
        ScSlot::Save => st.sc_save = key,
        ScSlot::Cancel => st.sc_cancel = key,
        ScSlot::Delete => st.sc_delete = key,
        ScSlot::Quick => {
            st.sc_quick = key;
            rebind_quick_hotkey(st.hwnd, key);
        }
        ScSlot::ActiveNote => {
            st.sc_active = key;
            rebind_active_hotkey(st.hwnd, key);
        }
    }
    st.recording = None;
    st.rec_preview = None;
    st.rec_state = 3;
    st.rec_bad_key = None;
    st.rec_flash_slot = Some(slot);
    st.rec_flash_until = st.now_ms() + 1500;
    st.rec_msg = format!("已设为 {}", key.label());
    st.status = format!("「{}」快捷键已设为 {}", slot_title(slot), key.label());
    st.status_ok = true;
    st.ensure_timer();
    st.layout();
    unsafe { InvalidateRect(st.hwnd, null(), 0); }
    true
}

/// 非录制态的快捷键分发（主界面 / 编辑小窗 / 编辑框共用）
pub fn handle_window_shortcut(st: &mut State, vk: u32) -> bool {
    if st.mode == Mode::Editor {
        // 删除确认态下 Esc 优先只取消删除确认，不误关小窗
        if vk == 27 && st.del_armed_until != 0 {
            st.del_armed_until = 0;
            st.status = "已取消删除确认（备注未删除）".to_string();
            st.status_ok = true;
            st.ensure_timer();
            st.layout();
            unsafe { InvalidateRect(st.hwnd, null(), 0); }
            return true;
        }
        if st.close_pending_at != 0 {
            return true;
        }
        if shortcut_matches(st, ScSlot::Save, vk) {
            on_button(st, BTN_SAVE);
            return true;
        }
        if shortcut_matches(st, ScSlot::Cancel, vk) {
            on_button(st, BTN_CANCEL);
            return true;
        }
        if shortcut_matches(st, ScSlot::Delete, vk) && (st.note_exists || st.del_armed_until > st.now_ms()) {
            on_button(st, BTN_DELETE);
            return true;
        }
        return false;
    }
    if st.ov_import_preview.is_some() {
        if vk == 27 { on_button(st, BTN_IMPORT_CANCEL); return true; }
        if vk == 13 { on_button(st, BTN_IMPORT_CONFIRM); return true; }
        if vk == 38 || vk == 40 { crate::redesign::import_ui::scroll_by(st, if vk == 38 { -1 } else { 1 }); return true; }
        return true;
    }
    if shortcut_matches(st, ScSlot::Quick, vk) {
        quickpick_toggle(st);
        return true;
    }
    if st.settings_search_open {
        if vk == 27 {
            crate::redesign::search_ui::close(st, true);
            return true;
        }
        return false;
    }
    if vk == 0x46 && crate::shortcuts::key_down(0x11) && st.recording.is_none() {
        crate::redesign::search_ui::open(st);
        return true;
    }
    if shortcut_matches(st, ScSlot::Cancel, vk) {
        hide_main_to_tray(st);
        return true;
    }
    false
}
