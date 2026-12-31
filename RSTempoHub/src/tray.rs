//! 系统托盘图标与自绘快捷面板（打开主界面 / 音量滑动条 / 场景按钮 / 退出）。
//!
//! cpui 不提供托盘 API，这里在独立线程里用 Windows 原生 `Shell_NotifyIconW` 创建隐藏消息窗口，
//! 右键托盘图标时弹出一个自绘的圆角弹出面板（GDI 绘制、无系统标题栏），
//! 面板操作通过通道 + `cpui::Waker` 通知主界面线程处理。

use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use cpui::Waker;
use windows_sys::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreateRoundRectRgn,
    DeleteDC, DeleteObject, DrawTextW, EndPaint, GetMonitorInfoW, GetTextExtentPoint32W,
    InvalidateRect, MonitorFromPoint, SelectObject, SetBkMode, SetTextColor, SetWindowRgn,
    UpdateWindow, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DT_CENTER,
    DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, FW_NORMAL,
    FW_SEMIBOLD, HDC, HFONT, MONITORINFO, MONITOR_DEFAULTTONEAREST, OUT_DEFAULT_PRECIS,
    PAINTSTRUCT, SRCCOPY, TRANSPARENT,
};
use windows_sys::Win32::Graphics::GdiPlus::{
    GdipAddPathArc, GdipAddPathRectangle, GdipCreateFromHDC, GdipCreatePath, GdipCreatePen1,
    GdipCreateSolidFill, GdipDeleteBrush, GdipDeleteGraphics, GdipDeletePath, GdipDeletePen,
    GdipDrawPath, GdipFillEllipse, GdipFillPath, GdipFillRectangle, GdipSetPixelOffsetMode,
    GdipSetSmoothingMode, GdiplusStartup, GdiplusStartupInput, FillModeWinding, PixelOffsetModeHalf,
    SmoothingModeAntiAlias, UnitPixel, GpBrush, GpGraphics, GpPath, GpPen, GpSolidFill,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, SetFocus, VK_ESCAPE};
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, FindWindowW, GetClientRect, GetCursorPos,
    GetMessageW, GetSystemMetrics, LoadCursorW, LoadIconW, PostMessageW, PostQuitMessage,
    RegisterClassExW, RegisterWindowMessageW, SendMessageW, SetCursor, SetForegroundWindow,
    SetWindowPos, ShowWindow, TranslateMessage, HWND_TOPMOST, ICON_BIG, ICON_SMALL,
    IDC_ARROW, IDC_HAND, MSG, SM_CXSCREEN, SM_CYSCREEN, SWP_SHOWWINDOW, SW_HIDE, SW_SHOW,
    WA_INACTIVE, WNDCLASSEXW, WM_ACTIVATE, WM_APP, WM_CONTEXTMENU, WM_DESTROY, WM_ERASEBKGND,
    WM_KEYDOWN, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT,
    WM_RBUTTONUP, WM_SETCURSOR, WM_SETICON, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

/// 主窗口标题（与 `main.rs` 创建窗口时保持一致）。
pub const MAIN_WINDOW_TITLE: &str = "RSTempoHub · EDIFIER 控制中心";

const TRAY_ID: u32 = 1;
const WM_TRAY: u32 = WM_APP + 1;
const WM_TRAY_TIP: u32 = WM_APP + 2;

/// 托盘面板展示所需的设备状态快照（由界面线程在状态变化时刷新）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TrayState {
    pub connected: bool,
    pub product: String,
    pub dark: bool,
    pub show_volume: bool,
    pub volume: i32,
    pub volume_max: i32,
    /// 当前设备的场景列表：(场景下标, 显示名称)
    pub scene: Vec<(u8, String)>,
    pub scene_index: Option<u8>,
}

impl TrayState {
    fn tip(&self) -> String {
        if !self.connected {
            return "RSTempoHub（未连接设备）".to_string();
        }
        if self.show_volume && self.volume_max > 0 {
            format!("RSTempoHub · {} · 音量 {}/{}", self.product, self.volume, self.volume_max)
        } else {
            format!("RSTempoHub · {}", self.product)
        }
    }

    fn volume_enabled(&self) -> bool {
        self.connected && self.show_volume && self.volume_max > 0
    }
}

/// 托盘面板产生的操作，交给界面线程执行。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayCmd {
    /// 打开 / 还原主窗口
    Open,
    /// 把音量设为目标值
    Volume(i32),
    /// 切换场景（场景下标）
    Scene(u8),
    /// 退出程序
    Quit,
}

struct Ctx {
    state: Arc<Mutex<TrayState>>,
    tx: Mutex<Sender<TrayCmd>>,
    waker: Waker,
}

static CTX: OnceLock<Ctx> = OnceLock::new();
/// GDI+ 初始化令牌（进程内只需启动一次，随托盘线程使用）。
static GDI_PLUS: OnceLock<usize> = OnceLock::new();

/// 启动 GDI+；失败时面板仍可用 GDI 兜底绘制背景（形状层跳过）。
unsafe fn init_gdiplus() {
    let _ = GDI_PLUS.get_or_init(|| {
        let mut token: usize = 0;
        let input = GdiplusStartupInput {
            GdiplusVersion: 1,
            DebugEventCallback: 0,
            SuppressBackgroundThread: 0,
            SuppressExternalCodecs: 0,
        };
        if GdiplusStartup(&mut token, &input, null_mut()) == 0 {
            token
        } else {
            0
        }
    });
}
static TASKBAR_CREATED: OnceLock<u32> = OnceLock::new();

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn copy_wide(dst: &mut [u16], s: &str) {
    let mut n = 0usize;
    for c in s.encode_utf16() {
        if n + 1 >= dst.len() {
            break;
        }
        dst[n] = c;
        n += 1;
    }
    dst[n] = 0;
}

