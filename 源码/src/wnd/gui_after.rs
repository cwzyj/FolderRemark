use core::ptr::null_mut;
use std::sync::atomic::Ordering;
use crate::activefolder::rebind_active_hotkey;
use crate::consts::{EM_SETSEL, SW_SHOW};
use crate::hover::{HOVER_NOTE_ON, start_hover_card_worker};
use crate::memtrim::release_hidden;
use crate::noteindex::refresh_note_index_async;
use crate::pinboard::restore_pinned_windows;
use crate::plugins::plugin_start_enabled;
use crate::quickpick::{rebind_quick_hotkey, start_double_ctrl_hook};
use crate::state::State;
use crate::ui_types::Mode;
use crate::win32::{DispatchMessageW, GdiplusShutdown, GetMessageW, GetWindowTextLengthW, HWND, InvalidateRect, MSG, SendMessageW, SetFocus, SetForegroundWindow, ShowWindow, TranslateMessage, UpdateWindow};


/// 窗口创建完成后的显示、托盘/插件/悬停卡后台启动与消息循环。
pub(super) unsafe fn run_gui_after_create(hwnd: HWND, raw: *mut State, mode: Mode, start_hidden: bool, gp_token: usize) {
        if mode == Mode::Editor {
            ShowWindow(hwnd, SW_SHOW);
            UpdateWindow(hwnd);
            if !(*raw).edit.is_null() {
                let ed = (*raw).edit;
                SetFocus(ed);
                // 光标放到已有备注末尾，方便继续补充
                let tlen = GetWindowTextLengthW(ed);
                SendMessageW(ed, EM_SETSEL, tlen as usize, tlen as isize);
            }
        } else if !start_hidden {
            ShowWindow(hwnd, SW_SHOW);
            // 主窗可见后再按显隐状态同步顶层搜索 EDIT（隐藏自启路径不调用这里，搜索框保持隐藏）
            if mode == Mode::Config {
                (*raw).layout();
                InvalidateRect(hwnd, null_mut(), 0);
            }
            UpdateWindow(hwnd);
            SetForegroundWindow(hwnd);
            // 本地定制版：启动不自动联网检查上游更新，更新检查仅由设置页按钮手动触发
        } else {
            // 自启隐藏常驻托盘：不挂 Acrylic、释放初始缓存并回收工作集
            release_hidden(&mut *raw);
        }
        if mode == Mode::Config {
            // 已开启插件移到后台线程拉起，避免同步 CreateProcess 阻塞首屏（--startup 隐藏启动同样立即拉起）
            std::thread::spawn(plugin_start_enabled);
            HOVER_NOTE_ON.store((*raw).explorer_on, Ordering::SeqCst);
            start_hover_card_worker();
            rebind_quick_hotkey(hwnd, (*raw).sc_quick);
            rebind_active_hotkey(hwnd, (*raw).sc_active);
            start_double_ctrl_hook();
            restore_pinned_windows();
            let hval = hwnd as usize;
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(250));
                refresh_note_index_async(hval, true);
            });
        }

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        GdiplusShutdown(gp_token);
        // 进程退出，资源交给系统回收
        let _ = raw;
}
