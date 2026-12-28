use core::ptr::null;
use crate::actions_kernel::request_destroy;
use crate::consts::{BTN_DARK_MODE, BTN_NAV_BASE, BTN_PLUGIN_BASE, BTN_ROW_AUTOSTART, BTN_ROW_CLOSESAVE, BTN_ROW_EXPLORER, BTN_ROW_GLASS, BTN_ROW_MENU, BTN_ROW_PATH, NAV_GAP, NAV_H, NAV_TOP, TIMER_ANIM};
use crate::state::State;
use crate::theme::{is_dark_mode, is_glass_mode, THEME_PERMILLE};
use crate::ui_types::{BtnKind, Mode, page_index};
use crate::win32::{InvalidateRect, KillTimer};


/// 16ms SetTimer 统一驱动的纯 GDI 动画推进与倒计时到期检查（空闲自动 KillTimer，零常驻开销）
pub fn on_timer_tick(st: &mut State) {
    let now = st.now_ms();
    let raw_dt = if st.last_tick_ms == 0 { 16.0 } else { now.saturating_sub(st.last_tick_ms) as f32 };
    st.last_tick_ms = now;
    let dt_ms = raw_dt.clamp(1.0, 64.0);
    let dt = dt_ms / 1000.0;
    let mut active = false;
    let mut layout_dirty = false;
    let mut repaint = false;
    let mut switches_moving = false;

    // 1) 弹簧开关物理（k=0.24, 阻尼 0.62：滑移带过冲回弹，圆钮宽度随速度拉伸）
    // 声明式开关目标规则表（仅 Mode::Config 收集可见 Row 开关，与原行为完全一致），栈数组缓冲零堆分配
    let mut targets = [(0u32, 0.0f32); 64];
    let mut n_targets = 0usize;
    if st.mode == Mode::Config {
        targets[n_targets] = (BTN_DARK_MODE, if is_dark_mode() { 1.0 } else { 0.0 });
        n_targets += 1;
        for b in &st.buttons {
            if !b.visible || b.kind != BtnKind::Row { continue; }
            let tgt = if (BTN_PLUGIN_BASE..BTN_NAV_BASE).contains(&b.id) {
                st.plugins.get((b.id - BTN_PLUGIN_BASE) as usize).map(|p| if p.on { 1.0 } else { 0.0 })
            } else {
                match b.id {
                    BTN_ROW_EXPLORER => Some(if st.explorer_on { 1.0 } else { 0.0 }),
                    BTN_ROW_MENU => Some(if st.menu_on { 1.0 } else { 0.0 }),
                    BTN_ROW_PATH => Some(if st.path_on { 1.0 } else { 0.0 }),
                    BTN_ROW_CLOSESAVE => Some(if st.close_after_save { 1.0 } else { 0.0 }),
                    BTN_ROW_GLASS => Some(if is_glass_mode() { 1.0 } else { 0.0 }),
                    BTN_ROW_AUTOSTART => Some(if st.autostart_on { 1.0 } else { 0.0 }),
                    _ => None,
                }
            };
            if let Some(t) = tgt { if n_targets < 64 { targets[n_targets] = (b.id, t); n_targets += 1; } }
        }
    }
    let mut settled = [0u32; 64];
    let mut n_settled = 0usize;
    let substeps = ((dt_ms / 5.0).ceil() as usize).max(1);
    let h_dt = dt / substeps as f32;
    for &(id, tgt) in &targets[..n_targets] {
        if let Some(e) = st.sw_phys.get_mut(&id) {
            for _ in 0..substeps {
                let acc = (tgt - e.0) * 484.0 - e.1 * 24.2;
                e.1 += acc * h_dt;
                e.0 += e.1 * h_dt;
            }
            if (tgt - e.0).abs() < 0.003 && e.1.abs() < 0.02 {
                if n_settled < 64 { settled[n_settled] = id; n_settled += 1; }
            } else {
                switches_moving = true;
                active = true;
            }
        }
    }
    for &id in &settled[..n_settled] { st.sw_phys.remove(&id); }
    // 2) PATH 用法抽屉展开/收起
    let drawer_tgt = if st.path_drawer_open { 1.0f32 } else { 0.0f32 };
    if (drawer_tgt - st.path_drawer_prog).abs() > 0.004 {
        let k = 1.0 - (-16.0 * dt).exp();
        st.path_drawer_prog += (drawer_tgt - st.path_drawer_prog) * k;
        layout_dirty = true;
        active = true;
    } else if st.path_drawer_prog != drawer_tgt {
        st.path_drawer_prog = drawer_tgt;
        layout_dirty = true;
        repaint = true;
    }

    // 3) 悬停识别延迟与总开关联动变淡/恢复
    let dim_tgt = if st.explorer_on { 1.0f32 } else { 0.0f32 };
    if (dim_tgt - st.delay_dim).abs() > 0.008 {
        st.delay_dim += (dim_tgt - st.delay_dim) * (1.0 - (-14.0 * dt).exp());
        repaint = true;
        active = true;
    } else if st.delay_dim != dim_tgt {
        st.delay_dim = dim_tgt;
        repaint = true;
    }

    // 4) 插件详情抽屉高度动画
    if st.plugin_detail_idx.is_some() {
        if (1.0 - st.plugin_detail_prog).abs() > 0.008 {
            st.plugin_detail_prog += (1.0 - st.plugin_detail_prog) * (1.0 - (-14.0 * dt).exp());
            layout_dirty = true;
            active = true;
        } else if st.plugin_detail_prog != 1.0 {
            st.plugin_detail_prog = 1.0;
            layout_dirty = true;
        }
    }

    // 5) 侧栏蓝条滑动与页面入场位移
    let nav_tgt_y = st.px(NAV_TOP) as f32 + (page_index(st.page)) as f32 * (st.px(NAV_H) + st.px(NAV_GAP)) as f32 + (st.px(NAV_H) / 2) as f32;
    if st.nav_bar_t < 1.0 {
        st.nav_bar_t = (st.nav_bar_t + dt / 0.24).min(1.0);
        let t = 1.0 - (1.0 - st.nav_bar_t).powi(3);
        st.nav_bar_pos = st.nav_bar_from + (nav_tgt_y - st.nav_bar_from) * t;
        repaint = true;
        if st.nav_bar_t < 1.0 { active = true; }
    } else if (st.nav_bar_pos - nav_tgt_y).abs() > 0.5 {
        st.nav_bar_pos = nav_tgt_y;
        repaint = true;
    }
    if st.page_anim_t < 1.0 {
        st.page_anim_t = (st.page_anim_t + dt / 0.22).min(1.0);
        layout_dirty = true;
        if st.page_anim_t < 1.0 { active = true; }
    }
    if st.ap_ind.t < 1.0 {
        st.ap_ind.t = (st.ap_ind.t + dt / 0.22).min(1.0);
        repaint = true;
        if st.ap_ind.t < 1.0 { active = true; }
    }

    // 6) 删除确认 3 秒倒计时条与超时取消
    if st.del_armed_until != 0 {
        if now >= st.del_armed_until {
            st.del_armed_until = 0;
            st.status = "已取消删除确认（3 秒内未二次确认，备注未删除）".to_string();
            st.status_ok = true;
            layout_dirty = true;
        } else {
            active = true;
            repaint = true; // 倒计时进度条持续刷新
        }
    }

    // 7) 到期后仅重绘一次的短暂反馈状态
    if st.undo_until != 0 && now >= st.undo_until {
        st.undo_until = 0;
        st.undo_text.clear();
        layout_dirty = true;
    }
    if st.rec_flash_until != 0 && now >= st.rec_flash_until {
        st.rec_flash_until = 0;
        st.rec_flash_slot = None;
        st.rec_state = if st.recording.is_some() { 0 } else { st.rec_state };
        st.rec_msg.clear();
        layout_dirty = true;
    }
    if st.sc_reset_until != 0 && now >= st.sc_reset_until { st.sc_reset_until = 0; repaint = true; }
    if st.mcp_copied_until != 0 && now >= st.mcp_copied_until { st.mcp_copied_until = 0; repaint = true; }
    if st.ai_prompt_copied_until != 0 && now >= st.ai_prompt_copied_until { st.ai_prompt_copied_until = 0; repaint = true; }
    if st.ov_copy_until != 0 && now >= st.ov_copy_until { st.ov_copy_until = 0; repaint = true; }
    if st.path_copied_until != 0 && now >= st.path_copied_until { st.path_copied_until = 0; repaint = true; }
    if st.save_anim_until != 0 && now >= st.save_anim_until { st.save_anim_until = 0; repaint = true; }

    // 8) 插件移除撤销条到期收起
    if st.plugin_undo.as_ref().map(|u| u.3 <= now).unwrap_or(false) {
        st.plugin_undo = None;
        layout_dirty = true;
    }

    // 9) 保存打勾动画结束后按 close_after_save 关窗
    if st.close_pending_at != 0 {
        if now >= st.close_pending_at {
            st.close_pending_at = 0;
            if !st.hwnd.is_null() {
                unsafe { KillTimer(st.hwnd, TIMER_ANIM); }
            }
            st.timer_on = false;
            st.sync_hi_res_timer();
            request_destroy(st.hwnd);
            return;
        }
        active = true;
    }

    let perm = THEME_PERMILLE.load(std::sync::atomic::Ordering::Relaxed);
    if perm < 1000 {
        let next = (perm as f32 + dt_ms / 220.0 * 1000.0).min(1000.0).round() as u32;
        THEME_PERMILLE.store(next, std::sync::atomic::Ordering::Relaxed);
        repaint = true;
        if next < 1000 { active = true; }
    }

    // 毛玻璃/深色开关的圆形扩散换肤（临界阻尼弹簧）；完成后释放快照并收尾 Acrylic（关闭玻璃时此时才撤模糊）
    if st.reveal.active() {
        if st.reveal.finished(now) {
            // 正向收尾保留新帧缓存、下一帧直接提交；反向收缩收尾已在内部按最终逻辑主题重画干净整帧
            let painted = crate::glass::finish_glass_reveal(st);
            if !painted { repaint = true; }
        } else {
            active = true;
            repaint = true;
        }
    }

    if st.mode == Mode::Config && st.page == crate::ui_types::Page::Overview && crate::redesign::row_fx::overview_active(now) {
        active = true;
        repaint = true;
    }

    if layout_dirty {
        st.layout();
        // 动画改变行位置时同步刷新悬停命中，避免鼠标不动时悬停框错位
        if st.mouse_x >= 0 && st.mouse_y >= 0 {
            let h = st.hit(st.mouse_x, st.mouse_y);
            st.hover = h;
        }
        repaint = true;
    } else if switches_moving {
        repaint = true;
    }

    if !active {
        unsafe { KillTimer(st.hwnd, TIMER_ANIM); }
        st.timer_on = false;
        st.sync_hi_res_timer();
    }
    if repaint {
        unsafe { InvalidateRect(st.hwnd, null(), 0); }
    }
}

