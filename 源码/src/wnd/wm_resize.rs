use core::ptr::{null, null_mut};
use crate::config::cfg_dword_set;
use crate::consts::{ED_MIN_H, ED_MIN_W, WIN_MIN_H, WIN_MIN_W};
use crate::memtrim::{ensure_acrylic, release_hidden, restore_visible};
use crate::resize_sync::{client_size_changed, flush_dwm_frame};
use crate::state::State;
use crate::ui_types::Mode;
use crate::uiscale;
use crate::win32::{GetClientRect, GetMonitorInfoW, HWND, InvalidateRect, MINMAXINFO, MonitorFromWindow, MONITORINFO, MoveWindow, RECT, SetWindowPos, UpdateWindow};

/// 窗口消息 `WM_DPICHANGED`：跨 DPI 显示器移动（或系统缩放变化）时按系统建议矩形重排并重建字体。
pub(super) fn wm_dpichanged(hwnd: HWND, wp: usize, lp: isize, st: &mut State) -> isize {
    unsafe {
        let dpi = (wp & 0xFFFF) as u32;
        if lp != 0 {
            let target = *(lp as *const RECT);
            let nw = (target.right - target.left).max(1);
            let nh = (target.bottom - target.top).max(1);
            let sc = if dpi > 0 {
                uiscale::scale_for_point(target.left + nw / 2, target.top + nh / 2, dpi)
            } else {
                uiscale::scale_for_hwnd(hwnd)
            };
            st.apply_ui_scale(sc);
            SetWindowPos(hwnd, null_mut(), target.left, target.top, nw, nh, 0x0004 /*SWP_NOZORDER*/ | 0x0010 /*SWP_NOACTIVATE*/);
        } else {
            let sc = uiscale::scale_for_hwnd(hwnd);
            st.apply_ui_scale(sc);
        }
        let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        GetClientRect(hwnd, &mut rc);
        let nw = rc.right.max(1);
        let nh = rc.bottom.max(1);
        if client_size_changed(nw, nh, st.cw, st.ch) {
            st.cw = nw;
            st.ch = nh;
            st.layout();
            if st.mode == Mode::Editor && !st.edit.is_null() {
                let er = st.editor_edit;
                MoveWindow(st.edit, er.left, er.top, er.right - er.left, er.bottom - er.top, 0);
                InvalidateRect(st.edit, null(), 0);
            }
        }
        ensure_acrylic(st);
        InvalidateRect(hwnd, null(), 0);
        UpdateWindow(hwnd);
    }
    0
}

/// 窗口消息 `WM_GETMINMAXINFO` 处理分支（从 wnd_proc 提取，行为保持不变）
pub(super) fn wm_getminmaxinfo(hwnd: HWND, lp: isize, st: &mut State) -> isize {
            unsafe {
                let mmi = &mut *(lp as *mut MINMAXINFO);
                if st.mode == Mode::Editor {
                    mmi.pt_min_track_size.x = (ED_MIN_W * st.scale).round() as i32;
                    mmi.pt_min_track_size.y = (ED_MIN_H * st.scale).round() as i32;
                } else {
                    mmi.pt_min_track_size.x = (WIN_MIN_W * st.scale).round() as i32;
                    mmi.pt_min_track_size.y = (WIN_MIN_H * st.scale).round() as i32;
                }
                // 最大化与最大拖拽尺寸贴合当前显示器工作区（避免压任务栏/越出屏幕）
                let hm = MonitorFromWindow(hwnd, 2);
                if !hm.is_null() {
                    let mut mi = MONITORINFO {
                        cb_size: std::mem::size_of::<MONITORINFO>() as u32,
                        rc_monitor: RECT { left: 0, top: 0, right: 0, bottom: 0 },
                        rc_work: RECT { left: 0, top: 0, right: 0, bottom: 0 },
                        dw_flags: 0,
                    };
                    if GetMonitorInfoW(hm, &mut mi) != 0 {
                        mmi.pt_max_position.x = mi.rc_work.left;
                        mmi.pt_max_position.y = mi.rc_work.top;
                        mmi.pt_max_size.x = mi.rc_work.right - mi.rc_work.left;
                        mmi.pt_max_size.y = mi.rc_work.bottom - mi.rc_work.top;
                        mmi.pt_max_track_size.x = mi.rc_work.right - mi.rc_work.left;
                        mmi.pt_max_track_size.y = mi.rc_work.bottom - mi.rc_work.top;
                    }
                }
            }
            0
}

