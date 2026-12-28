use core::ptr::null;
use crate::uiscale;
use crate::consts::{BTN_CANCEL, BTN_CHROME_CLOSE, BTN_CHROME_MIN, BTN_COPY_ED_PATH, BTN_DARK_MODE, BTN_DELETE, BTN_ED_HIST_BASE, BTN_ED_LINK_ADD, BTN_ED_LINK_OPEN_BASE, BTN_ED_ROLLBACK, BTN_ED_UNDO, BTN_ROW_GLASS, BTN_SAVE, CHROME_BTN_H, CHROME_BTN_W, CONTENT_PAD_X, SWITCH_H, SWITCH_W, TIMER_ANIM};
use crate::editor::ed_hist_chip_label;
use crate::modcfg::mod_is_hidden;
use crate::state::State;
use crate::ui_types::{Btn, BtnKind, Mode};
use crate::ui_widgets::est_text_px;
use crate::win32::{RECT, SetTimer};

impl State {
    pub fn px(&self, v: f32) -> i32 { (v * self.scale).round() as i32 }

    /// 当前窗口逻辑宽度（物理像素 ÷ 有效缩放）。
    pub fn logical_w(&self) -> f32 { self.cw as f32 / self.scale.max(0.01) }

    pub fn sidebar_logical_w(&self) -> f32 {
        if self.mode == Mode::Config { uiscale::sidebar_logical_w(self.logical_w()) } else { 0.0 }
    }

    pub fn sidebar_px(&self) -> i32 { self.px(self.sidebar_logical_w()) }

    /// 全应用统一的内容区原点/宽度，任何页面不得直接用 SIDEBAR_W 自行推算。
    pub fn content_x(&self) -> i32 { self.px(self.sidebar_logical_w() + CONTENT_PAD_X) }

    pub fn content_w(&self) -> i32 { (self.cw - self.content_x() - self.px(CONTENT_PAD_X)).max(self.px(200.0)) }

    pub fn now_ms(&self) -> u64 { self.t0.elapsed().as_millis() as u64 }

    pub fn ensure_timer(&mut self) {
        if !self.timer_on && !self.hwnd.is_null() {
            unsafe { SetTimer(self.hwnd, TIMER_ANIM, 16, null()); }
            self.timer_on = true;
            self.sync_hi_res_timer();
        }
    }

    /// 按需持有 1ms 系统计时器精度：只在 16ms 动画计时器或原生拖拽缩放进行时开启，其余时间释放。
    pub fn sync_hi_res_timer(&mut self) {
        let need = self.timer_on || self.in_size_move;
        if self.hi_res_timer == need { return; }
        self.hi_res_timer = need;
        if need {
            crate::hi_res_timer::acquire();
        } else {
            crate::hi_res_timer::release();
        }
    }

    pub fn start_switch_anim(&mut self, id: u32, from_on: bool) {
        // 参考 DawnUI「可打断弹簧」思路：动画进行中再次点击时保留当前位置与速度，只改目标值，
        // 中途折返不重启、不顿挫；只有已静止（不在表里）才用当前布尔态作为起始点
        self.sw_phys.entry(id).or_insert((if from_on { 1.0 } else { 0.0 }, 0.0));
        self.ensure_timer();
    }

    pub fn switch_visual(&self, id: u32, on: bool) -> (f32, f32) {
        match self.sw_phys.get(&id) {
            Some(&(p, v)) => (p, v),
            None => (if on { 1.0 } else { 0.0 }, 0.0),
        }
    }

    /// 毛玻璃开关在客户区内的中心点：与设置页行卡片共用 `ROW_PAD_X` 右内边距规则，禁止再写死旧的 2px。
    /// 找不到可见开关行（如非设置页/行已滚出视口）时回退到窗口中心。
    pub fn glass_toggle_center(&self) -> (f32, f32) {
        for b in self.buttons.iter().rev() {
            if b.visible && b.id == BTN_ROW_GLASS && b.kind == BtnKind::Row {
                let row = RECT { left: b.x, top: b.y, right: b.x + b.w, bottom: b.y + b.h };
                return glass_toggle_center_for(row, self.scale);
            }
        }
        (self.cw as f32 * 0.5, self.ch as f32 * 0.5)
    }

    /// 侧栏深色模式开关在客户区内的中心点：与 `shell::draw_sidebar` 共用 `dark_mode_switch_rect_for` 同一矩形。
    /// 找不到可见开关行（如编辑小窗/窗口隐藏）时回退到窗口中心。
    pub fn dark_mode_toggle_center(&self) -> (f32, f32) {
        for b in self.buttons.iter().rev() {
            if b.visible && b.id == BTN_DARK_MODE {
                let row = RECT { left: b.x, top: b.y, right: b.x + b.w, bottom: b.y + b.h };
                return dark_mode_toggle_center_for(row, self.scale);
            }
        }
        (self.cw as f32 * 0.5, self.ch as f32 * 0.5)
    }

