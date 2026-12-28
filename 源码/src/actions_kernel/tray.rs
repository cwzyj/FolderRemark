use core::ptr::null;
use crate::actions_kernel::show_main_window;
use crate::consts::{NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, TRAY_CMD_EXIT, TRAY_CMD_GHOST_TOGGLE, TRAY_CMD_OPEN, TRAY_CMD_PAUSE_TODAY, TRAY_CMD_PAUSE30, TRAY_CMD_RESUME, WM_APP_DESTROY, WM_NULL, WM_TRAY};
use crate::modcfg::{ghost_hint_on, hover_is_paused, pause_hover_minutes, pause_hover_today, pause_remaining_text, resume_hover, set_ghost_hint};
use crate::state::State;
use crate::win32::{AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, InvalidateRect, NOTIFYICONDATAW, POINT, PostMessageW, SetForegroundWindow, Shell_NotifyIconW, TrackPopupMenu, wide};

pub fn tray_add(st: &mut State) {
    if st.tray_added {
        return;
    }
    let mut tip: [u16; 128] = [0; 128];
    for (i, c) in "文件夹备注 - 点击打开主界面".encode_utf16().take(127).enumerate() {
        tip[i] = c;
    }
    let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    nid.cb_size = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hwnd = st.hwnd;
    nid.u_id = 1;
    nid.u_flags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    nid.u_callback_message = WM_TRAY;
    nid.h_icon = st.tray_icon;
    nid.sz_tip = tip;
    st.tray_added = unsafe { Shell_NotifyIconW(NIM_ADD, &nid) } != 0;
}

pub fn tray_remove(st: &mut State) {
    if !st.tray_added {
        return;
    }
    let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    nid.cb_size = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hwnd = st.hwnd;
    nid.u_id = 1;
    unsafe { Shell_NotifyIconW(NIM_DELETE, &nid); }
    st.tray_added = false;
}

pub fn tray_popup_menu(st: &mut State) {
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        let open_w = wide("打开主界面");
        AppendMenuW(menu, 0, TRAY_CMD_OPEN, open_w.as_ptr());
        AppendMenuW(menu, 0x0800, 0, null());
        if hover_is_paused() {
            let rs = format!("恢复悬停卡片（剩余 {}）", pause_remaining_text());
            let rw = wide(&rs);
            AppendMenuW(menu, 0, TRAY_CMD_RESUME, rw.as_ptr());
        } else {
            let p30 = wide("暂停悬停卡片 30 分钟");
            AppendMenuW(menu, 0, TRAY_CMD_PAUSE30, p30.as_ptr());
            let pt = wide("暂停悬停卡片到今天结束");
            AppendMenuW(menu, 0, TRAY_CMD_PAUSE_TODAY, pt.as_ptr());
        }
        let ghost_lbl = if ghost_hint_on() { "无备注轻提示：开" } else { "无备注轻提示：关" };
        let gw = wide(ghost_lbl);
        AppendMenuW(menu, 0, TRAY_CMD_GHOST_TOGGLE, gw.as_ptr());
        AppendMenuW(menu, 0x0800, 0, null());
        let exit_w = wide("退出");
        AppendMenuW(menu, 0, TRAY_CMD_EXIT, exit_w.as_ptr());
        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        SetForegroundWindow(st.hwnd);
        let cmd = TrackPopupMenu(menu, TPM_RIGHTBUTTON | TPM_RETURNCMD, pt.x, pt.y, 0, st.hwnd, null());
        DestroyMenu(menu);
        PostMessageW(st.hwnd, WM_NULL, 0, 0);
        match cmd as usize {
            TRAY_CMD_OPEN => show_main_window(st),
            TRAY_CMD_EXIT => { PostMessageW(st.hwnd, WM_APP_DESTROY, 0, 0); }
            TRAY_CMD_PAUSE30 => {
                let _ = pause_hover_minutes(30);
                let msg = format!("悬停卡片已暂停 30 分钟（剩余 {}），可在托盘菜单恢复", pause_remaining_text());
                st.status = msg.clone();
                st.status_ok = true;
                tray_set_tip(st, &format!("文件夹备注 - 悬停已暂停（{}）", pause_remaining_text()));
            }
            TRAY_CMD_PAUSE_TODAY => {
                let _ = pause_hover_today();
                let msg = format!("悬停卡片已暂停到今天结束（剩余 {}），可在托盘菜单恢复", pause_remaining_text());
                st.status = msg.clone();
                st.status_ok = true;
                tray_set_tip(st, &format!("文件夹备注 - 悬停已暂停（{}）", pause_remaining_text()));
            }
            TRAY_CMD_RESUME => {
                resume_hover();
                st.status = "悬停卡片已恢复".to_string();
                st.status_ok = true;
                tray_set_tip(st, "文件夹备注 - 点击打开主界面");
            }
            TRAY_CMD_GHOST_TOGGLE => {
                let on = !ghost_hint_on();
                set_ghost_hint(on);
                st.status = if on { "已开启无备注轻提示「＋ 备注」".to_string() } else { "已关闭无备注轻提示".to_string() };
                st.status_ok = true;
                st.layout();
                InvalidateRect(st.hwnd, null(), 0);
            }
            _ => {}
        }
    }
}

pub fn tray_set_tip(st: &State, text: &str) {
    if !st.tray_added { return; }
    unsafe {
        let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
        nid.cb_size = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hwnd = st.hwnd;
        nid.u_id = 1;
        nid.u_flags = NIF_TIP;
        let mut tip: [u16; 128] = [0; 128];
        for (i, c) in text.encode_utf16().take(127).enumerate() { tip[i] = c; }
        nid.sz_tip = tip;
        Shell_NotifyIconW(NIM_MODIFY, &nid);
    }
}