fn send_cmd(cmd: TrayCmd) {
    if let Some(ctx) = CTX.get() {
        if let Ok(tx) = ctx.tx.lock() {
            let _ = tx.send(cmd);
        }
        ctx.waker.wake();
    }
}

// ---------------- 自绘弹出面板 ----------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hit {
    None,
    Slider,
    Scene(usize),
    Open,
    Quit,
}

struct PanelState {
    hwnd: isize,
    scale: f32,
    hover: Hit,
    dragging: bool,
    /// 拖动中的音量（界面反馈优先显示它，等设备状态回来再清除）
    drag_vol: Option<i32>,
    last_sent_vol: Option<i32>,
    last_send_at: Option<Instant>,
    /// 已点击、等待设备状态确认的场景下标
    pending_scene: Option<u8>,
}

impl Default for PanelState {
    fn default() -> Self {
        Self {
            hwnd: 0,
            scale: 1.0,
            hover: Hit::None,
            dragging: false,
            drag_vol: None,
            last_sent_vol: None,
            last_send_at: None,
            pending_scene: None,
        }
    }
}

static PANEL: OnceLock<Mutex<PanelState>> = OnceLock::new();

fn panel_lock<R>(f: impl FnOnce(&PanelState) -> R) -> Option<R> {
    PANEL.get().and_then(|m| m.lock().ok().map(|p| f(&p)))
}

fn panel_lock_mut<R>(f: impl FnOnce(&mut PanelState) -> R) -> Option<R> {
    PANEL.get().and_then(|m| m.lock().ok().map(|mut p| f(&mut p)))
}

/// 面板布局（全部基于逻辑像素 * DPI 缩放）。
struct Geo {
    s: f32,
    w: i32,
    h: i32,
    pad: i32,
    header_top: i32,
    header_h: i32,
    divider1: i32,
    vol_label_top: i32,
    vol_label_h: i32,
    slider_x0: i32,
    slider_x1: i32,
    slider_cy: i32,
    slider_top: i32,
    slider_bottom: i32,
    scene_label_top: i32,
    scene_label_h: i32,
    btns: Vec<(i32, i32, i32, i32)>,
    placeholder: (i32, i32, i32, i32),
    divider2: i32,
    open: (i32, i32, i32, i32),
    quit: (i32, i32, i32, i32),
}

impl Geo {
    fn px(&self, v: f32) -> i32 {
        (v * self.s).round() as i32
    }
}

fn geo(s: f32, scenes: usize) -> Geo {
    let p = |v: f32| (v * s).round() as i32;
    let w = p(304.0);
    let pad = p(16.0);
    let header_top = p(14.0);
    let header_h = p(22.0);
    let divider1 = p(46.0);
    // 音量区：左侧「音量」标签 + 右侧大号强调色数值
    let vol_label_top = p(54.0);
    let vol_label_h = p(30.0);
    let slider_cy = p(101.0);
    let slider_top = p(84.0);
    let slider_bottom = p(116.0);
    let slider_x0 = pad;
    let slider_x1 = w - pad;
    let scene_label_top = p(122.0);
    let scene_label_h = p(18.0);
    let btns_top = p(146.0);
    let btn_h = p(32.0);
    let gap = p(8.0);
    let col_gap = p(8.0);
    let btn_w = (w - 2 * pad - col_gap) / 2;

    let mut btns = Vec::with_capacity(scenes);
    for i in 0..scenes {
        let r = (i / 2) as i32;
        let c = (i % 2) as i32;
        let x = pad + c * (btn_w + col_gap);
        let y = btns_top + r * (btn_h + gap);
        btns.push((x, y, x + btn_w, y + btn_h));
    }
    let rows = if scenes == 0 { 1 } else { (scenes as i32 + 1) / 2 };
    let btns_end = btns_top + rows * btn_h + (rows - 1) * gap;
    let placeholder = (pad, btns_top, w - pad, btns_top + btn_h);
    let divider2 = btns_end + p(12.0);
    let footer_top = divider2 + p(9.0);
    let footer_h = p(30.0);
    let inner_w = w - 2 * pad;
    let open_w = (inner_w as f32 * 0.56).round() as i32;
    let open = (pad, footer_top, pad + open_w, footer_top + footer_h);
    let quit = (pad + open_w + gap, footer_top, w - pad, footer_top + footer_h);
    let h = footer_top + footer_h + p(10.0);

    Geo {
        s,
        w,
        h,
        pad,
        header_top,
        header_h,
        divider1,
        vol_label_top,
        vol_label_h,
        slider_x0,
        slider_x1,
        slider_cy,
        slider_top,
        slider_bottom,
        scene_label_top,
        scene_label_h,
        btns,
        placeholder,
        divider2,
        open,
        quit,
    }
}

fn in_rect(r: (i32, i32, i32, i32), x: i32, y: i32) -> bool {
    x >= r.0 && x <= r.2 && y >= r.1 && y <= r.3
}

fn hit_test(g: &Geo, st: &TrayState, x: i32, y: i32) -> Hit {
    if st.volume_enabled()
        && x >= g.slider_x0 - g.px(8.0)
        && x <= g.slider_x1 + g.px(8.0)
        && y >= g.slider_top
        && y <= g.slider_bottom
    {
        return Hit::Slider;
    }
    if !st.scene.is_empty() {
        for (i, r) in g.btns.iter().enumerate() {
            if in_rect(*r, x, y) {
                return Hit::Scene(i);
            }
        }
    }
    if in_rect(g.open, x, y) {
        return Hit::Open;
    }
    if in_rect(g.quit, x, y) {
        return Hit::Quit;
    }
    Hit::None
}

