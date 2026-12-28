//! 内存生命周期统一入口（隐藏托盘 / 最小化 / 恢复显示）。
//!
//! 约定（新增功能必须遵守，避免后续更新各自为政或回归内存）：
//! 1. 大块/可重建缓冲（位图、DIB 画布、纹理、筛选结果、派生列表等）一律惰性创建，
//!    并把释放逻辑挂到 `release_render_buffers` 或 `trim_transient_caches`；
//! 2. 窗口隐藏/最小化只调用 `release_hidden(st)`（同时显式隐藏归属主窗的顶层搜索 EDIT），
//!    恢复显示只调用 `restore_visible(st)`；
//! 3. WM_PAINT 必须容忍缓冲为空并在需要时重建；恢复显示后首次绘制前重新挂上 Acrylic；
//! 4. 常驻核心索引（NOTE_INDEX）保留以保证托盘态快捷搜索即时，其余派生缓存可清空重建。

use crate::consts::SW_HIDE;
use crate::glass::{apply_acrylic, clear_text_snapshot};
use crate::noteindex::trim_note_caches;
use crate::quickpick::trim_quick_cache;
use crate::state::State;
use crate::theme::{clear_theme_caches, is_glass_mode};
use crate::win32::{GetCurrentProcess, GetProcessHeap, HeapCompact, IsWindowVisible, SetProcessWorkingSetSize, ShowWindow};
use crate::overview_data::trim_overview_caches;

/// 释放窗口渲染缓冲（统一 PArgb 画布）；隐藏/最小化后由 WM_PAINT 按需重建。
pub fn release_render_buffers(st: &mut State) {
    st.glass.release_canvas();
    // 圆形扩散快照：若在「关闭玻璃」动画中途隐藏，需同步撤掉本应延迟撤掉的 Acrylic；
    // 被圆形裁剪过的顶层搜索 EDIT 先恢复完整圆角，避免下次打开仍是裁剪态。
    let reveal_was_active = st.reveal.active();
    let clipped = st.reveal.take_popups_clipped();
    st.reveal.release();
    if clipped { crate::wnd::restore_search_edit_regions(st); }
    if reveal_was_active && !is_glass_mode() && !st.hwnd.is_null() {
        crate::glass::disable_acrylic(st.hwnd);
        st.acrylic = false;
    }
}

/// 释放可重建的派生缓存：主题 GDI/GDI+ 对象、统计/体检/快捷搜索派生表。
pub fn trim_transient_caches() {
    clear_theme_caches();
    clear_text_snapshot();
    trim_note_caches();
    trim_overview_caches();
    trim_quick_cache();
}

fn compact_and_trim_working_set() {
    unsafe {
        let heap = GetProcessHeap();
        if !heap.is_null() { HeapCompact(heap, 0); }
        SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}

/// 让系统回收本进程工作集页：先合并默认堆空闲块，再收缩工作集。只在窗口不可见/最小化时调用。
pub fn trim_working_set() {
    compact_and_trim_working_set();
}

/// 可见态后台大任务（如首次索引扫描）完成后的轻量回收：归还工作集与临时文字快照，不清主题缓存避免下一帧重建卡顿。
pub fn trim_after_bulk_scan() {
    clear_text_snapshot();
    compact_and_trim_working_set();
}

/// 隐藏/最小化到托盘：释放渲染缓冲与派生缓存并归还工作集。
/// 注：系统 Acrylic 状态保留不撤（撤掉再重挂不会降低私有提交，反而可能残留合成表面）；
/// 隐藏/最小化后窗口不参与合成，仅回收画布与缓存即可。仅隐藏自启首次显示时由 ensure_acrylic 挂载。
pub fn release_hidden(st: &mut State) {
    // 顶层搜索 EDIT 不会随主窗隐藏/最小化自动消失，所有隐藏入口统一在这里收口
    unsafe {
        if !st.ov_search.is_null() { ShowWindow(st.ov_search, SW_HIDE); }
        if !st.settings_search.is_null() { ShowWindow(st.settings_search, SW_HIDE); }
    }
    st.settings_search_open = false;
    release_render_buffers(st);
    trim_transient_caches();
    trim_working_set();
    st.render_suspended = true;
}

/// 恢复显示：只解除挂起标记，画布由 WM_PAINT 惰性重建，Acrylic 由 ensure_acrylic 在可见后挂载。
pub fn restore_visible(st: &mut State) {
    if st.render_suspended { st.render_suspended = false; }
}

/// 窗口可见且开启毛玻璃但 Acrylic 尚未挂载时补挂（隐藏自启首次显示 / 最小化恢复）。
pub fn acrylic_attach_allowed(st: &State) -> bool {
    if st.hwnd.is_null() || st.render_suspended { return false; }
    unsafe { IsWindowVisible(st.hwnd) != 0 }
}

pub fn ensure_acrylic(st: &mut State) {
    if st.acrylic || !acrylic_attach_allowed(st) || !is_glass_mode() { return; }
    st.acrylic = apply_acrylic(st.hwnd);
}
