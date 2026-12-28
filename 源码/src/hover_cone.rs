
/// 预测锥（Amazon Safe Triangle 思想）：子菜单/悬停面板打开时，用「鼠标刚才的位置」与
/// 「面板近侧边缘的两个角」连成三角形，鼠标在三角内朝面板移动时不被沿途项目抢切换。
pub type ConePoint = (i32, i32);
/// (left, top, right, bottom) 屏幕坐标矩形
pub type ConeRect = (i32, i32, i32, i32);

pub const CONE_DWELL_MS: u64 = 300;
pub const CONE_JITTER_PX: i32 = 3;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ConeDecision {
    /// 在三角形内且未停留满 300ms：保持面板打开并抑制沿途悬停切换
    KeepAndSuppress,
    /// 移出三角形：立即退出保护并切换
    SwitchNow,
    /// 在三角形内静止满 300ms：退出保护并切换
    DwellSwitch,
    /// 预测锥未激活
    Inactive,
}

#[inline]
fn cross2(ox: i64, oy: i64, ax: i64, ay: i64, bx: i64, by: i64) -> i64 {
    (ax - ox) * (by - oy) - (ay - oy) * (bx - ox)
}

/// 点是否落在闭三角形 ABC 内（含边界）。退化（面积接近 0）时返回 false，避免细条死锁。
pub fn point_in_triangle(p: ConePoint, a: ConePoint, b: ConePoint, c: ConePoint) -> bool {
    let area2 = cross2(a.0 as i64, a.1 as i64, b.0 as i64, b.1 as i64, c.0 as i64, c.1 as i64);
    if area2.abs() <= 4 {
        return false;
    }
    let px = p.0 as i64;
    let py = p.1 as i64;
    let d1 = cross2(a.0 as i64, a.1 as i64, b.0 as i64, b.1 as i64, px, py);
    let d2 = cross2(b.0 as i64, b.1 as i64, c.0 as i64, c.1 as i64, px, py);
    let d3 = cross2(c.0 as i64, c.1 as i64, a.0 as i64, a.1 as i64, px, py);
    let has_neg = d1 < 0 || d2 < 0 || d3 < 0;
    let has_pos = d1 > 0 || d2 > 0 || d3 > 0;
    !(has_neg && has_pos)
}

/// 预测锥底边的两个角：
/// 1) 正方向（鼠标纵向落在面板纵向跨度内、横向在面板外侧）：只取正对的近侧边两角，如左边 (l,t)-(l,b)。
/// 2) 斜向（鼠标同时偏在面板左/右与上/下，例如菜单在鼠标右下角，此时上边与左边同样近）：
///    不能单取左/右一条边（否则三角形细窄贴边，斜着朝菜单中间走会立刻出锥）。
///    改取两条近边各自远离共享近角的端点 (far_x, near_y) 与 (near_x, far_y)，
///    构成的三角形把近角 (near_x, near_y) 包在内部，且两端点连线穿过面板中心，
///    从起点到面板近侧内部任意点的直线段都完整落在三角形内；只有通往面板远侧外角 (far_x, far_y) 的方向在外。
pub fn near_edge_corners(card: ConeRect, origin: ConePoint) -> (ConePoint, ConePoint) {
    let (l, t, r, b) = card;
    if origin.0 < l && origin.1 >= t && origin.1 < b {
        return ((l, t), (l, b));
    }
    if origin.0 >= r && origin.1 >= t && origin.1 < b {
        return ((r, t), (r, b));
    }
    if origin.1 < t && origin.0 >= l && origin.0 < r {
        return ((l, t), (r, t));
    }
    if origin.1 >= b && origin.0 >= l && origin.0 < r {
        return ((l, b), (r, b));
    }
    let (nx, fx) = if origin.0 < l { (l, r) } else { (r, l) };
    let (ny, fy) = if origin.1 < t { (t, b) } else { (b, t) };
    ((fx, ny), (nx, fy))
}


mod layer;
mod state;

pub use layer::*;
pub use state::*;