#[derive(Clone, Copy)]
struct Palette {
    bg: u32,
    border: u32,
    text: u32,
    text_soft: u32,
    muted: u32,
    track: u32,
    subtle: u32,
    hover: u32,
    accent: u32,
    accent_text: u32,
    divider: u32,
}

fn palette(dark: bool) -> Palette {
    if dark {
        Palette {
            bg: 0x151A22,
            border: 0x2A3140,
            text: 0xF3F4F6,
            text_soft: 0xCBD2DC,
            muted: 0x9CA3AF,
            track: 0x2A3140,
            subtle: 0x1F2633,
            hover: 0x2A3342,
            accent: 0x3B82F6,
            accent_text: 0xFFFFFF,
            divider: 0x232B38,
        }
    } else {
        Palette {
            bg: 0xFFFFFF,
            border: 0xE2E6EC,
            text: 0x111827,
            text_soft: 0x374151,
            muted: 0x6B7280,
            track: 0xE5E7EB,
            subtle: 0xF3F4F6,
            hover: 0xE8EBF0,
            accent: 0x2563EB,
            accent_text: 0xFFFFFF,
            divider: 0xEEF0F3,
        }
    }
}

fn rgb(hex: u32) -> COLORREF {
    let r = (hex >> 16) & 0xFF;
    let g = (hex >> 8) & 0xFF;
    let b = hex & 0xFF;
    r | (g << 8) | (b << 16)
}

// ---------------- GDI+ 抗锯齿绘制 ----------------

fn argb(hex: u32) -> u32 {
    0xFF00_0000 | (hex & 0x00FF_FFFF)
}

/// 圆角矩形路径（顺时针四段圆弧首尾相接，填充时自动闭合）。
unsafe fn round_path(l: f32, t: f32, r: f32, b: f32, radius: f32) -> Option<*mut GpPath> {
    let w = r - l;
    let h = b - t;
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let rad = radius.min(w / 2.0).min(h / 2.0).max(0.0);
    let mut path: *mut GpPath = null_mut();
    if GdipCreatePath(FillModeWinding, &mut path) != 0 || path.is_null() {
        return None;
    }
    if rad <= 0.0 {
        GdipAddPathRectangle(path, l, t, w, h);
        return Some(path);
    }
    let d = rad * 2.0;
    GdipAddPathArc(path, l, t, d, d, 180.0, 90.0);
    GdipAddPathArc(path, r - d, t, d, d, 270.0, 90.0);
    GdipAddPathArc(path, r - d, b - d, d, d, 0.0, 90.0);
    GdipAddPathArc(path, l, b - d, d, d, 90.0, 90.0);
    Some(path)
}

/// GDI+ 绘制上下文：所有形状抗锯齿渲染，纯色扁平、无阴影，边缘干净利落。
struct Painter {
    g: *mut GpGraphics,
}

impl Painter {
    unsafe fn new(hdc: HDC) -> Option<Self> {
        let mut g: *mut GpGraphics = null_mut();
        if GdipCreateFromHDC(hdc, &mut g) != 0 || g.is_null() {
            return None;
        }
        GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
        GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
        Some(Self { g })
    }

    unsafe fn fill_rect(&self, l: i32, t: i32, r: i32, b: i32, color: u32) {
        if r <= l || b <= t {
            return;
        }
        let mut br: *mut GpSolidFill = null_mut();
        if GdipCreateSolidFill(argb(color), &mut br) != 0 || br.is_null() {
            return;
        }
        GdipFillRectangle(
            self.g,
            br as *mut GpBrush,
            l as f32,
            t as f32,
            (r - l) as f32,
            (b - t) as f32,
        );
        GdipDeleteBrush(br as *mut GpBrush);
    }

    unsafe fn fill_round(&self, l: i32, t: i32, r: i32, b: i32, radius: i32, color: u32) {
        if r <= l || b <= t {
            return;
        }
        let Some(path) = round_path(l as f32, t as f32, r as f32, b as f32, radius as f32) else {
            return;
        };
        let mut br: *mut GpSolidFill = null_mut();
        if GdipCreateSolidFill(argb(color), &mut br) == 0 && !br.is_null() {
            GdipFillPath(self.g, br as *mut GpBrush, path);
            GdipDeleteBrush(br as *mut GpBrush);
        }
        GdipDeletePath(path);
    }

    /// 圆角描边（坐标可取半像素，保证 1px 线条落在像素中心、不发虚）
    unsafe fn stroke_round(
        &self,
        l: f32,
        t: f32,
        r: f32,
        b: f32,
        radius: f32,
        width: f32,
        color: u32,
    ) {
        let Some(path) = round_path(l, t, r, b, radius) else {
            return;
        };
        let mut pen: *mut GpPen = null_mut();
        if GdipCreatePen1(argb(color), width, UnitPixel, &mut pen) == 0 && !pen.is_null() {
            GdipDrawPath(self.g, pen, path);
            GdipDeletePen(pen);
        }
        GdipDeletePath(path);
    }

    unsafe fn fill_circle(&self, cx: i32, cy: i32, radius: i32, color: u32) {
        if radius <= 0 {
            return;
        }
        let mut br: *mut GpSolidFill = null_mut();
        if GdipCreateSolidFill(argb(color), &mut br) != 0 || br.is_null() {
            return;
        }
        let r = radius as f32;
        GdipFillEllipse(
            self.g,
            br as *mut GpBrush,
            cx as f32 - r,
            cy as f32 - r,
            r * 2.0,
            r * 2.0,
        );
        GdipDeleteBrush(br as *mut GpBrush);
    }
}

