use core::ptr::null;
use std::sync::atomic::Ordering;
use crate::stepper;
use crate::actions_kernel::relayout;
use crate::config::cfg_dword_set;
use crate::consts::{BTN_PLUGIN_BASE, BTN_PLUGIN_DIR, BTN_PLUGIN_FILE, BTN_ROW_CLOSESAVE, BTN_ROW_EXPLORER, REG_VALUE_CLOSE_AFTER_SAVE, REG_VALUE_NOTE_CARD, TPM_RETURNCMD, WM_NULL};
use crate::hover::HOVER_NOTE_ON;
use crate::plugins::{plugin_add, plugin_list, plugin_quit, plugin_remove, plugin_spawn, plugin_subkey};
use crate::registry::{reg_dword_set, reg_sz_set};
use crate::shell::{pick_plugin_file, pick_plugin_folder, sync_explorer_infotip};
use crate::state::State;
use crate::stepper::StepperKind;
use crate::win32::{AppendMenuW, ClientToScreen, CreatePopupMenu, DestroyMenu, InvalidateRect, POINT, PostMessageW, SetForegroundWindow, TrackPopupMenu, wide};

pub fn import_plugin_from(st: &mut State, src: &str) {
    match plugin_add(src) {
        Ok(name) => {
            st.status = format!("已导入插件：{}（未启用，勾选即可开启）", name);
            st.status_ok = true;
        }
        Err(e) => {
            st.status = e;
            st.status_ok = false;
        }
    }
    st.plugins = plugin_list();
    relayout(st);
}

pub fn import_plugin_file(st: &mut State) {
    if let Some(path) = pick_plugin_file(st.hwnd) {
        import_plugin_from(st, &path);
    }
}

pub fn import_plugin_folder(st: &mut State) {
    if let Some(dir) = pick_plugin_folder(st.hwnd) {
        import_plugin_from(st, &dir);
    }
}

/// 悬停延迟 −/+ 微调：逻辑统一在 `stepper`（最小刻度步进、写值、状态提示），此处仅保留事件层入口。
pub fn adjust_hover_delay(st: &mut State, plus: bool) {
    stepper::adjust(st, StepperKind::HoverDelay, plus);
}

/// 毛玻璃不透明度 −/+ 微调：逻辑统一在 `stepper`（最小刻度步进、写值、重挂 Acrylic），此处仅保留事件层入口。
pub fn adjust_glass_opacity(st: &mut State, plus: bool) {
    stepper::adjust(st, StepperKind::GlassOpacity, plus);
}

pub fn toggle_plugin(st: &mut State, idx: usize) {
    let (name, path, on, missing) = match st.plugins.get(idx) {
        Some(p) => (p.name.clone(), p.path.clone(), p.on, p.missing),
        None => return,
    };
    if missing {
        st.status = format!("插件文件不存在：{}", path);
        st.status_ok = false;
        unsafe { InvalidateRect(st.hwnd, null(), 0); }
        return;
    }
    let turn_on = !on;
    let sub = plugin_subkey(&name);
    if !reg_dword_set(&sub, "On", if turn_on { 1 } else { 0 }) {
        st.status = "设置失败：无法写入注册表".to_string();
        st.status_ok = false;
        unsafe { InvalidateRect(st.hwnd, null(), 0); }
        return;
    }
    if turn_on {
        if let Err(e) = plugin_spawn(&path) {
            reg_dword_set(&sub, "On", 0);
            st.status = e;
            st.status_ok = false;
            unsafe { InvalidateRect(st.hwnd, null(), 0); }
            return;
        }
        st.plugins[idx].on = true;
        st.status = format!("已开启插件：{}", name);
        st.status_ok = true;
    } else {
        plugin_quit(&path);
        st.plugins[idx].on = false;
        st.status = format!("已关闭插件：{}", name);
        st.status_ok = true;
    }
    st.start_switch_anim(BTN_PLUGIN_BASE + idx as u32, on);
    unsafe { InvalidateRect(st.hwnd, null(), 0); }
}

pub fn toggle_close_after_save(st: &mut State) {
    let want = !st.close_after_save;
    if cfg_dword_set(REG_VALUE_CLOSE_AFTER_SAVE, if want { 1 } else { 0 }) {
        let old = st.close_after_save;
        st.close_after_save = want;
        st.status = if want {
            "已开启：保存打勾动画后关闭小窗（删除仍保留供撤销）".to_string()
        } else {
            "已关闭：保存后留在编辑页并提示".to_string()
        };
        st.status_ok = true;
        st.start_switch_anim(BTN_ROW_CLOSESAVE, old);
    } else {
        st.status = "设置失败：无法写入注册表".to_string();
        st.status_ok = false;
    }
    unsafe { InvalidateRect(st.hwnd, null(), 0); }
}

