fn request_state() { WANT_GEN.fetch_add(1, Ordering::Relaxed); }

// ---------------- UI 消息队列（工作线程 -> 主 UI 线程） ----------------
type ConePts = ((i32, i32), (i32, i32), (i32, i32));

enum UiJob {
    Tip(String, String, i32, i32),
    Toast(String, usize),
    Hide(Option<&'static str>),
    Cone(Option<ConePts>),
    SavedDone(String, Option<String>, bool),
}

static CONE_HWND: AtomicIsize = AtomicIsize::new(0);
static EDIT_ACTIVE: AtomicBool = AtomicBool::new(false);
static EDIT_OLD_PROC: AtomicIsize = AtomicIsize::new(0);
// 编辑态跨线程共享状态：UI 线程写、hover worker 读（OV 是 UI 线程 thread_local，worker 不可直接访问）
static EDIT_STARTED_MS: AtomicU64 = AtomicU64::new(0);
static EDIT_FOLDER: OnceLock<Mutex<Option<String>>> = OnceLock::new();
fn set_edit_folder(f: Option<String>) {
    *EDIT_FOLDER.get_or_init(|| Mutex::new(None)).lock().unwrap_or_else(|e| e.into_inner()) = f;
}
fn edit_folder_now() -> Option<String> {
    EDIT_FOLDER.get_or_init(|| Mutex::new(None)).lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn tick_ms() -> u64 { unsafe { GetTickCount64() } }

// ---------------- 预测锥（安全三角）纯逻辑：独立在插件内闭环，主程序零感知 ----------------
#[inline]
fn cross2_plug(ox: i64, oy: i64, ax: i64, ay: i64, bx: i64, by: i64) -> i64 {
    (ax - ox) * (by - oy) - (ay - oy) * (bx - ox)
}

fn cone_in_triangle(p: (i32, i32), a: (i32, i32), b: (i32, i32), c: (i32, i32)) -> bool {
    let area2 = cross2_plug(a.0 as i64, a.1 as i64, b.0 as i64, b.1 as i64, c.0 as i64, c.1 as i64);
    if area2.abs() <= 4 { return false; }
    let (px, py) = (p.0 as i64, p.1 as i64);
    let d1 = cross2_plug(a.0 as i64, a.1 as i64, b.0 as i64, b.1 as i64, px, py);
    let d2 = cross2_plug(b.0 as i64, b.1 as i64, c.0 as i64, c.1 as i64, px, py);
    let d3 = cross2_plug(c.0 as i64, c.1 as i64, a.0 as i64, a.1 as i64, px, py);
    !((d1 < 0 || d2 < 0 || d3 < 0) && (d1 > 0 || d2 > 0 || d3 > 0))
}

/// 与主程序同一几何规则（插件内独立闭环）：
/// 正方向取唯一近侧边两角；斜向（如菜单在鼠标右下角，上边和左边一样近）取两条近边的远端角 (far_x,near_y)、(near_x,far_y)，
/// 使三角形包住共享近角并覆盖通往面板中心的整条斜向路径。
fn cone_near_corners(card: (i32, i32, i32, i32), origin: (i32, i32)) -> ((i32, i32), (i32, i32)) {
    let (l, t, r, b) = card;
    if origin.0 < l && origin.1 >= t && origin.1 < b { return ((l, t), (l, b)); }
    if origin.0 >= r && origin.1 >= t && origin.1 < b { return ((r, t), (r, b)); }
    if origin.1 < t && origin.0 >= l && origin.0 < r { return ((l, t), (r, t)); }
    if origin.1 >= b && origin.0 >= l && origin.0 < r { return ((l, b), (r, b)); }
    let (nx, fx) = if origin.0 < l { (l, r) } else { (r, l) };
    let (ny, fy) = if origin.1 < t { (t, b) } else { (b, t) };
    ((fx, ny), (nx, fy))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum ConeAct { Keep, SwitchNow, DwellSwitch, Inactive }

struct ConeTrack {
    active: bool,
    origin: (i32, i32),
    dwell_pos: (i32, i32),
    dwell_since_ms: u64,
    tri_b: (i32, i32),
    tri_c: (i32, i32),
    aabb: (i32, i32, i32, i32),
    tri_key: ((i32, i32), (i32, i32, i32, i32)),
}
impl ConeTrack {
    fn new(origin: (i32, i32), now_ms: u64) -> Self {
        Self {
            active: true, origin, dwell_pos: origin, dwell_since_ms: now_ms,
            tri_b: (0, 0), tri_c: (0, 0), aabb: (0, 0, 0, 0),
            tri_key: ((i32::MIN, i32::MIN), (i32::MIN, i32::MIN, i32::MIN, i32::MIN)),
        }
    }
    fn reset(&mut self) { self.active = false; }
    fn ensure_triangle(&mut self, card: (i32, i32, i32, i32)) {
        let key = (self.origin, card);
        if self.tri_key == key { return; }
        self.tri_key = key;
        let (b, c) = cone_near_corners(card, self.origin);
        self.tri_b = b; self.tri_c = c;
        self.aabb = (
            self.origin.0.min(b.0).min(c.0),
            self.origin.1.min(b.1).min(c.1),
            self.origin.0.max(b.0).max(c.0),
            self.origin.1.max(b.1).max(c.1),
        );
    }
    fn corners(&self) -> ((i32, i32), (i32, i32)) { (self.tri_b, self.tri_c) }
    fn update(&mut self, cur: (i32, i32), card: (i32, i32, i32, i32), now_ms: u64) -> ConeAct {
        if !self.active { return ConeAct::Inactive; }
        self.ensure_triangle(card);
        let (x0, y0, x1, y1) = self.aabb;
        if cur.0 < x0 || cur.0 > x1 || cur.1 < y0 || cur.1 > y1 || !cone_in_triangle(cur, self.origin, self.tri_b, self.tri_c) {
            self.active = false;
            return ConeAct::SwitchNow;
        }
        if (cur.0 - self.dwell_pos.0).abs() > CONE_JITTER_PX || (cur.1 - self.dwell_pos.1).abs() > CONE_JITTER_PX {
            self.dwell_pos = cur;
            self.dwell_since_ms = now_ms;
        }
        if now_ms.saturating_sub(self.dwell_since_ms) >= CONE_DWELL_MS {
            self.active = false;
            return ConeAct::DwellSwitch;
        }
        ConeAct::Keep
    }
}
static UI_TX: OnceLock<mpsc::Sender<UiJob>> = OnceLock::new();
static UI_RX: OnceLock<Mutex<mpsc::Receiver<UiJob>>> = OnceLock::new();

fn post_ui(job: UiJob) {
    if let Some(tx) = UI_TX.get() {
        let _ = tx.send(job);
        let h = CONTROL_HWND.load(Ordering::SeqCst) as HWND;
        if !h.is_null() {
            unsafe { PostMessageW(h, WM_UI, 0, 0); }
        }
    }
}

fn req_hide(mode: Option<&'static str>) { post_ui(UiJob::Hide(mode)); }

// ---------------- 极简 JSON 解析（零 crate） ----------------