impl Drop for Painter {
    fn drop(&mut self) {
        unsafe {
            GdipDeleteGraphics(self.g);
        }
    }
}

unsafe fn make_font(px: f32, weight: u32, quality: u32) -> HFONT {
    let face = wide("Microsoft YaHei UI");
    CreateFontW(
        -(px.round().max(6.0) as i32),
        0,
        0,
        0,
        weight as i32,
        0,
        0,
        0,
        DEFAULT_CHARSET as u32,
        OUT_DEFAULT_PRECIS as u32,
        CLIP_DEFAULT_PRECIS as u32,
        quality,
        0,
        face.as_ptr(),
    )
}

unsafe fn draw_text(hdc: HDC, font: HFONT, text: &str, mut rc: RECT, color: u32, format: u32) {
    let old = SelectObject(hdc, font as _);
    SetBkMode(hdc, TRANSPARENT as i32);
    SetTextColor(hdc, rgb(color));
    let w = wide(text);
    DrawTextW(hdc, w.as_ptr(), -1, &mut rc, format);
    SelectObject(hdc, old);
}

/// 测量文本像素宽度（用于数值与上限的右对齐排版）。
unsafe fn text_width(hdc: HDC, font: HFONT, text: &str) -> i32 {
    let old = SelectObject(hdc, font as _);
    let w = wide(text);
    let mut size: SIZE = zeroed();
    let ok = GetTextExtentPoint32W(hdc, w.as_ptr(), (w.len() - 1) as i32, &mut size);
    SelectObject(hdc, old);
    if ok != 0 {
        size.cx
    } else {
        0
    }
}

const TEXT_FLAGS: u32 = DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX;