    pub fn layout(&mut self) {
        // 动画期间 layout 可能重建按钮列表：先按按钮 ID 记录按下/悬停项，重建后恢复对应下标，
        // 避免下标漂移导致「按下 A 按钮、抬起命中 B 按钮」或点击丢失
        let pressed_id = self.pressed.and_then(|i| self.buttons.get(i)).map(|b| b.id);
        let hover_id = self.hover.and_then(|i| self.buttons.get(i)).map(|b| b.id);
        self.layout_inner();
        self.pressed = pressed_id.and_then(|id| self.buttons.iter().position(|b| b.id == id));
        self.hover = hover_id.and_then(|id| self.buttons.iter().position(|b| b.id == id));
    }

    pub fn layout_inner(&mut self) {
        self.buttons.clear();
        let w = self.cw;
        let h = self.ch;
        let now = self.now_ms();
        // 右上角窗口按钮（自绘标题栏）：最小化 / 关闭（避开顶部 9px 与四角 13px 缩放热区）
        let cbw = self.px(CHROME_BTN_W);
        let cbh = self.px(CHROME_BTN_H);
        let close_x = w - self.px(12.0) - cbw;
        let min_x = close_x - self.px(4.0) - cbw;
        let cy = self.px(10.0);
        self.buttons.push(Btn { x: min_x, y: cy, w: cbw, h: cbh, id: BTN_CHROME_MIN, label: "min", kind: BtnKind::Chrome, visible: true });
        self.buttons.push(Btn { x: close_x, y: cy, w: cbw, h: cbh, id: BTN_CHROME_CLOSE, label: "close", kind: BtnKind::Chrome, visible: true });

        // 新版主界面（Config 模式）统一走 redesign：侧栏、六页与滚动均由同一套布局生成
        if self.mode == Mode::Config {
            crate::redesign::layout_main(self);
            return;
        }

        if self.mode == Mode::Editor {
            // 紧凑排版：默认 420×272、最小 384×240；辅助行 22px 控件 + 5px 间距，自底向上锚定
            let cx = self.px(14.0);
            let cw = w - self.px(28.0);
            let btn_h = self.px(28.0);
            let btn_y = h - self.px(10.0) - btn_h;
            let card_top = self.px(62.0);
            let links_vis = !mod_is_hidden("ed_links");
            let hist_vis = !mod_is_hidden("ed_history");
            let rb_vis = !mod_is_hidden("ed_rollback");
            // 历史模块隐藏但回滚按钮开启时，仍保留独立行位，避免「回滚上次」与「+ 关联」重叠
            let hist_row_vis = hist_vis || rb_vis;

            let links_top = btn_y - self.px(32.0);
            let hist_top = if links_vis { links_top - self.px(27.0) } else { links_top };
            let aux_above = if hist_row_vis { hist_top } else if links_vis { links_top } else { btn_y - self.px(10.0) };
            let card_bottom = (aux_above - self.px(6.0)).max(card_top + self.px(64.0));
            self.editor_card = RECT { left: cx, top: card_top, right: cx + cw, bottom: card_bottom };
            // 输入框下方留 22px 底条，集中放状态文字 / 5秒撤销 / 字数进度，省掉外部独立状态行
            self.editor_edit = RECT {
                left: self.editor_card.left + self.px(10.0),
                top: self.editor_card.top + self.px(9.0),
                right: self.editor_card.right - self.px(10.0),
                bottom: (self.editor_card.bottom - self.px(23.0)).max(self.editor_card.top + self.px(34.0)),
            };
            // 路径行右侧「复制」文字链接：整行位于窗口控制按钮（底边 px(38)）下方，与关闭/最小化键零重叠
            self.buttons.push(Btn {
                x: w - self.px(14.0) - self.px(38.0), y: self.px(40.0), w: self.px(38.0), h: self.px(18.0),
                id: BTN_COPY_ED_PATH, label: "复制", kind: BtnKind::Link, visible: true,
            });
            // 输入卡底条右侧：5 秒撤销链接（与字数统计并排）
            let footer_right = self.editor_card.right - self.px(10.0);
            self.buttons.push(Btn {
                x: footer_right - self.px(56.0) - self.px(4.0) - self.px(38.0), y: card_bottom - self.px(21.0), w: self.px(38.0), h: self.px(16.0),
                id: BTN_ED_UNDO, label: "撤销", kind: BtnKind::Link, visible: self.undo_until > now,
            });

            // 关联行：22px 高紧凑按钮，「+ 关联」靠右
            if links_vis {
                let add_w = self.px(56.0);
                let add_x = cx + cw - add_w;
                let lbl_w = self.px(32.0);
                let mut lx = cx + lbl_w;
                let nlinks = self.ed_links_parsed.len().min(2);
                for j in 0..nlinks {
                    let bw = self.px(64.0);
                    if lx + bw > add_x - self.px(6.0) { break; }
                    self.buttons.push(Btn { x: lx, y: links_top, w: bw, h: self.px(22.0), id: BTN_ED_LINK_OPEN_BASE + j as u32, label: "打开关联", kind: BtnKind::Custom, visible: true });
                    lx += bw + self.px(5.0);
                }
                self.buttons.push(Btn { x: add_x, y: links_top, w: add_w, h: self.px(22.0), id: BTN_ED_LINK_ADD, label: "+ 关联", kind: BtnKind::Secondary, visible: true });
            }
            // 历史/常用胶囊与「回滚上次」：22px 高紧凑胶囊
            let row_y = hist_top;
            let right_edge = cx + cw;
            if rb_vis {
                self.buttons.push(Btn { x: right_edge - self.px(64.0), y: row_y, w: self.px(64.0), h: self.px(22.0), id: BTN_ED_ROLLBACK, label: "回滚上次", kind: BtnKind::Link, visible: true });
            }
            if hist_vis {
                let lbl_w = self.px(68.0);
                let mut hx = cx + lbl_w;
                let chip_h = self.px(22.0);
                let max_right = if rb_vis { right_edge - self.px(70.0) } else { right_edge };
                for j in 0..self.ed_hist_chips.len().min(3) {
                    // 胶囊宽度 = 实测估算文本宽 + 左右固定内边距（各 9px），绘制时也按同一文本串与内边距排版
                    let lbl = ed_hist_chip_label(&self.ed_hist_chips[j]);
                    let text_w = est_text_px(&lbl, 11.5).ceil() as i32;
                    let bw = (self.px(text_w as f32 + 18.0)).min(self.px(122.0)).max(self.px(54.0));
                    if hx + bw > max_right { break; }
                    self.buttons.push(Btn { x: hx, y: row_y, w: bw, h: chip_h, id: BTN_ED_HIST_BASE + j as u32, label: "历史/常用", kind: BtnKind::Custom, visible: true });
                    hx += bw + self.px(6.0);
                }
            }

            let bw_del = self.px(86.0);
            let bw_save = self.px(72.0);
            let bw_cancel = self.px(60.0);
            let x_save = cx + cw - bw_save;
            let x_cancel = x_save - self.px(6.0) - bw_cancel;
            self.buttons.push(Btn { x: cx, y: btn_y, w: bw_del, h: btn_h, id: BTN_DELETE, label: "删除备注", kind: BtnKind::Danger, visible: self.note_exists || self.del_armed_until > now });
            self.buttons.push(Btn { x: x_cancel, y: btn_y, w: bw_cancel, h: btn_h, id: BTN_CANCEL, label: "取消", kind: BtnKind::Secondary, visible: true });
            self.buttons.push(Btn { x: x_save, y: btn_y, w: bw_save, h: btn_h, id: BTN_SAVE, label: "保存", kind: BtnKind::Primary, visible: true });
        }
    }

