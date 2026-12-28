//! 主窗口实时缩放（拖拽边框改变客户区尺寸）的帧同步与后备缓冲容量策略。
//!
//! 实机屏幕 DC 抓帧定位到的根因：
//! - 宽度每变 1px 就删建整块后备位图，使单次 `WM_SIZE` 处理耗时逼近/超过 DWM 合成周期（60Hz 为 16.6ms），
//!   DWM 只能拿上一帧旧宽度位图按新外框裁切/拉伸呈现，屏幕上按钮右缘相对外框横向跳 10~30px 并伴随闪烁。
//! - 在 `WM_SIZE` 的 `UpdateWindow` 后调用 `ValidateRect`，会把系统缩放循环随后补发的右缘重绘请求一起抹掉，
//!   让未画完的右缘条带留在屏幕上。
//!
//! 方案参考 WezTerm（客户区尺寸未变不重复绘制；`WM_ENTERSIZEMOVE`/`WM_EXITSIZEMOVE` 维护会话并在退出时补最终帧）
//! 与 GDI 双缓冲全帧提交惯例：拖拽帧只 `GdiFlush` 落盘 GDI 命令，绝不在 `WM_PAINT` 每帧调 `DwmFlush` 阻塞等合成器
//! （实测 `DwmFlush` 会把单步拖到 ~31ms，帧率压到 ~30fps 导致内容跟不上光标、右缘慢 1~2 个光标步距跳变）；
//! `DwmFlush` 只在 `WM_EXITSIZEMOVE` 松手后的最终补帧调用一次收口。
//! 本模块集中放纯策略函数与 DWM 薄封装，不持有窗口状态，便于脱离真实窗口做定向单测。

/// 每次 `WM_PAINT` 提交到窗口表面的矩形：恒为整个客户区 `(0, 0, bw, bh)`。
///
/// 为什么不用 `BeginPaint` 的 `ps.rcPaint`：draw_ui 每次按当前 `st.cw/st.ch` 全量画到后备缓冲，
/// 若 `BitBlt` 只贴局部脏区，窗口其余区域会继续保留上一宽度旧布局的像素，造成顶部胶囊与底部按钮
/// 来自不同宽度帧、右缘断开/露白/重叠（稳定帧实测 `rr` 呈离散步长 18px 整数倍跳变正是此现象）。
#[inline]
pub fn full_client_blit_rect(bw: i32, bh: i32) -> (i32, i32, i32, i32) {
    (0, 0, bw.max(1), bh.max(1))
}

/// 客户区尺寸是否真实变化；抵住最小宽度继续拖拽时客户区不变，返回 false 直接跳过重排。
#[inline]
pub fn client_size_changed(client_w: i32, client_h: i32, last_w: i32, last_h: i32) -> bool {
    client_w != last_w || client_h != last_h
}

/// 拖拽尺寸会话内每次上屏后只做轻量 GDI 落盘（不等 DWM vsync，避免拖慢缩放循环帧率）。
#[inline]
pub fn should_flush_gdi(in_size_move: bool) -> bool {
    in_size_move
}

#[inline]
pub fn flush_drag_gdi() {
    unsafe { crate::win32::GdiFlush(); }
}

/// 松手后的最终收口帧：刷新 GDI 并等待 DWM 完成一次合成。
#[inline]
pub fn flush_dwm_frame() {
    unsafe {
        crate::win32::GdiFlush();
        crate::win32::DwmFlush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paint_always_blits_entire_client_not_partial_dirty_rect() {
        assert_eq!(full_client_blit_rect(860, 590), (0, 0, 860, 590));
        assert_eq!(full_client_blit_rect(0, 0), (0, 0, 1, 1));
    }

    #[test]
    fn same_client_size_skips_repaint_at_min_width_clamp() {
        assert!(!client_size_changed(749, 580, 749, 580));
        assert!(client_size_changed(750, 580, 749, 580));
        assert!(client_size_changed(749, 581, 749, 580));
    }

    #[test]
    fn drag_paints_flush_gdi_without_blocking_dwm_vsynch() {
        assert!(should_flush_gdi(true));
        assert!(!should_flush_gdi(false));
    }
}
