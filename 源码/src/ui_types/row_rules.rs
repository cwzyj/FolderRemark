//! 内置设置行公式规则表：标题/说明/图标/ⓘ 规则统一由静态表驱动，热路径零 String 分配。
//! `has_info` 与实际 layout 中生成 `Info` 按钮的行严格一致，消除旧 `row_has_info` 与实际渲染条件不一致的补丁态。
use crate::consts::{
    BTN_ROW_AUTOSTART, BTN_ROW_CLOSESAVE, BTN_ROW_EXPLORER, BTN_ROW_GLASS, BTN_ROW_HOVERDELAY,
    BTN_ROW_MENU, BTN_ROW_PATH, BTN_ROW_SC_ACTIVE, BTN_ROW_SC_CANCEL, BTN_ROW_SC_DELETE,
    BTN_ROW_SC_QUICK, BTN_ROW_SC_SAVE,
};
use crate::i18n::tr;
use crate::state::State;

type DescFn = fn(&State, &'static str) -> &'static str;

fn desc_fixed(_st: &State, s: &'static str) -> &'static str { tr(s) }
fn desc_hover_delay(st: &State, _s: &'static str) -> &'static str {
    tr(if st.explorer_on {
        "鼠标在文件夹上停留多久弹出卡片，范围 40–1000 毫秒"
    } else {
        "开启「资源管理器悬停显示备注」后才可调节"
    })
}
fn desc_menu(st: &State, _s: &'static str) -> &'static str {
    tr(if st.menu_busy {
        "正在等待管理员确认：请在弹窗里点「是」"
    } else {
        "在文件管理器（含 Arke）右键文件夹或空白处的一级菜单显示「备注」；切换需在管理员确认窗口点「是」"
    })
}

pub struct RowRule {
    pub id: u32,
    pub title: &'static str,
    pub desc: DescFn,
    pub desc_text: &'static str,
    pub has_info: bool,
}

pub const ROW_RULES: [RowRule; 12] = [
    RowRule { id: BTN_ROW_EXPLORER, title: "资源管理器悬停显示备注", desc: desc_fixed, desc_text: "开启后会关闭系统自带的悬停提示", has_info: true },
    RowRule { id: BTN_ROW_HOVERDELAY, title: "悬停识别延迟", desc: desc_hover_delay, desc_text: "", has_info: true },
    RowRule { id: BTN_ROW_MENU, title: "右键一级菜单显示「备注」", desc: desc_menu, desc_text: "", has_info: true },
    RowRule { id: BTN_ROW_PATH, title: "添加到用户 PATH 环境变量", desc: desc_fixed, desc_text: "在终端用命令批量读写备注，点「用法」看示例", has_info: true },
    RowRule { id: BTN_ROW_CLOSESAVE, title: "保存备注后关闭窗口", desc: desc_fixed, desc_text: "删除备注后仍保留窗口，方便撤销", has_info: true },
    RowRule { id: BTN_ROW_GLASS, title: "毛玻璃半透明界面", desc: desc_fixed, desc_text: "右侧开关控制实时模糊开关；左侧 − / + 调节不透明度（25%–95%，越高越深、越低越通透）", has_info: true },
    RowRule { id: BTN_ROW_AUTOSTART, title: "开机自动启动 FolderRemark", desc: desc_fixed, desc_text: "登录后运行 --startup 并常驻托盘，点托盘图标打开主界面", has_info: true },
    RowRule { id: BTN_ROW_SC_SAVE, title: "保存备注", desc: desc_fixed, desc_text: "编辑备注时按下即保存（默认 Ctrl + Enter）", has_info: false },
    RowRule { id: BTN_ROW_SC_CANCEL, title: "取消 / 关闭备注", desc: desc_fixed, desc_text: "编辑时放弃修改并关闭小窗（默认 Esc）", has_info: false },
    RowRule { id: BTN_ROW_SC_DELETE, title: "删除备注", desc: desc_fixed, desc_text: "触发删除两段确认：先进入确认，再确认一次才删除", has_info: false },
    RowRule { id: BTN_ROW_SC_QUICK, title: "快捷搜索浮窗", desc: desc_fixed, desc_text: "随时呼出备注搜索框：支持全局热键或双击 Ctrl（默认 Alt + Q）", has_info: false },
    RowRule { id: BTN_ROW_SC_ACTIVE, title: "写当前文件夹备注", desc: desc_fixed, desc_text: "在资源管理器中悬停或选中文件夹时按下，直接打开备注编辑（默认 Ctrl + Alt + M）", has_info: false },
];

#[inline]
pub fn row_rule(id: u32) -> Option<&'static RowRule> {
    ROW_RULES.iter().find(|r| r.id == id)
}

#[inline]
pub fn row_title(id: u32) -> &'static str {
    row_rule(id).map(|r| tr(r.title)).unwrap_or("")
}

#[inline]
pub fn row_desc(st: &State, id: u32) -> &'static str {
    let Some(r) = row_rule(id) else { return ""; };
    (r.desc)(st, r.desc_text)
}

#[inline]
pub fn row_has_info(id: u32) -> bool {
    row_rule(id).map(|r| r.has_info).unwrap_or(false)
}