unsafe fn paint_panel(hwnd: HWND) {
    let Some(ctx) = CTX.get() else { return };
    let mut st = match ctx.state.lock() {
        Ok(s) => s.clone(),
        Err(_) => return,
    };
    let mut ps: PAINTSTRUCT = zeroed();
    let hdc = BeginPaint(hwnd, &mut ps);
    if hdc.is_null() {
        return;
    }
    let mut rc: RECT = zeroed();
    GetClientRect(hwnd, &mut rc);
    let w = rc.right - rc.left;
    let h = rc.bottom - rc.top;
    if w <= 0 || h <= 0 {
        EndPaint(hwnd, &ps);
        return;
    }

    let mem = CreateCompatibleDC(hdc);
    let bmp = CreateCompatibleBitmap(hdc, w, h);
    let old_bmp = SelectObject(mem, bmp as _);

    let (s, hover, dragging, drag_vol, pending_scene) = panel_lock(|p| {
        (p.scale, p.hover, p.dragging, p.drag_vol, p.pending_scene)
    })
    .unwrap_or((1.0, Hit::None, false, None, None));

    if let Some(v) = drag_vol {
        st.volume = v;
    }
    let pal = palette(st.dark);
    let g = geo(s, st.scene.len());
    let vol_enabled = st.volume_enabled();
    let vol_max = st.volume_max.max(1);
    let vol = st.volume.clamp(0, vol_max);
    let selected_scene = pending_scene.or(st.scene_index);

    // ---------- 形状层：GDI+ 抗锯齿，纯色扁平 ----------
    if let Some(p) = Painter::new(mem) {
        // 背景 + 1px 圆角描边（内缩半像素，边缘锐利）
        p.fill_rect(0, 0, w, h, pal.bg);
        let half = 0.5f32;
        p.stroke_round(
            half,
            half,
            w as f32 - half,
            h as f32 - half,
            g.px(12.0) as f32 - half,
            1.0,
            pal.border,
        );

        // 分割线 1
        p.fill_rect(
            g.pad,
            g.divider1,
            w - g.pad,
            g.divider1 + g.px(1.0).max(1),
            pal.divider,
        );

        // 音量滑动条
        let track_h = g.px(3.0).max(2);
        p.fill_round(
            g.slider_x0,
            g.slider_cy - track_h,
            g.slider_x1,
            g.slider_cy + track_h,
            track_h,
            pal.track,
        );
        if vol_enabled {
            let ratio = vol as f32 / vol_max as f32;
            let span = (g.slider_x1 - g.slider_x0).max(1);
            let cx = g.slider_x0 + (span as f32 * ratio).round() as i32;
            let fill_r = (cx + track_h).min(g.slider_x1);
            p.fill_round(
                g.slider_x0,
                g.slider_cy - track_h,
                fill_r.max(g.slider_x0 + track_h * 2),
                g.slider_cy + track_h,
                track_h,
                pal.accent,
            );
            let active = dragging || hover == Hit::Slider;
            let r = g.px(if active { 9.0 } else { 8.0 }).max(4);
            let ring = g.px(2.0).max(2);
            p.fill_circle(cx, g.slider_cy, r + ring, pal.bg);
            p.fill_circle(cx, g.slider_cy, r, pal.accent);
        }

        // 场景按钮
        if st.scene.is_empty() {
            p.fill_round(
                g.placeholder.0,
                g.placeholder.1,
                g.placeholder.2,
                g.placeholder.3,
                g.px(9.0),
                pal.subtle,
            );
        } else {
            for (i, (opt_idx, _)) in st.scene.iter().enumerate() {
                let Some(&(l, t, r, b)) = g.btns.get(i) else { break };
                let selected = selected_scene == Some(*opt_idx);
                let hovered = hover == Hit::Scene(i);
                let color = if selected {
                    pal.accent
                } else if hovered {
                    pal.hover
                } else {
                    pal.subtle
                };
                p.fill_round(l, t, r, b, g.px(9.0), color);
            }
        }

        // 分割线 2
        p.fill_rect(
            g.pad,
            g.divider2,
            w - g.pad,
            g.divider2 + g.px(1.0).max(1),
            pal.divider,
        );

        // 底部按钮
        for (rect, hit) in [(g.open, Hit::Open), (g.quit, Hit::Quit)] {
            let color = if hover == hit { pal.hover } else { pal.subtle };
            p.fill_round(rect.0, rect.1, rect.2, rect.3, g.px(8.0), color);
        }
    }

    // ---------- 文字层：GDI ClearType ----------
    let f_small = make_font(11.0 * s, FW_NORMAL, CLEARTYPE_QUALITY as u32);
    let f_label = make_font(12.0 * s, FW_NORMAL, CLEARTYPE_QUALITY as u32);
    let f_title = make_font(13.0 * s, FW_SEMIBOLD, CLEARTYPE_QUALITY as u32);
    let f_btn = make_font(11.5 * s, FW_SEMIBOLD, CLEARTYPE_QUALITY as u32);
    let f_value = make_font(20.0 * s, FW_SEMIBOLD, CLEARTYPE_QUALITY as u32);
    let f_max = make_font(11.5 * s, FW_NORMAL, CLEARTYPE_QUALITY as u32);

    // ---- 头部：设备名 + 连接状态 ----
    let product = if st.connected {
        st.product.as_str()
    } else {
        "未连接设备"
    };
    let status_w = g.px(62.0);
    draw_text(
        mem,
        f_title,
        product,
        RECT {
            left: g.pad,
            top: g.header_top,
            right: w - g.pad - status_w,
            bottom: g.header_top + g.header_h,
        },
        pal.text,
        TEXT_FLAGS | DT_END_ELLIPSIS,
    );
    draw_text(
        mem,
        f_small,
        if st.connected { "已连接" } else { "未连接" },
        RECT {
            left: w - g.pad - status_w,
            top: g.header_top,
            right: w - g.pad,
            bottom: g.header_top + g.header_h,
        },
        if st.connected { pal.accent } else { pal.muted },
        TEXT_FLAGS | DT_RIGHT,
    );

    // ---- 音量：标签 + 大号强调色数值 ----
    draw_text(
        mem,
        f_label,
        "音量",
        RECT {
            left: g.pad,
            top: g.vol_label_top,
            right: w / 2,
            bottom: g.vol_label_top + g.vol_label_h,
        },
        pal.text_soft,
        TEXT_FLAGS,
    );
    let (val_str, max_str, val_color) = if vol_enabled {
        (format!("{vol}"), format!("/ {vol_max}"), pal.accent)
    } else {
        ("—".to_string(), String::new(), pal.muted)
    };
    let val_w = text_width(mem, f_value, &val_str);
    let max_w = if max_str.is_empty() {
        0
    } else {
        text_width(mem, f_max, &max_str)
    };
    let gap = if max_str.is_empty() { 0 } else { g.px(5.0) };
    let right = w - g.pad;
    let val_right = right - max_w - gap;
    draw_text(
        mem,
        f_value,
        &val_str,
        RECT {
            left: (val_right - val_w).max(g.pad),
            top: g.vol_label_top,
            right: val_right,
            bottom: g.vol_label_top + g.vol_label_h,
        },
        val_color,
        TEXT_FLAGS | DT_RIGHT,
    );
    if !max_str.is_empty() {
        // 上限文字略下移，与大字数值基线大致对齐
        let dy = g.px(4.0);
        draw_text(
            mem,
            f_max,
            &max_str,
            RECT {
                left: right - max_w,
                top: g.vol_label_top + dy,
                right,
                bottom: g.vol_label_top + g.vol_label_h + dy,
            },
            pal.muted,
            TEXT_FLAGS | DT_RIGHT,
        );
    }

    // ---- 场景 ----
    draw_text(
        mem,
        f_label,
        "场景",
        RECT {
            left: g.pad,
            top: g.scene_label_top,
            right: w / 2,
            bottom: g.scene_label_top + g.scene_label_h,
        },
        pal.text_soft,
        TEXT_FLAGS,
    );
    if st.scene.is_empty() {
        draw_text(
            mem,
            f_small,
            "暂无可切换场景",
            RECT {
                left: g.placeholder.0,
                top: g.placeholder.1,
                right: g.placeholder.2,
                bottom: g.placeholder.3,
            },
            pal.muted,
            TEXT_FLAGS | DT_CENTER,
        );
    } else {
        for (i, (opt_idx, label)) in st.scene.iter().enumerate() {
            let Some(&(l, t, r, b)) = g.btns.get(i) else { break };
            let selected = selected_scene == Some(*opt_idx);
            draw_text(
                mem,
                if selected { f_btn } else { f_small },
                label,
                RECT { left: l, top: t, right: r, bottom: b },
                if selected { pal.accent_text } else { pal.text_soft },
                TEXT_FLAGS | DT_CENTER,
            );
        }
    }

    // ---- 底部：打开主界面 / 退出 ----
    for (rect, label, text_color, font) in [
        (g.open, "打开主界面", pal.accent, f_btn),
        (g.quit, "退出", pal.muted, f_small),
    ] {
        draw_text(
            mem,
            font,
            label,
            RECT { left: rect.0, top: rect.1, right: rect.2, bottom: rect.3 },
            text_color,
            TEXT_FLAGS | DT_CENTER,
        );
    }

    BitBlt(hdc, 0, 0, w, h, mem, 0, 0, SRCCOPY);

    SelectObject(mem, old_bmp);
    DeleteObject(bmp as _);
    DeleteDC(mem);
    DeleteObject(f_small as _);
    DeleteObject(f_label as _);
    DeleteObject(f_title as _);
    DeleteObject(f_btn as _);
    DeleteObject(f_value as _);
    DeleteObject(f_max as _);
    EndPaint(hwnd, &ps);
}

