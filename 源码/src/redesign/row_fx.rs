//! 列表行 hover/选中淡入：按行独立 Tween，可中途改目标从当前值接续；首次出现直接到目标值不闪。
//! 总览列表用线程局部实例，快捷搜索浮窗在 QPState 内各自持有一份。

use std::cell::RefCell;
use std::collections::HashMap;
use crate::ease::{motion_enabled, out_cubic};

#[derive(Clone, Copy)]
struct Chan { from: f32, to: f32, start: u64, dur: u64 }

impl Chan {
    fn new(v: f32) -> Self { Self { from: v, to: v, start: 0, dur: 0 } }
    fn value(&self, now: u64) -> f32 {
        if self.dur == 0 || now >= self.start.saturating_add(self.dur) {
            return self.to;
        }
        let t = now.saturating_sub(self.start) as f32 / self.dur as f32;
        self.from + (self.to - self.from) * out_cubic(t)
    }
    fn target(&mut self, to: f32, now: u64, dur: u64) {
        if (self.to - to).abs() < 0.001 { return; }
        self.from = self.value(now);
        self.to = to;
        self.start = now;
        self.dur = dur;
    }
    fn active(&self, now: u64) -> bool {
        // 结束后多保留一个短窗口，保证最后一帧以目标值重绘后再停表
        self.dur > 0 && (self.to - self.from).abs() > 0.001 && now < self.start.saturating_add(self.dur).saturating_add(32)
    }
}

#[derive(Clone, Copy)]
struct Entry { sel: Chan, hov: Chan, seen: u64 }

pub struct RowFx { map: HashMap<u64, Entry> }

impl Default for RowFx {
    fn default() -> Self { Self::new() }
}

impl RowFx {
    pub fn new() -> Self { Self { map: HashMap::new() } }

    /// 观测一行当前选中/悬停状态，返回 (选中透明度, 悬停透明度)。
    pub fn observe(&mut self, key: u64, selected: bool, hovered: bool, now: u64) -> (f32, f32) {
        let dur = if motion_enabled() { 130 } else { 0 };
        let sel_to = if selected { 1.0 } else { 0.0 };
        let hov_to = if hovered { 1.0 } else { 0.0 };
        let e = self.map.entry(key).or_insert_with(|| Entry {
            sel: Chan::new(sel_to),
            hov: Chan::new(hov_to),
            seen: now,
        });
        e.sel.target(sel_to, now, dur);
        e.hov.target(hov_to, now, dur);
        e.seen = now;
        let out = (e.sel.value(now), e.hov.value(now));
        if self.map.len() > 96 {
            let keep_after = now.saturating_sub(600);
            self.map.retain(|_, ent| ent.seen >= keep_after || ent.sel.active(now) || ent.hov.active(now));
        }
        out
    }

    pub fn active(&self, now: u64) -> bool {
        self.map.values().any(|e| e.sel.active(now) || e.hov.active(now))
    }

    pub fn reset(&mut self) { self.map.clear(); }
}

thread_local! {
    static OVERVIEW_FX: RefCell<RowFx> = RefCell::new(RowFx::new());
}

/// 总览列表行 key：view 0 备注列表 / 1 撤销中心 / 2 历史时间线。
pub fn observe_overview(view: u8, idx: usize, selected: bool, hovered: bool, now: u64) -> (f32, f32) {
    let key = ((view as u64) << 40) | (idx as u64);
    OVERVIEW_FX.with(|c| c.borrow_mut().observe(key, selected, hovered, now))
}

pub fn overview_active(now: u64) -> bool {
    OVERVIEW_FX.with(|c| c.borrow().active(now))
}

