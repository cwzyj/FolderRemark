//! 圆形扩散换肤统一内核：深色开关与毛玻璃开关共用一条换肤事务管线。
//!
//! 单次切换：抓当前稳态屏幕旧帧 → 主题翻转前置空搜索 EDIT 区域（bRedraw=false）→
//! 翻转主题并重烘焙新主题 EDIT → 临界阻尼弹簧驱动的圆形扩散（光效环带随半径与速度自适应）。
//! 动画进行中再次点击（逻辑目标 atomically 翻到相反值）：**不抓屏、不重画、不重烘焙**，
//! 沿用同一对干净静态帧（圆内=原目标帧、圆外=原稳态快照），只把当前半径作为起点反向收缩
//! （或再次点击时恢复扩张）；每次点击都按最新逻辑目标继续平滑动画，永不硬切丢动画、
//! 不叠加多重圆环、不出现搜索框双表面错位。整轮动画永远只有一份逻辑目标状态与一对静态帧。
//! 后续新增类似皮肤/外观切换，只需提供 `SkinSwitchSpec`、开关圆心取值和两个状态闭包即可接入。

use crate::glass::abort_glass_reveal;
use crate::ui_types::Mode;
use crate::win32::{InvalidateRect, IsWindowVisible, UpdateWindow};
use crate::state::State;

/// 换肤提交模式：`reveal`=圆形扩散/重定向；`retarget`=动画进行中换目标（逻辑状态立即翻转，
/// 系统 DWM/Acrylic 外观延迟到动画收尾同步，避免圆内帧与背景 tint 不同步）。
#[derive(Clone, Copy)]
pub struct SwitchPass {
    pub reveal: bool,
    pub retarget: bool,
}

#[derive(Clone, Copy)]
pub struct SkinSwitchSpec {
    pub switch_id: u32,
    pub require_config: bool,
}

/// 是否允许从干净稳态启动一轮新的圆形扩散（纯函数便于单测）：动画进行中不允许再抓屏启动，
/// 改走同帧反向重定向，保证任何时刻最多只有一对静态帧与一个动画进度。
#[allow(clippy::too_many_arguments)]
pub fn skin_reveal_allowed(
    animate: bool, changed: bool, visible: bool, config_ok: bool, suspended: bool,
    motion: bool, w: i32, h: i32, anim_active: bool,
) -> bool {
    animate && changed && visible && config_ok && !suspended && motion && w > 0 && h > 0 && !anim_active
}

/// 抓切换前屏幕已合成画面作为圆外旧帧（含 Acrylic 模糊与顶层 EDIT 像素），失败回退统一 PArgb 画布快照。
pub fn capture_skin_snapshot(st: &mut State, w: i32, h: i32) -> bool {
    if w <= 0 || h <= 0 { return false; }
    if st.reveal.capture_screen(st.hwnd, w, h) { return true; }
    st.reveal.capture_glass(&st.glass, w, h)
}