pub fn toggle_explorer_row(st: &mut State) {
    let turn_on = !st.explorer_on;
    if !cfg_dword_set(REG_VALUE_NOTE_CARD, if turn_on { 1 } else { 0 }) {
        st.status = "设置失败：无法写入注册表".to_string();
        st.status_ok = false;
        unsafe { InvalidateRect(st.hwnd, null(), 0); }
        return;
    }
    let old = st.explorer_on;
    st.explorer_on = turn_on;
    HOVER_NOTE_ON.store(turn_on, Ordering::SeqCst);
    let _ = sync_explorer_infotip();
    st.status = if turn_on {
        "已开启资源管理器悬停备注卡片（内置）".to_string()
    } else {
        "已关闭资源管理器悬停备注卡片（下方识别延迟已联动禁用）".to_string()
    };
    st.status_ok = true;
    st.start_switch_anim(BTN_ROW_EXPLORER, old);
    st.ensure_timer();
    st.layout();
    unsafe { InvalidateRect(st.hwnd, null(), 0); }
}

/// 低调移除插件：不弹模态确认框，移除 HKCU 登记后在列表底部给出 6 秒「撤销」（源文件从不删除）
pub fn remove_plugin_at(st: &mut State, idx: usize) {
    let (name, path, was_on) = match st.plugins.get(idx) {
        Some(p) => (p.name.clone(), p.path.clone(), p.on),
        None => return,
    };
    if let Err(e) = plugin_remove(&name) {
        st.status = e;
        st.status_ok = false;
        unsafe { InvalidateRect(st.hwnd, null(), 0); }
        return;
    }
    st.plugin_undo = Some((name.clone(), path, was_on, st.now_ms() + 6000));
    st.plugin_detail_idx = None;
    st.plugin_detail_prog = 0.0;
    st.plugins = plugin_list();
    st.hover = None;
    st.pressed = None;
    st.status = format!("已移除插件：{}（源文件未删除，可在下方撤销）", name);
    st.status_ok = true;
    st.ensure_timer();
    st.layout();
    unsafe { InvalidateRect(st.hwnd, null(), 0); }
}

/// 撤销移除插件：按备份的 Path / On 值恢复原 HKCU 注册项（若原本开启则重新拉起）
pub fn undo_remove_plugin(st: &mut State) {
    let now = st.now_ms();
    if let Some((name, path, was_on, until)) = st.plugin_undo.take() {
        if until > now {
            let sub = plugin_subkey(&name);
            reg_sz_set(&sub, "Path", &path);
            reg_dword_set(&sub, "On", if was_on { 1 } else { 0 });
            if was_on {
                let _ = plugin_spawn(&path);
            }
            st.status = format!("已撤销移除，插件「{}」已恢复", name);
            st.status_ok = true;
        }
    }
    st.plugins = plugin_list();
    relayout(st);
}

/// 导入插件下拉菜单：把原来的「导入文件」「导入文件夹」两个按钮收成一个菜单按钮
pub fn import_plugin_menu(st: &mut State) {
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        let f = wide("从文件导入（.exe / .py）…");
        let d = wide("从文件夹导入…");
        AppendMenuW(menu, 0, BTN_PLUGIN_FILE as usize, f.as_ptr());
        AppendMenuW(menu, 0, BTN_PLUGIN_DIR as usize, d.as_ptr());
        let mut pt = if let Some(b) = st.buttons.iter().find(|b| b.id == BTN_PLUGIN_FILE) {
            POINT { x: b.x, y: b.y + b.h + 4 }
        } else {
            POINT { x: 0, y: 0 }
        };
        ClientToScreen(st.hwnd, &mut pt);
        SetForegroundWindow(st.hwnd);
        let cmd = TrackPopupMenu(menu, TPM_RETURNCMD, pt.x, pt.y, 0, st.hwnd, null());
        DestroyMenu(menu);
        PostMessageW(st.hwnd, WM_NULL, 0, 0);
        if cmd as u32 == BTN_PLUGIN_FILE {
            import_plugin_file(st);
        } else if cmd as u32 == BTN_PLUGIN_DIR {
            import_plugin_folder(st);
        }
    }
}