unsafe fn hide_panel(hwnd: HWND) {
    if hwnd.is_null() {
        return;
    }
    let was_dragging = panel_lock_mut(|p| {
        let d = p.dragging;
        p.dragging = false;
        p.hover = Hit::None;
        p.drag_vol = None;
        p.last_sent_vol = None;
        p.last_send_at = None;
        p.pending_scene = None;
        d
    })
    .unwrap_or(false);
    if was_dragging {
        ReleaseCapture();
    }
    ShowWindow(hwnd, SW_HIDE);
}

/// 滑块拖动：更新本地预览并按约 60ms 节流下发音量。
unsafe fn slider_drag(hwnd: HWND, st: &TrayState, x: i32, force: bool) {
    let s = panel_lock(|p| p.scale).unwrap_or(1.0);
    let g = geo(s, st.scene.len());
    let span = (g.slider_x1 - g.slider_x0).max(1) as f32;
    let ratio = ((x - g.slider_x0) as f32 / span).clamp(0.0, 1.0);
    let v = (ratio * st.volume_max.max(1) as f32).round() as i32;

    let changed = panel_lock_mut(|p| {
        if p.drag_vol == Some(v) {
            return false;
        }
        p.drag_vol = Some(v);
        true
    })
    .unwrap_or(false);
    if changed {
        InvalidateRect(hwnd, null(), 0);
    }

    let now = Instant::now();
    let to_send = panel_lock_mut(|p| {
        if p.last_sent_vol == Some(v) {
            return None;
        }
        let due = force
            || p
                .last_send_at
                .is_none_or(|t| now.duration_since(t) >= Duration::from_millis(60));
        if due {
            p.last_sent_vol = Some(v);
            p.last_send_at = Some(now);
            Some(v)
        } else {
            None
        }
    })
    .flatten();
    if let Some(v) = to_send {
        send_cmd(TrayCmd::Volume(v));
    }
}

unsafe fn finish_drag(hwnd: HWND) {
    let (was_dragging, drag_vol) = panel_lock_mut(|p| {
        let was = p.dragging;
        p.dragging = false;
        (was, p.drag_vol)
    })
    .unwrap_or((false, None));
    if was_dragging {
        ReleaseCapture();
        if let Some(v) = drag_vol {
            // 鼠标松开时立即下发最终音量，保证最后一次拖动不丢失
            let need = panel_lock_mut(|p| {
                if p.last_sent_vol == Some(v) {
                    false
                } else {
                    p.last_sent_vol = Some(v);
                    p.last_send_at = Some(Instant::now());
                    true
                }
            })
            .unwrap_or(false);
            if need {
                send_cmd(TrayCmd::Volume(v));
            }
        }
        InvalidateRect(hwnd, null(), 0);
    }
}

unsafe fn ensure_panel(hinst: HINSTANCE) -> HWND {
    let state = PANEL.get_or_init(|| Mutex::new(PanelState::default()));
    if let Ok(p) = state.lock() {
        if p.hwnd != 0 {
            return p.hwnd as HWND;
        }
    }

    let class = wide("RSTempoHubTrayPanel");
    let wc = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        // 扁平化：不使用系统投影，避免圆角面板边缘出现发虚的阴影
        style: 0,
        lpfnWndProc: Some(panel_wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinst,
        hIcon: null_mut(),
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        hbrBackground: null_mut(),
        lpszMenuName: null(),
        lpszClassName: class.as_ptr(),
        hIconSm: null_mut(),
    };
    RegisterClassExW(&wc);

    let title = wide("RSTempoHub Tray Panel");
    let hwnd = CreateWindowExW(
        WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
        class.as_ptr(),
        title.as_ptr(),
        WS_POPUP,
        0,
        0,
        320,
        260,
        null_mut(),
        null_mut(),
        hinst,
        null(),
    );
    if hwnd.is_null() {
        return null_mut();
    }
    let dpi = GetDpiForWindow(hwnd);
    let scale = if dpi >= 96 { dpi as f32 / 96.0 } else { 1.0 };
    if let Ok(mut p) = state.lock() {
        if p.hwnd == 0 {
            p.hwnd = hwnd as isize;
            p.scale = scale;
            return hwnd;
        }
    }
    // 并发创建时保留先创建的窗口
    windows_sys::Win32::UI::WindowsAndMessaging::DestroyWindow(hwnd);
    state.lock().map(|p| p.hwnd as HWND).unwrap_or(null_mut())
}