#[allow(clippy::too_many_arguments)]
pub fn run_skin_switch<C, S, A>(
    st: &mut State,
    spec: SkinSwitchSpec,
    old: bool,
    on: bool,
    animate: bool,
    center: C,
    apply_state: S,
    after_layout: A,
)
where
    C: Fn(&mut State) -> (f32, f32),
    S: FnOnce(&mut State, SwitchPass),
    A: FnOnce(&mut State, SwitchPass),
{
    let changed = old != on;
    if !changed { return; }
    let visible = !st.hwnd.is_null() && unsafe { IsWindowVisible(st.hwnd) != 0 };
    let (w, h) = (st.cw, st.ch);
    let now = st.now_ms();
    let was_active = st.reveal.active();
    let config_ok = !spec.require_config || st.mode == Mode::Config;
    let motion = crate::ease::motion_enabled();
    let probe = center(st);
    // 同一控件、同一圆心、同一尺寸的动画中点击：单帧对可逆重定向（永远只保留一对静态帧）
    let retarget_ok = was_active && animate && visible && config_ok && !st.render_suspended && motion
        && st.reveal.kind() == spec.switch_id
        && st.reveal.matches(w, h)
        && (st.reveal.center().0 - probe.0).abs() < 1.5
        && (st.reveal.center().1 - probe.1).abs() < 1.5;
    if retarget_ok {
        // 逻辑目标立即翻转；视觉帧不变，只改半径推进方向，动画时长按剩余距离缩短
        let expand = on == st.reveal.inside_on();
        let pass = SwitchPass { reveal: true, retarget: true };
        apply_state(st, pass);
        st.sw_phys.remove(&spec.switch_id);
        st.reveal.retarget(now, expand);
        st.ensure_timer();
        st.layout();
        after_layout(st, pass);
        // 首帧合成已上屏，再从当前半径起算，避免重绘耗时算进动画进度
        st.reveal.restart_clock(st.now_ms());
        return;
    }
    if was_active {
        // 跨控件/尺寸变化等不可重定向场景：干净中止旧动画并按当前逻辑主题重画整帧后再启动新动画
        abort_glass_reveal(st);
        if visible {
            unsafe {
                InvalidateRect(st.hwnd, core::ptr::null(), 0);
                UpdateWindow(st.hwnd);
            }
        }
    }
    let mut reveal = skin_reveal_allowed(
        animate, changed, visible, config_ok,
        st.render_suspended, motion, w, h, false,
    );
    let mut origin = (w as f32 * 0.5, h as f32 * 0.5);
    let radii = [crate::wnd::overview_search_radius(st.scale), crate::wnd::settings_search_radius(st.scale)];
    let mut edits_hidden = false;
    if reveal {
        origin = probe;
        // 关键顺序：① 抓当前稳态屏幕（此时必然没有进行中的扩散，画面是干净的单主题）
        // ② 主题原子翻转前把真实 EDIT 区域置空（bRedraw=false，不触发按新主题重绘）
        // ③ 与窗口表面对齐 ④ 最后才允许 apply_state 翻转主题并重烘焙新主题 EDIT。
        if capture_skin_snapshot(st, w, h) {
            let (hide_ok, hid) = st.reveal.hide_search_edits(st.ov_search, st.settings_search, radii);
            if hide_ok {
                edits_hidden = hid;
                st.reveal.present_old_window(st.hwnd);
            } else {
                reveal = false;
            }
        } else {
            reveal = false;
        }
        if !reveal {
            if st.reveal.active() || st.reveal.popups_clipped() {
                abort_glass_reveal(st);
            }
            st.reveal.release();
            edits_hidden = false;
        }
    }
    let pass = SwitchPass { reveal, retarget: false };
    apply_state(st, pass);
    if animate && changed {
        // 圆形换肤期间开关圆钮直接用终态（整帧缓存），不再单独跑弹簧，避免缓存帧与实时帧不一致
        if reveal {
            st.sw_phys.remove(&spec.switch_id);
        } else if config_ok {
            st.start_switch_anim(spec.switch_id, old);
        }
        st.ensure_timer();
    }
    if reveal {
        st.reveal.start(st.now_ms(), origin.0, origin.1, w, h, spec.switch_id, on, st.scale);
        st.reveal.set_popups_clipped(edits_hidden);
        // 此时 EDIT 已是空区域；WM_PRINTCLIENT 仍按新主题实时整块渲染，随后由主窗单表面上屏。
        st.reveal.bake_search_edits(st.hwnd, st.ov_search, st.settings_search, radii);
    }
    st.layout();
    after_layout(st, pass);
    // 首帧（半径 0 旧快照盖满）已上屏后再起算弹簧时钟（只重锚时间零点，不清当前位移/速度）
    if st.reveal.active() { st.reveal.restart_clock(st.now_ms()); }
}