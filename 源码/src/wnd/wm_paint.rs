use core::ptr::null_mut;
use crate::draw_ui::draw_ui;
use crate::glass::{abort_glass_reveal, set_glass_draw, set_target};
use crate::memtrim::ensure_acrylic;
use crate::resize_sync::{flush_drag_gdi, full_client_blit_rect, should_flush_gdi};
use crate::state::State;
use crate::theme::{is_glass_mode, with_gp};
use crate::win32::{BeginPaint, EndPaint, GetClientRect, HWND, IsWindowVisible, PAINTSTRUCT, RECT, SelectClipRgn, UpdateWindow};
use super::config_edits::clip_search_edits_to_reveal;

/// 窗口消息 `WM_PAINT` 处理分支（从 wnd_proc 提取，行为保持不变）
pub(super) fn wm_paint(hwnd: HWND, st: &mut State) -> isize {
            unsafe {
                let mut ps: PAINTSTRUCT = std::mem::zeroed();
                let hdc = BeginPaint(hwnd, &mut ps);
                // 去掉 BeginPaint 的 rcPaint 局部裁剪：draw_ui 始终全量画，BitBlt 必须整块覆盖窗口表面，
                // 否则窗口表面会把上一宽度的旧像素与本次新像素拼在一起（组件跨宽度错位/断开/露白）。
                if !hdc.is_null() { SelectClipRgn(hdc, null_mut()); }
                let mut crc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
                GetClientRect(hwnd, &mut crc);
                let (bx, by, bw, bh) = full_client_blit_rect(crc.right, crc.bottom);
                // 关键不变量：draw_ui 按 st.cw/st.ch 绘制，BitBlt 按 bw/bh 上屏，二者必须完全一致。
                // WM_PAINT 可能早于对应 WM_SIZE 到达（如局部失效/系统补发），不同步会把后备位图里未绘制的
                // 透明(alpha=0)预留列贴到右缘，导致窗口右缘透出背后窗口、按钮位置比真实窗口边缘慢半拍。
                if st.cw != bw || st.ch != bh {
                    st.cw = bw;
                    st.ch = bh;
                    st.layout();
                }
                ensure_acrylic(st);
                // 动画期间尺寸变化（拖拽缩放/DPI 变化）：快照尺寸已不匹配，直接收尾当前扩散并按新尺寸重画
                if st.reveal.active() && !st.reveal.matches(bw, bh) {
                    abort_glass_reveal(st);
                }
                // 同一帧只取一次动画时间：主窗新帧的圆形边界与顶层搜索 EDIT 的裁剪圆必须严格同半径。
                // 若在 EndPaint 后再取 now_ms()，两次取时相差的几毫秒会让 EDIT 比主窗圆超前约 1 帧（快半拍）。
                let reveal_now = if st.reveal.active() { st.now_ms() } else { 0 };

                // 玻璃与不透明共用同一 PArgb 画布、同一绘制管线与同一换肤合成路径，仅材质角色开关不同
                let use_glass = is_glass_mode() && st.acrylic;
                if st.glass.ensure(bw, bh) {
                    // 每次全帧覆写背景、全量绘制、整块提交；不预先清屏，缩放时也不会残留旧布局像素
                    let fresh = st.glass.take_fresh();
                    let was_ready = st.reveal.frame_ready(bw, bh);
                    if fresh || !was_ready {
                        let dib_dc = st.glass.hdc();
                        SelectClipRgn(dib_dc, null_mut());
                        set_target(st.glass.bits(), bw, bh);
                        with_gp(dib_dc, || {
                            set_glass_draw(use_glass);
                            draw_ui(st, dib_dc);
                            set_glass_draw(false);
                        });
                        // 换肤烘焙的搜索 EDIT 像素并进同一张主窗画布：整个画面单表面提交，避免双窗口跨 vblank 错位
                        st.reveal.blit_baked_edits(dib_dc);
                        set_target(null_mut(), 0, 0);
                        // 圆形扩散换肤期间新状态整帧缓存复用，后续帧只做逐行合成 + 单次 BitBlt
                        if st.reveal.active() { st.reveal.mark_frame(bw, bh); }
                    }
                    if st.reveal.active() {
                        if !st.reveal.compose_glass(hdc, &st.glass, bw, bh, reveal_now) {
                            // 合成缓冲分配失败兜底：新帧直接上屏后裁剪贴回旧帧
                            st.glass.upload(hdc, bx, by, bx + bw, by + bh);
                            let _ = st.reveal.blit_old_outside(hdc, bw, bh, reveal_now);
                        }
                    } else {
                        st.glass.upload(hdc, bx, by, bx + bw, by + bh);
                        // 自然收尾帧直接提交缓存的新帧，之后立即归还缓存标记，避免后续重绘继续吃旧帧
                        if was_ready { st.reveal.clear_frame(); }
                    }
                } else {
                    // 画布分配失败的极端兜底：直接画到窗口 DC（此时无 ARGB 目标，自动退回 GDI/GDI+ 普通路径）
                    set_target(null_mut(), 0, 0);
                    with_gp(hdc, || {
                        set_glass_draw(false);
                        draw_ui(st, hdc);
                    });
                }
                EndPaint(hwnd, &ps);
                // 换肤期间先把顶层搜索 EDIT 裁到当前圆内（圆外旧像素已烘焙在旧帧快照里），再同拍刷新。
                // 圆未触及/已全包时裁剪区域不再变化，返回 false，跳过两帧无谓的 EDIT UpdateWindow。
                let mut sync_edits = !st.reveal.active();
                // 已烘焙进主窗新帧时，真实 EDIT 全程空区域隐藏，不再逐帧 SetWindowRgn（无第二表面可错位）；
                // 仅 PrintWindow/隐藏失败回退时才走旧的逐帧按圆裁剪路径。
                if st.reveal.active() && !st.reveal.baked_edits() {
                    sync_edits = clip_search_edits_to_reveal(st, reveal_now);
                }
                if sync_edits {
                    // 原生搜索框子 EDIT 与主帧同拍提交：主帧 BitBlt 完成后立即同步刷一次子框，
                    // 避免子 HWND 走自己的异步 WM_PAINT 慢半拍，在屏幕上形成一帧位置/背景错位。
                    if !st.ov_search.is_null() && IsWindowVisible(st.ov_search) != 0 {
                        UpdateWindow(st.ov_search);
                    }
                    // 设置搜索 EDIT 同样与主帧同拍提交，避免输入文字滞后半拍或残影
                    if !st.settings_search.is_null() && IsWindowVisible(st.settings_search) != 0 {
                        UpdateWindow(st.settings_search);
                    }
                }
                // 拖拽会话内只做 GdiFlush（本地落盘，不等 DWM vsync），避免每帧 DwmFlush 把帧率压到 ~30fps。
                if should_flush_gdi(st.in_size_move) {
                    flush_drag_gdi();
                }
            }
            0
}