unsafe fn show_panel() {
    let Some(ctx) = CTX.get() else { return };
    let st = match ctx.state.lock() {
        Ok(s) => s.clone(),
        Err(_) => return,
    };
    let hinst = GetModuleHandleW(null());
    let hwnd = ensure_panel(hinst);
    if hwnd.is_null() {
        return;
    }
    panel_lock_mut(|p| {
        p.hover = Hit::None;
        p.dragging = false;
        p.drag_vol = None;
        p.last_sent_vol = None;
        p.last_send_at = None;
        p.pending_scene = None;
    });
    let s = panel_lock(|p| p.scale).unwrap_or(1.0);
    let g = geo(s, st.scene.len());

    let mut pt = POINT { x: 0, y: 0 };
    GetCursorPos(&mut pt);
    let mon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    let (wl, wt, wr, wb) = if GetMonitorInfoW(mon, &mut mi) != 0 {
        (mi.rcWork.left, mi.rcWork.top, mi.rcWork.right, mi.rcWork.bottom)
    } else {
        (
            0,
            0,
            GetSystemMetrics(SM_CXSCREEN),
            GetSystemMetrics(SM_CYSCREEN),
        )
    };
    let margin = g.px(8.0);
    let x = (pt.x - g.w + g.px(24.0)).clamp(wl + margin, (wr - g.w - margin).max(wl + margin));
    let mut y = pt.y - g.h - margin;
    if y < wt + margin {
        y = pt.y + g.px(12.0);
    }
    let y = y.clamp(wt + margin, (wb - g.h - margin).max(wt + margin));

    // 圆角窗口区域（系统接管 HRGN 的所有权）
    let radius = g.px(12.0);
    let rgn = CreateRoundRectRgn(0, 0, g.w + 1, g.h + 1, radius * 2, radius * 2);
    if !rgn.is_null() && SetWindowRgn(hwnd, rgn, 0) == 0 {
        DeleteObject(rgn as _);
    }

    SetWindowPos(hwnd, HWND_TOPMOST, x, y, g.w, g.h, SWP_SHOWWINDOW);
    InvalidateRect(hwnd, null(), 0);
    UpdateWindow(hwnd);
    ShowWindow(hwnd, SW_SHOW);
    SetForegroundWindow(hwnd);
    SetFocus(hwnd);
}

/// 设备状态变化时刷新已打开的面板。
unsafe fn refresh_panel() {
    let Some(ctx) = CTX.get() else { return };
    let st = match ctx.state.lock() {
        Ok(s) => s.clone(),
        Err(_) => return,
    };
    let hwnd = panel_lock_mut(|p| {
        if !p.dragging {
            p.drag_vol = None;
        }
        if let Some(pending) = p.pending_scene {
            if st.scene_index == Some(pending) {
                p.pending_scene = None;
            }
        }
        if p.hwnd == 0 {
            null_mut()
        } else {
            p.hwnd as HWND
        }
    })
    .unwrap_or(null_mut());
    if !hwnd.is_null() {
        InvalidateRect(hwnd, null(), 0);
    }
}