/// 窗口消息 `WM_SIZE` 处理分支（从 wnd_proc 提取，行为保持不变）
pub(super) fn wm_size(hwnd: HWND, wp: usize, st: &mut State) -> isize {
            if wp == 1 {
                // 最小化（包括最小化到任务栏/托盘）：统一释放渲染缓冲、派生缓存并收缩工作集
                st.in_size_move = false;
                st.sync_hi_res_timer();
                release_hidden(st);
            } else {
                restore_visible(st);
                // 最小化恢复时客户区尺寸可能没变，不会进入下面的尺寸变化分支；这里主动同步一次搜索框显隐
                if st.mode == Mode::Config {
                    crate::redesign::sync_overview_search_box(st);
                }
                unsafe {
                    let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
                    GetClientRect(hwnd, &mut rc);
                    let nw = rc.right.max(1);
                    let nh = rc.bottom.max(1);
                    if client_size_changed(nw, nh, st.cw, st.ch) {
                        st.cw = nw;
                        st.ch = nh;
                        st.layout();
                        if st.mode == Mode::Editor && !st.edit.is_null() {
                            let er = st.editor_edit;
                            // 拖动缩放期间异步失效子 EDIT，避免同步重绘造成闪白
                            MoveWindow(st.edit, er.left, er.top, er.right - er.left, er.bottom - er.top, 0);
                            InvalidateRect(st.edit, null(), 0);
                        }
                    }
                    ensure_acrylic(st);
                    // 每次都全量失效并同步提交完整一帧：WM_PAINT 内不裁剪 BitBlt，保证窗口表面不会残留上一宽度的局部像素。
                    // 绝不在 UpdateWindow 后调用 ValidateRect（会抹掉系统缩放循环随后补发的重绘请求）。
                    InvalidateRect(hwnd, null(), 0);
                    UpdateWindow(hwnd);
                }
            }
            0
}

/// 窗口消息 `WM_EXITSIZEMOVE` 处理分支（从 wnd_proc 提取，行为保持不变）
pub(super) fn wm_exitsizemove(hwnd: HWND, st: &mut State) -> isize {
            st.in_size_move = false;
            st.sync_hi_res_timer();
            unsafe {
                let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
                GetClientRect(hwnd, &mut rc);
                let lw = ((rc.right as f32 / st.scale).round() as u32).max(320);
                let lh = ((rc.bottom as f32 / st.scale).round() as u32).max(240);
                if st.mode == Mode::Editor {
                    cfg_dword_set("EdWinW", lw);
                    cfg_dword_set("EdWinH", lh);
                } else if st.mode == Mode::Config {
                    cfg_dword_set("MainWinW", lw);
                    cfg_dword_set("MainWinH", lh);
                }
                // 松手结束时补齐最终客户区尺寸的精确一帧并同步 DWM，确保静止画面与外框完全一致
                let nw = rc.right.max(1);
                let nh = rc.bottom.max(1);
                if client_size_changed(nw, nh, st.cw, st.ch) {
                    st.cw = nw;
                    st.ch = nh;
                    st.layout();
                    if st.mode == Mode::Editor && !st.edit.is_null() {
                        let er = st.editor_edit;
                        MoveWindow(st.edit, er.left, er.top, er.right - er.left, er.bottom - er.top, 0);
                        InvalidateRect(st.edit, null(), 0);
                    }
                }
                ensure_acrylic(st);
                InvalidateRect(hwnd, null(), 0);
                UpdateWindow(hwnd);
                flush_dwm_frame();
            }
            0
}

