//! 毛玻璃模式切换入口：圆形扩散与中断恢复由统一换肤内核 `run_skin_switch` 承担。

use crate::config::cfg_dword_set;
use crate::consts::{BTN_ROW_GLASS, WM_APP_GLASS};
use crate::glass::apply_acrylic;
use crate::memtrim::acrylic_attach_allowed;
use crate::state::State;
use crate::theme::{GLASS_MODE, is_glass_mode};
use crate::win32::{FindWindowExW, InvalidateRect, PostMessageW, UpdateWindow, wide};
use crate::actions_kernel::{run_skin_switch, SkinSwitchSpec, SwitchPass};

pub fn set_glass_mode(st: &mut State, on: bool, persist: bool, animate: bool) {
    let old = is_glass_mode();
    run_skin_switch(
        st,
        SkinSwitchSpec { switch_id: BTN_ROW_GLASS, require_config: false },
        old,
        on,
        animate,
        |s: &mut State| s.glass_toggle_center(),
        |_s: &mut State, _pass: SwitchPass| {
            GLASS_MODE.store(on, std::sync::atomic::Ordering::Relaxed);
            if persist {
                cfg_dword_set("GlassMode", if on { 1 } else { 0 });
            }
        },
        |s: &mut State, pass: SwitchPass| {
            let reveal = pass.reveal;
            unsafe {
                if !s.hwnd.is_null() {
                    if pass.retarget {
                        // 动画中重定向：沿用同一对静态帧，只按最新逻辑目标改推进方向；系统 Acrylic 状态
                        // 保持圆内帧对应状态不变，待动画收尾（见 finish_glass_reveal/sync_system_theme）再对齐。
                        InvalidateRect(s.hwnd, std::ptr::null(), 0);
                        UpdateWindow(s.hwnd);
                    } else if reveal {
                        if on {
                            // 开启玻璃：旧快照是不透明非玻璃整帧，按当前主题挂 Acrylic tint 后画首帧
                            let ok = acrylic_attach_allowed(s) && apply_acrylic(s.hwnd);
                            s.acrylic = ok;
                            InvalidateRect(s.hwnd, std::ptr::null(), 0);
                            UpdateWindow(s.hwnd);
                        } else {
                            // 关闭玻璃：动画期间保留 Acrylic，等圆形铺满全窗后再在收尾时撤掉
                            InvalidateRect(s.hwnd, std::ptr::null(), 0);
                            UpdateWindow(s.hwnd);
                        }
                    } else {
                        // 兜底路径（无动画/无快照/系统关闭动画）：维持原有立即切换行为
                        let ok = if on {
                            acrylic_attach_allowed(s) && apply_acrylic(s.hwnd)
                        } else {
                            // 关闭玻璃可以在隐藏态执行，确保不会遗留 DWM Acrylic 表面。
                            apply_acrylic(s.hwnd)
                        };
                        s.acrylic = on && ok;
                        InvalidateRect(s.hwnd, std::ptr::null(), 0);
                        UpdateWindow(s.hwnd);
                    }
                } else {
                    s.acrylic = false;
                    s.reveal.release();
                }
            }
        },
    );
}

pub fn toggle_glass(st: &mut State) {
    let next = !is_glass_mode();
    st.status = if next {
        "已开启毛玻璃半透明界面".to_string()
    } else {
        "已关闭毛玻璃半透明界面".to_string()
    };
    st.status_ok = true;
    set_glass_mode(st, next, true, true);
    // 同步刷新同进程/其它进程打开的编辑小窗，主界面背景快照各自更新
    unsafe {
        for cls_name in ["FolderRemarkMainWnd", "FolderRemarkEditorWnd"] {
            let wc = wide(cls_name);
            let mut h = FindWindowExW(std::ptr::null_mut(), std::ptr::null_mut(), wc.as_ptr(), std::ptr::null());
            while !h.is_null() {
                if h != st.hwnd { PostMessageW(h, WM_APP_GLASS, if next { 1 } else { 0 }, 0x474C_4153); }
                h = FindWindowExW(std::ptr::null_mut(), h, wc.as_ptr(), std::ptr::null());
            }
        }
    }
}