unsafe extern "system" fn panel_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_PAINT => {
            paint_panel(hwnd);
            0
        }
        WM_ERASEBKGND => 1,
        WM_MOUSEMOVE => {
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            let Some(ctx) = CTX.get() else { return 0 };
            let st = match ctx.state.lock() {
                Ok(s) => s.clone(),
                Err(_) => return 0,
            };
            let dragging = panel_lock(|p| p.dragging).unwrap_or(false);
            if dragging {
                slider_drag(hwnd, &st, x, false);
            } else {
                let s = panel_lock(|p| p.scale).unwrap_or(1.0);
                let g = geo(s, st.scene.len());
                let hit = hit_test(&g, &st, x, y);
                let changed = panel_lock_mut(|p| {
                    if p.hover != hit {
                        p.hover = hit;
                        true
                    } else {
                        false
                    }
                })
                .unwrap_or(false);
                if changed {
                    InvalidateRect(hwnd, null(), 0);
                }
            }
            0
        }
        WM_LBUTTONDOWN => {
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            let Some(ctx) = CTX.get() else { return 0 };
            let st = match ctx.state.lock() {
                Ok(s) => s.clone(),
                Err(_) => return 0,
            };
            let s = panel_lock(|p| p.scale).unwrap_or(1.0);
            let g = geo(s, st.scene.len());
            match hit_test(&g, &st, x, y) {
                Hit::Slider => {
                    panel_lock_mut(|p| {
                        p.dragging = true;
                        p.hover = Hit::Slider;
                        p.drag_vol = None;
                        p.last_sent_vol = None;
                        p.last_send_at = None;
                    });
                    SetCapture(hwnd);
                    slider_drag(hwnd, &st, x, true);
                }
                Hit::Scene(i) => {
                    if let Some(&(opt_idx, _)) = st.scene.get(i) {
                        panel_lock_mut(|p| p.pending_scene = Some(opt_idx));
                        InvalidateRect(hwnd, null(), 0);
                        send_cmd(TrayCmd::Scene(opt_idx));
                    }
                }
                Hit::Open => {
                    hide_panel(hwnd);
                    send_cmd(TrayCmd::Open);
                }
                Hit::Quit => {
                    hide_panel(hwnd);
                    send_cmd(TrayCmd::Quit);
                }
                Hit::None => {}
            }
            0
        }
        WM_LBUTTONUP => {
            finish_drag(hwnd);
            0
        }
        WM_ACTIVATE => {
            if (wparam & 0xFFFF) as u32 == WA_INACTIVE {
                hide_panel(hwnd);
            }
            0
        }
        WM_SETCURSOR => {
            if (lparam & 0xFFFF) as u32 == windows_sys::Win32::UI::WindowsAndMessaging::HTCLIENT {
                let hand = LoadCursorW(null_mut(), IDC_HAND);
                if !hand.is_null() {
                    SetCursor(hand);
                    return 1;
                }
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_KEYDOWN => {
            if wparam as u16 == VK_ESCAPE {
                hide_panel(hwnd);
            }
            0
        }
        WM_DESTROY => 0,
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

// ---------------- 托盘图标 ----------------

unsafe fn add_icon(hwnd: HWND) {
    let hinst = GetModuleHandleW(null());
    let mut hicon = LoadIconW(hinst, 1 as *const u16);
    if hicon.is_null() {
        hicon = LoadIconW(null_mut(), 32512 as *const u16); // IDI_APPLICATION 兜底
    }
    let mut nid: NOTIFYICONDATAW = zeroed();
    nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = TRAY_ID;
    nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    nid.uCallbackMessage = WM_TRAY;
    nid.hIcon = hicon;
    copy_wide(&mut nid.szTip, "RSTempoHub");
    Shell_NotifyIconW(NIM_ADD, &nid);
    update_tip(hwnd);
}

unsafe fn remove_icon(hwnd: HWND) {
    let mut nid: NOTIFYICONDATAW = zeroed();
    nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = TRAY_ID;
    Shell_NotifyIconW(NIM_DELETE, &nid);
}

unsafe fn update_tip(hwnd: HWND) {
    let Some(ctx) = CTX.get() else { return };
    let tip = match ctx.state.lock() {
        Ok(s) => s.tip(),
        Err(_) => return,
    };
    let mut nid: NOTIFYICONDATAW = zeroed();
    nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = TRAY_ID;
    nid.uFlags = NIF_TIP;
    copy_wide(&mut nid.szTip, &tip);
    Shell_NotifyIconW(NIM_MODIFY, &nid);
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_TRAY => {
            match (lparam & 0xFFFF) as u32 {
                WM_LBUTTONUP | WM_LBUTTONDBLCLK => send_cmd(TrayCmd::Open),
                WM_RBUTTONUP | WM_CONTEXTMENU => show_panel(),
                _ => {}
            }
            0
        }
        WM_TRAY_TIP => {
            update_tip(hwnd);
            refresh_panel();
            0
        }
        WM_DESTROY => {
            remove_icon(hwnd);
            PostQuitMessage(0);
            0
        }
        _ => {
            if TASKBAR_CREATED.get() == Some(&msg) {
                // 资源管理器重启后重新添加托盘图标
                add_icon(hwnd);
                return 0;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
    }
}

/// 把 exe 内嵌的白底黑色耳机图标显式设置到主窗口，保证标题栏与任务栏图标一致。
pub fn apply_window_icon() {
    unsafe {
        let title = wide(MAIN_WINDOW_TITLE);
        let hwnd = FindWindowW(null(), title.as_ptr());
        if hwnd.is_null() {
            return;
        }
        let hicon = LoadIconW(GetModuleHandleW(null()), 1 as *const u16);
        if hicon.is_null() {
            return;
        }
        SendMessageW(hwnd, WM_SETICON, ICON_BIG as WPARAM, hicon as LPARAM);
        SendMessageW(hwnd, WM_SETICON, ICON_SMALL as WPARAM, hicon as LPARAM);
    }
}

/// 托盘句柄：界面线程用它读取面板命令并刷新面板状态。
pub struct TrayHandle {
    hwnd: isize,
    state: Arc<Mutex<TrayState>>,
    rx: Receiver<TrayCmd>,
}

impl TrayHandle {
    /// 取出自上次调用以来托盘面板产生的全部命令。
    pub fn poll(&self) -> Vec<TrayCmd> {
        self.rx.try_iter().collect()
    }

    /// 更新面板展示的设备状态，并刷新托盘提示文字与面板。
    pub fn set_state(&self, state: TrayState) {
        if let Ok(mut s) = self.state.lock() {
            *s = state;
        }
        unsafe {
            PostMessageW(self.hwnd as HWND, WM_TRAY_TIP, 0, 0);
        }
    }
}

impl Drop for TrayHandle {
    fn drop(&mut self) {
        // 请求托盘线程移除图标并退出消息循环
        unsafe {
            PostMessageW(self.hwnd as HWND, 0x0010 /* WM_CLOSE */, 0, 0);
        }
    }
}

/// 启动托盘线程；失败时返回 `None`（程序其余功能不受影响）。
pub fn spawn(waker: Waker) -> Option<TrayHandle> {
    let (tx, rx) = channel::<TrayCmd>();
    let state = Arc::new(Mutex::new(TrayState::default()));
    let ctx = Ctx {
        state: Arc::clone(&state),
        tx: Mutex::new(tx),
        waker,
    };
    if CTX.set(ctx).is_err() {
        return None;
    }

    let (ready_tx, ready_rx) = channel::<Option<isize>>();
    let spawned = thread::Builder::new()
        .name("rstempohub-tray".into())
        .spawn(move || unsafe {
            init_gdiplus();
            let hinst = GetModuleHandleW(null());
            let class = wide("RSTempoHubTrayWnd");
            let title = wide("RSTempoHub Tray");
            let wc = WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                style: 0,
                lpfnWndProc: Some(wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinst,
                hIcon: null_mut(),
                hCursor: null_mut(),
                hbrBackground: null_mut(),
                lpszMenuName: null(),
                lpszClassName: class.as_ptr(),
                hIconSm: null_mut(),
            };
            RegisterClassExW(&wc);
            let taskbar_msg = RegisterWindowMessageW(wide("TaskbarCreated").as_ptr());
            if taskbar_msg != 0 {
                let _ = TASKBAR_CREATED.set(taskbar_msg);
            }
            let hwnd = CreateWindowExW(
                0,
                class.as_ptr(),
                title.as_ptr(),
                0,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                hinst,
                null(),
            );
            if hwnd.is_null() {
                let _ = ready_tx.send(None);
                return;
            }
            add_icon(hwnd);
            let _ = ready_tx.send(Some(hwnd as isize));
            let mut msg: MSG = zeroed();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        })
        .is_ok();
    if !spawned {
        return None;
    }
    let hwnd = ready_rx.recv().ok()??;
    Some(TrayHandle { hwnd, state, rx })
}