    pub fn hit(&self, x: i32, y: i32) -> Option<usize> {
        // 逆序遍历：后加入（后绘制、位于上层）的按钮优先命中，供卡片内嵌步进按钮使用
        for (i, b) in self.buttons.iter().enumerate().rev() {
            if b.visible && x >= b.x && x < b.x + b.w && y >= b.y && y < b.y + b.h {
                return Some(i);
            }
        }
        None
    }
}

/// 由行按钮矩形与缩放倍率计算毛玻璃开关中心（纯几何，供 `glass_toggle_center` 与回归测试共用）。
pub fn glass_toggle_center_for(row: RECT, scale: f32) -> (f32, f32) {
    let px = |v: f32| (v * scale).round() as i32;
    let pad = px(crate::redesign::geom::ROW_PAD_X);
    let row_left = row.left + pad;
    let row_right = (row.right - pad).max(row_left + 1);
    let sw = px(SWITCH_W);
    let left = row_right - sw;
    (left as f32 + sw as f32 * 0.5, (row.top + row.bottom) as f32 * 0.5)
}

/// 侧栏深色模式开关的实际矩形：行右侧内缩 10 逻辑 px、垂直居中；绘制与换肤圆心共用此唯一来源。
pub fn dark_mode_switch_rect_for(row: RECT, scale: f32) -> RECT {
    let px = |v: f32| (v * scale).round() as i32;
    let sw = px(SWITCH_W);
    let sh = px(SWITCH_H);
    let cy = row.top + (row.bottom - row.top) / 2;
    let right = row.right - px(10.0);
    RECT { left: right - sw, top: cy - sh / 2, right, bottom: cy - sh / 2 + sh }
}

/// 由深色模式整行矩形与缩放倍率计算开关中心（纯几何，供 `dark_mode_toggle_center` 与回归测试共用）。
pub fn dark_mode_toggle_center_for(row: RECT, scale: f32) -> (f32, f32) {
    let r = dark_mode_switch_rect_for(row, scale);
    ((r.left as f32 + r.right as f32) * 0.5, (r.top as f32 + r.bottom as f32) * 0.5)
}

