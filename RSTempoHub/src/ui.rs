//! 界面层：应用状态、后台事件处理（自动恢复 / 重试 / 防抖）、整体外壳与导航。
//!
//! 具体页面绘制在 `ui/pages.rs`，画布图形在 `ui/gfx.rs`，自绘控件在 `ui/controls.rs`。

mod controls;
mod gfx;
mod pages;

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::time::{Duration, Instant};

use cpui::{
    App, AppControl, Appearance, Color, CursorIcon, Frame, Gradient, IconName, Motion, Rect, Sizing, Style, Theme,
    Ui, Waker, Window,
};

use crate::catalog::{self, Caps};
use crate::light_cfg::LightOption;
use crate::protocol::*;
use crate::settings::{
    self, AncSetting, AppSettings, DeviceProfile, EqSetting, LightSetting, SceneSetting, UiTheme,
};
use crate::tray::{self, TrayCmd, TrayHandle, TrayState};
use crate::update::{self, ReleaseInfo};
use crate::worker::{self, Event, UiCommand};

pub const APP_VERSION: &str = "0.0.6";
/// 开源协议名称（与仓库根目录 LICENSE 一致）。
pub const LICENSE_NAME: &str = "GPL-3.0";
/// 构建时锁定的界面框架 CPUI 版本（由 build.rs 从 Cargo.lock 读取）。
pub const CPUI_VERSION: &str = env!("CPUI_VERSION");
/// 构建时使用的 Rust 工具链版本（由 build.rs 调用 rustc --version 获取）。
pub const RUST_VERSION: &str = env!("RUST_VERSION");

// ---------------- 外观模式与调色板 ----------------
//
// 两套调色板（黑暗 / 明亮）随 `settings.theme` 在运行时切换。界面绘制全部发生在 UI 线程，
// 用原子变量记录当前模式即可让 `pal()` 返回对应调色板；`build_theme` 同步生成 cpui 控件主题。

static ACTIVE_THEME: AtomicU8 = AtomicU8::new(0);

/// 设置当前生效的外观模式（同时影响 `pal()` 的取色）。
pub fn set_active_theme(mode: UiTheme) {
    ACTIVE_THEME.store(
        match mode {
            UiTheme::Dark => 0,
            UiTheme::Light => 1,
        },
        Ordering::Relaxed,
    );
}

pub fn active_theme() -> UiTheme {
    if ACTIVE_THEME.load(Ordering::Relaxed) == 1 {
        UiTheme::Light
    } else {
        UiTheme::Dark
    }
}

pub fn is_light() -> bool {
    ACTIVE_THEME.load(Ordering::Relaxed) == 1
}

/// 渐变主视觉的三种颜色：起点、终点与描边。
#[derive(Clone, Copy)]
pub struct GradientColors {
    pub from: Color,
    pub to: Color,
    pub border: Color,
}

/// 一套完整的界面调色板。
pub struct Palette {
    pub bg: Color,
    pub sidebar: Color,
    pub card: Color,
    pub card_deep: Color,
    pub border: Color,
    pub border_light: Color,
    pub text: Color,
    pub text_soft: Color,
    pub muted: Color,
    pub accent: Color,
    pub accent_hover: Color,
    pub accent_active: Color,
    pub accent_fg: Color,
    pub violet: Color,
    pub cyan: Color,
    pub success: Color,
    pub warning: Color,
    pub danger: Color,
    pub danger_hover: Color,
    pub danger_active: Color,
    pub danger_fg: Color,
    pub success_fg: Color,
    pub warning_fg: Color,
    pub hover: Color,
    pub hover2: Color,
    pub muted_bg: Color,
    pub track: Color,
    pub secondary: Color,
    pub tooltip: Color,
    pub tooltip_fg: Color,
    pub switch_thumb_off: Color,
    /// 概览页已连接主卡片
    pub hero: GradientColors,
    /// 概览页未连接主卡片
    pub orb: GradientColors,
    /// 降噪页顶部横幅
    pub anc_hero: GradientColors,
    /// 音效页顶部横幅
    pub sound_hero: GradientColors,
    /// 场景页顶部横幅
    pub scene_hero: GradientColors,
    /// 灯光页顶部横幅
    pub light_hero: GradientColors,
}

const fn rgb(hex: u32) -> Color {
    Color {
        r: ((hex >> 16) & 0xFF) as f32 / 255.0,
        g: ((hex >> 8) & 0xFF) as f32 / 255.0,
        b: (hex & 0xFF) as f32 / 255.0,
        a: 1.0,
    }
}

const fn gc(from: u32, to: u32, border: u32) -> GradientColors {
    GradientColors {
        from: rgb(from),
        to: rgb(to),
        border: rgb(border),
    }
}

// 扁平化配色：中性底色 + 纯色卡片 + 低对比描边，不使用渐变。
const DARK_PALETTE: Palette = Palette {
    bg: rgb(0x0B0D12),
    sidebar: rgb(0x0E1117),
    card: rgb(0x141821),
    card_deep: rgb(0x10141C),
    border: rgb(0x1F2633),
    border_light: rgb(0x2C3648),
    text: rgb(0xE9EDF7),
    text_soft: rgb(0xC3CCE0),
    muted: rgb(0x8D98B3),
    accent: rgb(0x7C8CFF),
    accent_hover: rgb(0x93A0FF),
    accent_active: rgb(0x6675F0),
    accent_fg: rgb(0x0B1020),
    violet: rgb(0xA78BFA),
    cyan: rgb(0x38BDF8),
    success: rgb(0x34D399),
    warning: rgb(0xFBBF24),
    danger: rgb(0xF87171),
    danger_hover: rgb(0xFCA5A5),
    danger_active: rgb(0xEF4444),
    danger_fg: rgb(0x1F0A0A),
    success_fg: rgb(0x06251B),
    warning_fg: rgb(0x2A1C02),
    hover: rgb(0x1A2030),
    hover2: rgb(0x222A3B),
    muted_bg: rgb(0x1A202C),
    track: rgb(0x232B3A),
    secondary: rgb(0x1A202C),
    tooltip: rgb(0x1C2740),
    tooltip_fg: rgb(0xE9EDF7),
    switch_thumb_off: rgb(0x8D98B3),
    hero: gc(0x141821, 0x141821, 0x1F2633),
    orb: gc(0x141821, 0x141821, 0x1F2633),
    anc_hero: gc(0x141821, 0x141821, 0x1F2633),
    sound_hero: gc(0x141821, 0x141821, 0x1F2633),
    scene_hero: gc(0x141821, 0x141821, 0x1F2633),
    light_hero: gc(0x141821, 0x141821, 0x1F2633),
};

const LIGHT_PALETTE: Palette = Palette {
    bg: rgb(0xF4F5F7),
    sidebar: rgb(0xFFFFFF),
    card: rgb(0xFFFFFF),
    card_deep: rgb(0xF7F8FA),
    border: rgb(0xE4E7EC),
    border_light: rgb(0xCBD2DD),
    text: rgb(0x111827),
    text_soft: rgb(0x374151),
    muted: rgb(0x6B7280),
    accent: rgb(0x5564E8),
    accent_hover: rgb(0x4453D6),
    accent_active: rgb(0x3A48C2),
    accent_fg: rgb(0xFFFFFF),
    violet: rgb(0x7256D8),
    cyan: rgb(0x0B84BC),
    success: rgb(0x0C8F68),
    warning: rgb(0xB9770A),
    danger: rgb(0xD64545),
    danger_hover: rgb(0xC23A3A),
    danger_active: rgb(0xAE3030),
    danger_fg: rgb(0xFFFFFF),
    success_fg: rgb(0xFFFFFF),
    warning_fg: rgb(0xFFFFFF),
    hover: rgb(0xF1F3F6),
    hover2: rgb(0xE9EDF3),
    muted_bg: rgb(0xEEF1F5),
    track: rgb(0xE2E6ED),
    secondary: rgb(0xEEF1F5),
    tooltip: rgb(0x1E2740),
    tooltip_fg: rgb(0xF3F5FB),
    switch_thumb_off: rgb(0xFFFFFF),
    hero: gc(0xFFFFFF, 0xFFFFFF, 0xE4E7EC),
    orb: gc(0xFFFFFF, 0xFFFFFF, 0xE4E7EC),
    anc_hero: gc(0xFFFFFF, 0xFFFFFF, 0xE4E7EC),
    sound_hero: gc(0xFFFFFF, 0xFFFFFF, 0xE4E7EC),
    scene_hero: gc(0xFFFFFF, 0xFFFFFF, 0xE4E7EC),
    light_hero: gc(0xFFFFFF, 0xFFFFFF, 0xE4E7EC),
};

/// 当前生效的调色板。
pub fn pal() -> &'static Palette {
    if is_light() {
        &LIGHT_PALETTE
    } else {
        &DARK_PALETTE
    }
}

/// 用渐变三色生成线性渐变。
pub fn linear_gradient(g: GradientColors, angle: f32) -> Gradient {
    Gradient::linear(angle, g.from, g.to)
}

/// 按外观模式生成 cpui 控件主题（输入框、开关、弹层、滚动条等使用）。
pub fn build_theme(mode: UiTheme) -> Theme {
    let (p, dark) = match mode {
        UiTheme::Dark => (&DARK_PALETTE, true),
        UiTheme::Light => (&LIGHT_PALETTE, false),
    };
    let mut t = if dark { Theme::dark() } else { Theme::light() };
    t.background = p.bg;
    t.foreground = p.text;
    t.surface = p.card;
    t.muted = p.muted_bg;
    t.muted_foreground = p.muted;
    t.border = p.border;
    t.border_strong = p.border_light;
    t.accent = p.accent;
    t.accent_hover = p.accent_hover;
    t.accent_active = p.accent_active;
    t.accent_foreground = p.accent_fg;
    t.switch_thumb_off = p.switch_thumb_off;
    t.secondary = p.secondary;
    t.secondary_foreground = p.text;
    t.danger = p.danger;
    t.danger_hover = p.danger_hover;
    t.danger_active = p.danger_active;
    t.danger_foreground = p.danger_fg;
    t.success = p.success;
    t.success_foreground = p.success_fg;
    t.warning = p.warning;
    t.warning_foreground = p.warning_fg;
    t.ring = p.accent.alpha(0.45);
    t.shadow = Color::hex(0x000000).alpha(if dark { 0.45 } else { 0.18 });
    t.scrim = Color::hex(0x05070D).alpha(if dark { 0.65 } else { 0.35 });
    t.tooltip = p.tooltip;
    t.tooltip_foreground = p.tooltip_fg;
    t.selection = p.accent.alpha(if dark { 0.35 } else { 0.22 });
    t.font_size = 14.0;
    t.font_size_sm = 12.0;
    t.font_size_heading = 20.0;
    t.font_size_title = 26.0;
    t.radius_sm = 6.0;
    t.radius = 10.0;
    t.radius_lg = 14.0;
    t.control_height_sm = 28.0;
    t.control_height = 36.0;
    t.control_height_lg = 42.0;
    t.row_height = 34.0;
    t.spacing = 10.0;
    t
}

impl UiTheme {
    pub fn appearance(self) -> Appearance {
        match self {
            UiTheme::Dark => Appearance::Dark,
            UiTheme::Light => Appearance::Light,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            UiTheme::Dark => "黑暗模式",
            UiTheme::Light => "明亮模式",
        }
    }
}

// ---------------- 页面与运行状态 ----------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Overview,
    /// 极简控制页：音量、降噪、音效、场景、灯光与蓝牙名称集中在同一页直接控制
    Control,
    Anc,
    Sound,
    Scene,
    Light,
    Settings,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LightGroup {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub brightness: u8,
    pub speed: u8,
}

impl LightGroup {
    pub fn rgb(&self) -> Color {
        Color {
            r: self.r as f32 / 255.0,
            g: self.g as f32 / 255.0,
            b: self.b as f32 / 255.0,
            a: 1.0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct LightState {
    pub array_type: u8,
    pub current: u8,
    pub groups: BTreeMap<u8, LightGroup>,
    pub known: bool,
}

impl LightState {
    fn new() -> LightState {
        LightState {
            array_type: 0,
            current: 0,
            groups: BTreeMap::new(),
            known: false,
        }
    }

    /// 某个灯效尚未有记录时使用的默认参数（中等亮度 / 速度，主色为蓝紫）。
    pub fn default_group(opt: &LightOption) -> LightGroup {
        let mid_b = (opt.bright_min + opt.bright_max) / 2.0;
        let mid_r = (opt.rate_min + opt.rate_max) / 2.0;
        let brightness = if opt.bright {
            (mid_b * opt.bright_mag).round().clamp(0.0, 100.0) as u8
        } else {
            0
        };
        let speed = if opt.rate { mid_r.round().clamp(0.0, 10.0) as u8 } else { 0 };
        LightGroup { r: 124, g: 108, b: 255, brightness, speed }
    }

    pub fn group_for(&self, opt: &LightOption) -> LightGroup {
        self.groups.get(&opt.index).copied().unwrap_or_else(|| LightState::default_group(opt))
    }
}

/// 一台已连接设备的运行期状态（由各指令回包逐步填充）。
#[derive(Clone, Debug)]
pub struct DeviceRuntime {
    pub path: String,
    pub pid: u16,
    pub vid: u16,
    pub product: String,
    pub is_demo: bool,
    pub caps: Option<Caps>,
    pub caps_timed_out: bool,
    pub bt_name: Option<String>,
    pub mac: Option<String>,
    pub version: Option<String>,
    pub battery: Option<u8>,
    pub anc_type: u8,
    /// 0 起的选项下标
    pub anc_index: u8,
    pub anc_db: i8,
    pub anc_known: bool,
    pub eq_type_raw: u8,
    pub eq_index: u8,
    pub scene_type: u8,
    pub scene_index: u8,
    pub scene_known: bool,
    pub light: LightState,
    pub volume_max: u8,
    pub volume_cur: u8,
    pub volume_known: bool,
    pub bass_raw: u8,
    pub bass_known: bool,
    /// 偏好配置键：`mac:<MAC>` 或 `pid:<PID>`
    pub profile_key: String,
    pub restore_at: Instant,
    pub restore_done: bool,
}

impl DeviceRuntime {
    fn new(path: String, pid: u16, vid: u16, product: String, is_demo: bool, now: Instant) -> DeviceRuntime {
        DeviceRuntime {
            path,
            pid,
            vid,
            product,
            is_demo,
            caps: None,
            caps_timed_out: false,
            bt_name: None,
            mac: None,
            version: None,
            battery: None,
            anc_type: 0,
            anc_index: 0,
            anc_db: 0,
            anc_known: false,
            eq_type_raw: 0,
            eq_index: 0,
            scene_type: 0,
            scene_index: 0,
            scene_known: false,
            light: LightState::new(),
            volume_max: 30,
            volume_cur: 0,
            volume_known: false,
            bass_raw: 6,
            bass_known: false,
            profile_key: String::new(),
            restore_at: now + Duration::from_millis(300),
            restore_done: false,
        }
    }

    /// 当前生效的 EQ 类型（Halo Space 系列强制为 0x07）。
    pub fn eq_type(&self) -> u8 {
        let raw = match &self.caps {
            Some(c) => c.eq,
            None => self.eq_type_raw,
        };
        catalog::effective_eq_type(self.pid, raw)
    }

    pub fn anc_option(&self) -> Option<catalog::AncOption> {
        catalog::anc_options(self.anc_type)
            .iter()
            .find(|o| o.index == self.anc_index)
            .copied()
    }

    pub fn eq_option(&self) -> Option<catalog::EqOption> {
        catalog::eq_options(self.eq_type())
            .iter()
            .find(|o| o.index == self.eq_index)
            .copied()
    }

    pub fn scene_option(&self) -> Option<catalog::SceneOption> {
        if !self.scene_known {
            return None;
        }
        catalog::scene_options(self.scene_type)
            .iter()
            .find(|o| o.index == self.scene_index)
            .copied()
    }

    pub fn light_options(&self) -> &'static [LightOption] {
        crate::light_cfg::light_options(self.light.array_type, self.pid)
    }

    pub fn current_light_option(&self) -> Option<LightOption> {
        self.light_options()
            .iter()
            .find(|o| o.index == self.light.current)
            .copied()
    }

    pub fn bass_level(&self) -> i32 {
        self.bass_raw as i32 - 6
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ReqKind {
    Query,
    Set,
}

struct Pending {
    payload: Vec<u8>,
    kind: ReqKind,
    attempts: u8,
    max_attempts: u8,
    next_at: Instant,
    notify: Option<(&'static str, &'static str)>,
}

#[derive(Default)]
struct Debounce {
    anc_at: Option<Instant>,
    bass_at: Option<Instant>,
    light_at: Option<Instant>,
    volume_at: Option<Instant>,
}

impl Debounce {
    fn clear(&mut self) {
        *self = Debounce::default();
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ToastTone {
    Success,
    Info,
    Warning,
    Danger,
}

pub struct ToastMsg {
    pub title: String,
    pub desc: Option<String>,
    pub tone: ToastTone,
    /// 同一组提示共用一个逻辑位置：新提示出现前先关闭同组上一条，保证文字始终是最新的。
    pub group: String,
}

const QUERY_RETRY: Duration = Duration::from_millis(350);
const SET_RETRY: Duration = Duration::from_millis(320);

fn min_dur(slot: &mut Option<Duration>, d: Duration) {
    *slot = Some(match *slot {
        Some(s) => s.min(d),
        None => d,
    });
}

/// 后台更新线程回传的消息。
pub enum UpdateMsg {
    CheckDone(Result<ReleaseInfo, String>),
    Progress(u64, Option<u64>),
    DownloadDone(Result<PathBuf, String>),
}

/// 设置页「软件更新」区域的界面状态。
#[derive(Default)]
pub struct UpdateUi {
    pub checking: bool,
    pub downloading: bool,
    pub status: Option<String>,
    pub error: Option<String>,
    pub latest: Option<ReleaseInfo>,
    pub progress: Option<(u64, Option<u64>)>,
}

pub struct RSTempoHubApp {
    cmd_tx: Sender<UiCommand>,
    evt_rx: Receiver<Event>,
    waker_set: bool,
    waker: Option<Waker>,

    settings: AppSettings,
    settings_error: Option<String>,
    autostart: bool,

    scanning: bool,
    conn: Option<DeviceRuntime>,

    page: Page,
    /// 上一帧的页面，用于检测页面切换并触发过渡动画
    last_page: Page,
    /// 页面切换动画的方向翻转标记（每次切页翻转一次，驱动 CPUI 动画从 0→1 重新开始）
    page_anim_flip: bool,
    pending: HashMap<u16, Pending>,
    debounce: Debounce,
    toasts: Vec<ToastMsg>,
    /// 每条提示的唯一编号（CPUI toast key），避免复用旧 key 时被压在栈底不更新
    toast_seq: u64,
    /// 提示分组 → 最近一次展示的编号
    toast_groups: HashMap<String, u64>,
    /// 动效时钟起点（`App::paint` 中计算动画时间）
    anim_start: Instant,
    /// 灯光页预览参数快照：(r, g, b, 亮度 0..1, 速度 0..1)
    anim_light: (u8, u8, u8, f32, f32),
    /// 极简控制页设备卡片的电量百分比快照（电量进度环）
    anim_battery: u8,

    rename_input: String,
    rename_dirty: bool,
    rename_pending: Option<String>,

    /// 灯光页常驻调色面板的状态
    picker: controls::PickerState,
    /// 颜色十六进制输入框
    color_hex_input: String,
    color_hex_dirty: bool,

    update_tx: Sender<UpdateMsg>,
    update_rx: Receiver<UpdateMsg>,
    upd: UpdateUi,

    /// 开机自启动启动时，首帧渲染后立即最小化到任务栏
    start_minimized: bool,
    /// 系统托盘图标（音量滑动条 / 场景按钮快捷面板）
    tray: Option<TrayHandle>,
    /// 上次同步到托盘的状态签名，避免每帧重建面板状态
    tray_sig: Option<(bool, u16, bool, u8, u8, bool, u8, u8, bool, bool)>,
    /// 请求在下一轮后台更新中隐藏主窗口（点击关闭按钮且设置为后台运行时）
    pending_hide: bool,
    /// 是否已显式设置过主窗口图标
    icon_applied: bool,
}

impl RSTempoHubApp {
    pub fn new(startup: bool, demo: bool) -> RSTempoHubApp {
        let (cmd_tx, cmd_rx) = channel::<UiCommand>();
        let (evt_tx, evt_rx) = channel::<Event>();
        let (update_tx, update_rx) = channel::<UpdateMsg>();
        worker::spawn(cmd_rx, evt_tx, demo);
        let settings = AppSettings::load();
        let autostart = settings::is_autostart_enabled();
        let mut app = RSTempoHubApp {
            cmd_tx,
            evt_rx,
            waker_set: false,
            waker: None,
            settings,
            settings_error: None,
            autostart,
            scanning: true,
            conn: None,
            page: Page::Overview,
            last_page: Page::Overview,
            page_anim_flip: false,
            pending: HashMap::new(),
            debounce: Debounce::default(),
            toasts: Vec::new(),
            toast_seq: 0,
            toast_groups: HashMap::new(),
            anim_start: Instant::now(),
            anim_light: (124, 108, 255, 0.55, 0.3),
            anim_battery: 0,
            rename_input: String::new(),
            rename_dirty: false,
            rename_pending: None,
            picker: controls::PickerState::new(),
            color_hex_input: String::new(),
            color_hex_dirty: false,
            update_tx,
            update_rx,
            upd: UpdateUi::default(),
            start_minimized: startup,
            tray: None,
            tray_sig: None,
            pending_hide: false,
            icon_applied: false,
        };
        if startup {
            app.push_toast(
                "已通过开机自启动启动",
                Some("正在连接设备，并自动恢复上次保存的调节项。".into()),
                ToastTone::Info,
            );
        }
        app
    }

    // ---------------- 提示消息 ----------------

    pub fn push_toast(&mut self, title: impl Into<String>, desc: Option<String>, tone: ToastTone) {
        let title = title.into();
        let group = title.clone();
        self.toasts.push(ToastMsg { title, desc, tone, group });
    }

    /// 同一分组（如同一设置开关）的提示会互相替换：新的提示先关闭上一条再弹出，
    /// 多次切换时右下角文字始终随最新状态变化。
    pub fn push_toast_in(
        &mut self,
        group: &str,
        title: impl Into<String>,
        desc: Option<String>,
        tone: ToastTone,
    ) {
        self.toasts.push(ToastMsg {
            title: title.into(),
            desc,
            tone,
            group: group.to_string(),
        });
    }

    pub fn toast_success(&mut self, title: impl Into<String>, desc: Option<String>) {
        self.push_toast(title, desc, ToastTone::Success);
    }

    pub fn toast_info(&mut self, title: impl Into<String>, desc: Option<String>) {
        self.push_toast(title, desc, ToastTone::Info);
    }

    pub fn toast_warning(&mut self, title: impl Into<String>, desc: Option<String>) {
        self.push_toast(title, desc, ToastTone::Warning);
    }

    // ---------------- 底层发送 ----------------

    fn send(&self, index: u16, payload: Vec<u8>) {
        let _ = self.cmd_tx.send(UiCommand::Send { index, payload });
    }

    fn send_query(&mut self, index: u16, payload: Vec<u8>, now: Instant, notify: Option<(&'static str, &'static str)>) {
        self.pending.insert(
            index,
            Pending {
                payload: payload.clone(),
                kind: ReqKind::Query,
                attempts: 1,
                max_attempts: 3,
                next_at: now + QUERY_RETRY,
                notify,
            },
        );
        self.send(index, payload);
    }

    fn send_set(&mut self, index: u16, payload: Vec<u8>, now: Instant, notify: Option<(&'static str, &'static str)>) {
        self.pending.insert(
            index,
            Pending {
                payload: payload.clone(),
                kind: ReqKind::Set,
                attempts: 1,
                max_attempts: 2,
                next_at: now + SET_RETRY,
                notify,
            },
        );
        self.send(index, payload);
    }

    /// 灯光设置不做重试（按原版行为只发送一次）。
    fn send_light_set(&mut self, payload: Vec<u8>) {
        self.pending.remove(&CM_MOOD_LIGHT_SET);
        self.send(CM_MOOD_LIGHT_SET, payload);
    }

    // ---------------- 定时任务 ----------------

    fn tick_pending(&mut self, now: Instant) {
        if self.conn.is_none() {
            self.pending.clear();
            return;
        }
        let mut resend: Vec<(u16, Vec<u8>)> = Vec::new();
        let mut finished: Vec<u16> = Vec::new();
        for (&index, p) in self.pending.iter_mut() {
            if now >= p.next_at {
                if p.attempts < p.max_attempts {
                    p.attempts += 1;
                    p.next_at = now + if p.kind == ReqKind::Query { QUERY_RETRY } else { SET_RETRY };
                    resend.push((index, p.payload.clone()));
                } else {
                    finished.push(index);
                }
            }
        }
        for index in finished {
            if let Some(p) = self.pending.remove(&index) {
                if index == CM_DEVICE_FUNCTION {
                    if let Some(rt) = self.conn.as_mut() {
                        rt.caps_timed_out = true;
                    }
                }
                if let Some((title, desc)) = p.notify {
                    self.push_toast(title, Some(desc.to_string()), ToastTone::Warning);
                }
            }
        }
        for (index, payload) in resend {
            self.send(index, payload);
        }
    }

    fn tick_debounce(&mut self, now: Instant) {
        if self.conn.is_none() {
            self.debounce.clear();
            return;
        }
        let mut sends: Vec<(u16, Vec<u8>)> = Vec::new();
        if self.debounce.anc_at.is_some_and(|at| now >= at) {
            self.debounce.anc_at = None;
            if let Some(rt) = self.conn.as_ref() {
                if rt.anc_known {
                    sends.push((CM_ANC_SET, anc_set_payload(rt)));
                }
            }
        }
        if self.debounce.bass_at.is_some_and(|at| now >= at) {
            self.debounce.bass_at = None;
            if let Some(rt) = self.conn.as_ref() {
                sends.push((CM_BASS_SET, vec![rt.bass_raw.min(12)]));
            }
        }
        if self.debounce.volume_at.is_some_and(|at| now >= at) {
            self.debounce.volume_at = None;
            if let Some(rt) = self.conn.as_ref() {
                sends.push((CM_VOLUME_SET, vec![rt.volume_cur.min(rt.volume_max.max(1))]));
            }
        }
        if self.debounce.light_at.is_some_and(|at| now >= at) {
            self.debounce.light_at = None;
            if let Some(rt) = self.conn.as_ref() {
                if let Some(opt) = rt.current_light_option() {
                    let g = rt.light.group_for(&opt);
                    let payload = vec![rt.light.array_type, opt.index, g.r, g.g, g.b, g.brightness, g.speed];
                    self.send_light_set(payload);
                }
            }
        }
        for (index, payload) in sends {
            self.send_set(index, payload, now, None);
        }
    }

    /// 在读取完设备能力后，查询设备当前的实际状态。
    fn query_device_state(&mut self, now: Instant) {
        let Some(rt) = self.conn.clone() else { return; };
        let caps = rt.caps.as_ref();
        self.send_query(CM_ANC_QUERY, vec![], now, None);
        self.send_query(CM_SCENE_QUERY, vec![], now, None);
        self.send_query(CM_EQ_QUERY, vec![], now, None);
        if caps.map(|c| c.show_battery).unwrap_or(true) {
            self.send_query(CM_BATTERY_QUERY, vec![], now, None);
        }
        if caps.map(|c| c.volume).unwrap_or(true) {
            self.send_query(CM_VOLUME_QUERY, vec![], now, None);
        }
        if caps.map(|c| c.bass_adjust).unwrap_or(true) {
            self.send_query(CM_BASS_QUERY, vec![], now, None);
        }
        if caps.map(|c| c.lighting()).unwrap_or(true) {
            self.send_query(CM_MOOD_LIGHT_QUERY, vec![], now, None);
        }
    }

    fn tick_restore(&mut self, now: Instant) {
        let Some(rt) = self.conn.as_ref() else { return; };
        if rt.restore_done || now < rt.restore_at {
            return;
        }
        let caps_ready = rt.caps.is_some()
            || rt.caps_timed_out
            || now >= rt.restore_at + Duration::from_millis(500);
        if !caps_ready {
            return;
        }
        let wait_mac = rt.caps.as_ref().map(|c| c.query_mac).unwrap_or(true);
        let mac_ready = rt.mac.is_some() || !wait_mac || now >= rt.restore_at + Duration::from_millis(350);
        if mac_ready {
            self.do_restore(now);
        }
    }

    // ---------------- 自动恢复上次保存的调节 ----------------

    fn do_restore(&mut self, now: Instant) {
        let Some(snap) = self.conn.clone() else { return; };
        let pid = snap.pid;
        let key = if !snap.profile_key.is_empty() {
            snap.profile_key.clone()
        } else if let Some(mac) = &snap.mac {
            format!("mac:{mac}")
        } else {
            format!("pid:{pid}")
        };
        if let Some(rt) = self.conn.as_mut() {
            rt.restore_done = true;
            rt.profile_key = key.clone();
        }
        let caps = snap.caps.clone();
        let profile = self.settings.profiles.get(&key).cloned();
        let mut applied: Vec<&'static str> = Vec::new();

        if self.settings.auto_apply {
            if let Some(p) = &profile {
                // 1) 降噪
                if let Some(a) = &p.anc {
                    if caps.as_ref().map(|c| c.denoise_mode).unwrap_or(true) {
                        let anc_type = if snap.anc_type != 0 { snap.anc_type } else { a.anc_type };
                        if let Some(opt) = catalog::anc_options(anc_type).iter().find(|o| o.index == a.index).copied() {
                            let db = a.db.unwrap_or(snap.anc_db).clamp(-6, 6);
                            let mut payload = vec![anc_type, opt.index + 1];
                            if opt.ambient {
                                payload.push(db as u8);
                            }
                            self.send_set(CM_ANC_SET, payload, now, None);
                            self.debounce.anc_at = None;
                            if let Some(rt) = self.conn.as_mut() {
                                rt.anc_type = anc_type;
                                rt.anc_index = opt.index;
                                rt.anc_db = db;
                                rt.anc_known = true;
                            }
                            applied.push("降噪");
                        }
                    }
                }
                // 2) 音效
                if let Some(e) = &p.eq {
                    let eq_type = caps
                        .as_ref()
                        .map(|c| catalog::effective_eq_type(pid, c.eq))
                        .unwrap_or(e.eq_type);
                    if e.eq_type == eq_type && catalog::eq_options(eq_type).iter().any(|o| o.index == e.index) {
                        self.send_set(CM_EQ_SET, vec![e.index], now, None);
                        if let Some(rt) = self.conn.as_mut() {
                            rt.eq_index = e.index;
                        }
                        applied.push("音效");
                    }
                }
                // 3) 场景
                if let Some(s) = &p.scene {
                    if catalog::scene_options(s.scene_type).iter().any(|o| o.index == s.index) {
                        self.send_set(CM_SCENE_SET, vec![s.index, s.scene_type], now, None);
                        if let Some(rt) = self.conn.as_mut() {
                            rt.scene_type = s.scene_type;
                            rt.scene_index = s.index;
                            rt.scene_known = true;
                        }
                        applied.push("场景");
                    }
                }
                // 4) 灯光（单次发送，不重试）
                if let Some(l) = &p.light {
                    if caps.as_ref().map(|c| c.lighting()).unwrap_or(true) {
                        let payload = vec![l.array_type, l.effect, l.r, l.g, l.b, l.brightness, l.speed];
                        self.send_light_set(payload);
                        self.debounce.light_at = None;
                        if let Some(rt) = self.conn.as_mut() {
                            rt.light.array_type = l.array_type;
                            rt.light.current = l.effect;
                            rt.light.groups.insert(
                                l.effect,
                                LightGroup { r: l.r, g: l.g, b: l.b, brightness: l.brightness, speed: l.speed },
                            );
                            rt.light.known = true;
                        }
                        applied.push("灯光");
                    }
                }
                // 5) 低音
                if let Some(b) = &p.bass {
                    if caps.as_ref().map(|c| c.bass_adjust).unwrap_or(true) {
                        let raw = (b.level.clamp(-6, 6) + 6) as u8;
                        self.send_set(CM_BASS_SET, vec![raw], now, None);
                        if let Some(rt) = self.conn.as_mut() {
                            rt.bass_raw = raw;
                            rt.bass_known = true;
                        }
                        applied.push("低音");
                    }
                }
                // 6) 音量
                if let Some(v) = &p.volume {
                    if caps.as_ref().map(|c| c.volume).unwrap_or(true) {
                        let vol = if snap.volume_known { v.volume.min(snap.volume_max.max(1)) } else { v.volume };
                        self.send_set(CM_VOLUME_SET, vec![vol], now, None);
                        self.debounce.volume_at = None;
                        if let Some(rt) = self.conn.as_mut() {
                            rt.volume_cur = vol;
                            rt.volume_known = true;
                        }
                        applied.push("音量");
                    }
                }
            }
        }

        if !applied.is_empty() {
            self.toast_success("已自动应用上次保存的设置", Some(format!("已恢复：{}", applied.join(" · "))));
        }
        // 重新读取设备真实状态，确保界面与设备一致
        self.query_device_state(now);
    }

    // ---------------- 后台事件 ----------------

    fn process_events(&mut self, now: Instant) {
        loop {
            match self.evt_rx.try_recv() {
                Ok(ev) => self.handle_event(ev, now),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => break,
            }
        }
    }

    fn handle_event(&mut self, ev: Event, now: Instant) {
        match ev {
            Event::Scanning => {
                if self.conn.is_none() {
                    self.scanning = true;
                }
            }
            Event::Connected { path, pid, vid, product, is_demo } => {
                self.scanning = false;
                self.pending.clear();
                self.debounce.clear();
                self.rename_input.clear();
                self.rename_dirty = false;
                self.rename_pending = None;
                let rt = DeviceRuntime::new(path, pid, vid, product.clone(), is_demo, now);
                self.conn = Some(rt);
                // 握手成功后先查询功能位图（D8）
                self.send_query(
                    CM_DEVICE_FUNCTION,
                    vec![],
                    now,
                    Some(("未能读取设备功能信息", "已切换为通用模式，部分选项可能无法显示。")),
                );
                if is_demo {
                    self.toast_info("已进入演示模式", Some("已模拟连接 Halo Space（PID 57416），所有操作均在本地模拟。".into()));
                } else {
                    self.toast_success("设备已连接", Some(format!("{product} · 正在读取设备信息…")));
                }
            }
            Event::Disconnected { reason } => {
                let was = self.conn.take();
                self.pending.clear();
                self.debounce.clear();
                self.rename_pending = None;
                self.scanning = true;
                if let Some(rt) = was {
                    if !rt.is_demo {
                        if let Some(r) = reason {
                            if !r.is_empty() {
                                self.toast_warning("设备连接已断开", Some(r));
                            }
                        }
                    }
                }
            }
            Event::Report { index, payload } => self.handle_report(index, payload, now),
        }
    }

    fn handle_report(&mut self, index: u16, payload: Vec<u8>, now: Instant) {
        // 收到任意回包都说明该指令已被设备处理（无论成功与否）
        self.pending.remove(&index);
        if index == CM_ERROR {
            let code = payload.first().copied().unwrap_or(0);
            self.toast_warning("设备返回错误", Some(catalog::error_text(code).to_string()));
            return;
        }
        if self.conn.is_none() {
            return;
        }
        match index {
            CM_DEVICE_FUNCTION => self.on_caps(&payload, now),
            CM_NAME_QUERY => {
                let name = clean_name(&payload);
                if name.is_empty() {
                    return;
                }
                let key = if let Some(rt) = self.conn.as_mut() {
                    rt.bt_name = Some(name.clone());
                    rt.profile_key.clone()
                } else {
                    String::new()
                };
                if !self.rename_dirty {
                    self.rename_input = name.clone();
                }
                if !key.is_empty() {
                    if let Some(p) = self.settings.profiles.get_mut(&key) {
                        if p.bt_name.as_deref() != Some(name.as_str()) {
                            p.bt_name = Some(name);
                            self.save_settings();
                        }
                    }
                }
            }
            CM_MAC_QUERY => {
                let mac = format_mac(&payload);
                if mac.is_empty() {
                    return;
                }
                let key = format!("mac:{mac}");
                if let Some(rt) = self.conn.as_mut() {
                    rt.mac = Some(mac);
                    if rt.profile_key.is_empty() || rt.profile_key.starts_with("pid:") {
                        rt.profile_key = key;
                    }
                }
            }
            CM_VERSION_QUERY => {
                if let Some(v) = format_version(&payload) {
                    if let Some(rt) = self.conn.as_mut() {
                        rt.version = Some(v);
                    }
                }
            }
            CM_BATTERY_QUERY => {
                if let Some(&b) = payload.first() {
                    if let Some(rt) = self.conn.as_mut() {
                        rt.battery = Some(b.min(100));
                    }
                }
            }
            CM_ANC_QUERY => {
                if payload.len() >= 2 {
                    if let Some(rt) = self.conn.as_mut() {
                        rt.anc_type = payload[0];
                        rt.anc_index = payload[1].saturating_sub(1);
                        if let Some(&d) = payload.get(2) {
                            rt.anc_db = (d as i8).clamp(-6, 6);
                        }
                        rt.anc_known = true;
                    }
                }
            }
            CM_EQ_QUERY => {
                if let Some(&i) = payload.first() {
                    if let Some(rt) = self.conn.as_mut() {
                        rt.eq_index = i;
                    }
                }
            }
            CM_EQ_SET => {
                if payload.first().copied().unwrap_or(0) != 1 {
                    self.toast_warning(
                        "切换音效失败",
                        Some("设备拒绝了该音效模式，已重新读取设备当前状态。".into()),
                    );
                    self.send_query(CM_EQ_QUERY, vec![], now, None);
                }
            }
            CM_SCENE_QUERY => {
                if payload.len() >= 2 {
                    if let Some(rt) = self.conn.as_mut() {
                        rt.scene_index = payload[0];
                        rt.scene_type = payload[1];
                        rt.scene_known = true;
                    }
                }
            }
            CM_SCENE_SET => {
                if let Some(&rr) = payload.first() {
                    if let Some(rt) = self.conn.as_mut() {
                        rt.scene_index = rr;
                        rt.scene_known = true;
                    }
                }
            }
            CM_VOLUME_QUERY => {
                if payload.len() >= 2 {
                    if let Some(rt) = self.conn.as_mut() {
                        rt.volume_max = payload[0].max(1);
                        rt.volume_cur = payload[1].min(rt.volume_max);
                        rt.volume_known = true;
                    }
                }
            }
            CM_BASS_QUERY => {
                let raw = if payload.len() >= 2 {
                    payload[1]
                } else if !payload.is_empty() {
                    payload[0]
                } else {
                    return;
                };
                if let Some(rt) = self.conn.as_mut() {
                    rt.bass_raw = raw.min(12);
                    rt.bass_known = true;
                }
            }
            CM_MOOD_LIGHT_QUERY => {
                if let Some(rt) = self.conn.as_mut() {
                    parse_light_reply(&mut rt.light, &payload);
                }
            }
            CM_NAME_SET => {
                let sent = self.rename_pending.take();
                let ok = payload.first().copied().unwrap_or(0) == 1;
                if ok {
                    let name = sent.unwrap_or_default();
                    let key = if let Some(rt) = self.conn.as_mut() {
                        rt.bt_name = Some(name.clone());
                        rt.profile_key.clone()
                    } else {
                        String::new()
                    };
                    self.rename_input = name.clone();
                    self.rename_dirty = false;
                    if !key.is_empty() {
                        if let Some(p) = self.settings.profiles.get_mut(&key) {
                            p.bt_name = Some(name.clone());
                        }
                        self.save_settings();
                    }
                    self.toast_success("设备名称已更新", Some(format!("新名称为「{name}」")));
                } else {
                    self.toast_warning(
                        "设备名称修改失败",
                        Some("请确认名称不为空、不超过长度限制，然后重试。".into()),
                    );
                }
            }
            _ => {}
        }
    }

    fn on_caps(&mut self, payload: &[u8], now: Instant) {
        let caps = Caps::parse(payload);
        if let Some(rt) = self.conn.as_mut() {
            rt.eq_type_raw = caps.eq;
            rt.caps = Some(caps.clone());
            rt.caps_timed_out = false;
        }
        if caps.query_name {
            self.send_query(CM_NAME_QUERY, vec![], now, None);
        }
        if caps.query_mac {
            self.send_query(CM_MAC_QUERY, vec![], now, None);
        }
        if caps.query_version {
            self.send_query(CM_VERSION_QUERY, vec![], now, None);
        }
        self.query_device_state(now);
    }

    // ---------------- 配置持久化 ----------------

    fn save_settings(&mut self) {
        if let Err(e) = self.settings.save() {
            if self.settings_error.as_deref() != Some(e.as_str()) {
                self.settings_error = Some(e.clone());
                self.push_toast("保存配置失败", Some(e), ToastTone::Danger);
            }
        } else {
            self.settings_error = None;
        }
    }

    fn with_profile(&mut self, f: impl FnOnce(&mut DeviceProfile)) {
        let Some(rt) = self.conn.as_ref() else { return; };
        if rt.profile_key.is_empty() {
            return;
        }
        let key = rt.profile_key.clone();
        let pid = rt.pid;
        let entry = self.settings.profiles.entry(key).or_default();
        entry.pid = Some(pid);
        f(entry);
        self.save_settings();
    }

    fn persist_light(&mut self) {
        let Some(rt) = self.conn.clone() else { return; };
        let Some(opt) = rt.current_light_option() else { return; };
        let g = rt.light.group_for(&opt);
        let setting = LightSetting {
            array_type: rt.light.array_type,
            effect: opt.index,
            r: g.r,
            g: g.g,
            b: g.b,
            brightness: g.brightness,
            speed: g.speed,
        };
        self.with_profile(|p| p.light = Some(setting));
    }

    // ---------------- 用户操作 ----------------

    pub fn rescan(&mut self) {
        if self.conn.as_ref().is_some_and(|r| r.is_demo) {
            return;
        }
        self.conn = None;
        self.pending.clear();
        self.debounce.clear();
        self.scanning = true;
        let _ = self.cmd_tx.send(UiCommand::Rescan);
    }

    pub fn enter_demo(&mut self) {
        self.pending.clear();
        self.debounce.clear();
        self.scanning = true;
        let _ = self.cmd_tx.send(UiCommand::SetDemo(true));
    }

    pub fn exit_demo(&mut self) {
        let _ = self.cmd_tx.send(UiCommand::SetDemo(false));
        self.toast_info("已退出演示模式", Some("正在重新搜索已连接的 EDIFIER 设备…".into()));
    }

    pub fn choose_anc(&mut self, index: u8, now: Instant) {
        let Some(rt) = self.conn.clone() else { return; };
        let Some(opt) = catalog::anc_options(rt.anc_type).iter().find(|o| o.index == index).copied() else { return; };
        let db = rt.anc_db.clamp(-6, 6);
        let mut payload = vec![rt.anc_type, index + 1];
        if opt.ambient {
            payload.push(db as u8);
        }
        if let Some(rt) = self.conn.as_mut() {
            rt.anc_index = index;
            rt.anc_known = true;
        }
        self.debounce.anc_at = None;
        self.send_set(CM_ANC_SET, payload, now, Some(("切换降噪模式失败", "设备未响应该操作，请检查连接后重试。")));
        let anc_type = rt.anc_type;
        self.with_profile(move |p| {
            p.anc = Some(AncSetting { anc_type, index, db: Some(db) });
        });
    }

    pub fn set_anc_db(&mut self, db: i8, now: Instant) {
        let db = db.clamp(-6, 6);
        let Some(rt) = self.conn.as_mut() else { return; };
        rt.anc_db = db;
        let anc_type = rt.anc_type;
        let index = rt.anc_index;
        self.debounce.anc_at = Some(now + Duration::from_millis(160));
        self.with_profile(move |p| {
            p.anc = Some(AncSetting { anc_type, index, db: Some(db) });
        });
    }

    pub fn choose_eq(&mut self, index: u8, now: Instant) {
        let Some(rt) = self.conn.clone() else { return; };
        let eq_type = rt.eq_type();
        if eq_type == 0 || !catalog::eq_options(eq_type).iter().any(|o| o.index == index) {
            return;
        }
        if let Some(rt) = self.conn.as_mut() {
            rt.eq_index = index;
        }
        self.send_set(CM_EQ_SET, vec![index], now, Some(("音效切换失败", "设备未响应该操作，请检查连接后重试。")));
        self.with_profile(move |p| p.eq = Some(EqSetting { eq_type, index }));
    }

    pub fn choose_scene(&mut self, index: u8, now: Instant) {
        let Some(rt) = self.conn.clone() else { return; };
        if !rt.scene_known || rt.scene_type == 0 {
            return;
        }
        let scene_type = rt.scene_type;
        if !catalog::scene_options(scene_type).iter().any(|o| o.index == index) {
            return;
        }
        if let Some(rt) = self.conn.as_mut() {
            rt.scene_index = index;
        }
        self.send_set(CM_SCENE_SET, vec![index, scene_type], now, Some(("场景切换失败", "设备未响应该操作，请检查连接后重试。")));
        self.with_profile(move |p| p.scene = Some(SceneSetting { scene_type, index }));
    }

    pub fn choose_light_effect(&mut self, index: u8, now: Instant) {
        let Some(rt) = self.conn.clone() else { return; };
        let Some(opt) = rt.light_options().iter().find(|o| o.index == index).copied() else { return; };
        let default_group = LightState::default_group(&opt);
        if let Some(rt) = self.conn.as_mut() {
            rt.light.current = index;
            rt.light.groups.entry(index).or_insert(default_group);
        }
        self.debounce.light_at = Some(now + Duration::from_millis(180));
        self.persist_light();
    }

    pub fn update_light_group(&mut self, now: Instant, f: impl FnOnce(&mut LightGroup)) {
        let Some(rt) = self.conn.clone() else { return; };
        let Some(opt) = rt.current_light_option() else { return; };
        if let Some(rt) = self.conn.as_mut() {
            let g = rt.light.groups.entry(opt.index).or_insert_with(|| LightState::default_group(&opt));
            f(g);
            g.brightness = g.brightness.min(100);
            g.speed = g.speed.min(10);
        }
        self.persist_light();
        self.debounce.light_at = Some(now + Duration::from_millis(180));
    }

    pub fn set_bass(&mut self, level: i32, now: Instant) {
        let raw = (level.clamp(-6, 6) + 6) as u8;
        if let Some(rt) = self.conn.as_mut() {
            rt.bass_raw = raw;
            rt.bass_known = true;
        }
        self.debounce.bass_at = Some(now + Duration::from_millis(200));
        self.with_profile(move |p| p.bass = Some(settings::BassSetting { level: raw as i8 - 6 }));
    }

    pub fn set_volume(&mut self, vol: i32, now: Instant) {
        let Some(rt) = self.conn.as_ref() else { return; };
        let max = rt.volume_max.max(1);
        let vol = vol.clamp(0, max as i32) as u8;
        if let Some(rt) = self.conn.as_mut() {
            rt.volume_cur = vol;
            rt.volume_known = true;
        }
        self.debounce.volume_at = Some(now + Duration::from_millis(140));
        self.with_profile(move |p| p.volume = Some(settings::VolumeSetting { volume: vol }));
    }

    /// 切换明亮 / 黑暗模式并立即保存；实际换肤在下一帧 `ui()` 开头生效。
    pub fn set_theme_mode(&mut self, mode: UiTheme) {
        let changed = self.settings.theme != mode;
        if changed {
            self.settings.theme = mode;
        }
        // 无论是否切换都记为「用户主动选择过」，之后启动沿用该模式
        self.settings.theme_chosen = true;
        self.save_settings();
        if changed {
            self.push_toast_in(
                "setting:theme",
                format!("已切换到{}", mode.label()),
                Some("外观设置已保存，下次启动会自动沿用。".into()),
                ToastTone::Success,
            );
        }
    }

    /// 切换「标准分页 / 极简控制页」模式：极简模式下把设备全部控制集中到同一页。
    /// 切换后直接跳到对应页面，由页面过渡动画完成顺滑切换。
    pub fn set_compact_mode(&mut self, compact: bool) {
        if self.settings.compact_control == compact {
            return;
        }
        self.settings.compact_control = compact;
        self.save_settings();
        if compact {
            self.page = if self.conn.is_some() { Page::Control } else { Page::Overview };
            self.push_toast_in(
                "setting:compact_control",
                "已开启极简控制页",
                Some("音量、降噪、音效、场景与灯光集中在同一页直接控制。".into()),
                ToastTone::Info,
            );
        } else {
            self.page = Page::Overview;
            self.push_toast_in(
                "setting:compact_control",
                "已切换为标准页面",
                Some("恢复概览、降噪、音效、场景、灯光分页布局。".into()),
                ToastTone::Info,
            );
        }
    }

    /// 设置点击窗口关闭按钮时的行为：true = 隐藏到托盘并在后台运行，false = 直接退出程序。
    pub fn set_close_to_minimize(&mut self, enabled: bool) {
        self.settings.close_to_minimize = enabled;
        self.save_settings();
        if enabled {
            self.push_toast_in(
                "setting:close_to_minimize",
                "关闭后进入后台",
                Some("窗口会隐藏到系统托盘并在后台继续运行，可从托盘重新打开或退出。".into()),
                ToastTone::Info,
            );
        } else {
            self.push_toast_in(
                "setting:close_to_minimize",
                "关闭后将退出程序",
                Some("点击窗口关闭按钮会直接结束 RSTempoHub。".into()),
                ToastTone::Info,
            );
        }
    }

    // ---------------- 自定义颜色 ----------------

    pub fn save_custom_color(&mut self, r: u8, g: u8, b: u8) {
        let hex = ((r as u32) << 16) | ((g as u32) << 8) | b as u32;
        if self.settings.custom_colors.contains(&hex) {
            self.toast_info("该颜色已在自定义颜色中", None);
            return;
        }
        if self.settings.custom_colors.len() >= 24 {
            self.toast_warning("自定义颜色已满", Some("最多保存 24 个，请先删除不需要的颜色。".into()));
            return;
        }
        self.settings.custom_colors.push(hex);
        self.save_settings();
        self.toast_success("已保存自定义颜色", Some(format!("#{hex:06X}")));
    }

    pub fn remove_custom_color(&mut self, hex: u32) {
        let before = self.settings.custom_colors.len();
        self.settings.custom_colors.retain(|c| *c != hex);
        if self.settings.custom_colors.len() != before {
            self.save_settings();
        }
    }

    // ---------------- 在线更新 ----------------

    pub fn start_check_update(&mut self) {
        if self.upd.checking || self.upd.downloading {
            return;
        }
        self.upd.checking = true;
        self.upd.error = None;
        self.upd.latest = None;
        self.upd.progress = None;
        self.upd.status = Some("正在检查更新…".into());
        let tx = self.update_tx.clone();
        let waker = self.waker.clone();
        std::thread::spawn(move || {
            let res = update::fetch_latest();
            let _ = tx.send(UpdateMsg::CheckDone(res));
            if let Some(w) = waker {
                w.wake();
            }
        });
    }

    pub fn start_download_update(&mut self) {
        if self.upd.checking || self.upd.downloading {
            return;
        }
        let Some(info) = self.upd.latest.clone() else { return; };
        self.save_settings();
        self.upd.downloading = true;
        self.upd.error = None;
        self.upd.progress = Some((0, None));
        self.upd.status = Some(format!("正在下载 {}…", info.exe_name));
        let mirror = self.settings.update_mirror.clone();
        let custom = self.settings.custom_mirror.clone();
        let tx = self.update_tx.clone();
        let waker = self.waker.clone();
        std::thread::spawn(move || {
            let res = update::download_release(&info, &mirror, &custom, |done, total| {
                let _ = tx.send(UpdateMsg::Progress(done, total));
                if let Some(w) = &waker {
                    w.wake();
                }
            });
            let _ = tx.send(UpdateMsg::DownloadDone(res));
            if let Some(w) = waker {
                w.wake();
            }
        });
    }

    fn process_update_msgs(&mut self) {
        loop {
            match self.update_rx.try_recv() {
                Ok(UpdateMsg::CheckDone(res)) => {
                    self.upd.checking = false;
                    match res {
                        Ok(info) => {
                            if update::is_newer(&info.version, APP_VERSION) {
                                self.upd.status = Some(format!("发现新版本 {}", info.tag));
                                self.upd.latest = Some(info);
                            } else {
                                self.upd.status = Some(format!("当前已是最新版本（v{APP_VERSION}）"));
                                self.upd.latest = None;
                            }
                        }
                        Err(e) => {
                            self.upd.status = Some("检查更新失败".into());
                            self.upd.error = Some(e.clone());
                            self.toast_warning("检查更新失败", Some(e));
                        }
                    }
                }
                Ok(UpdateMsg::Progress(done, total)) => {
                    self.upd.progress = Some((done, total));
                }
                Ok(UpdateMsg::DownloadDone(res)) => {
                    self.upd.downloading = false;
                    match res {
                        Ok(path) => {
                            self.upd.status = Some("下载完成，正在替换并重启…".into());
                            match update::apply_and_restart(&path) {
                                Ok(()) => {
                                    // 新版本已启动，退出当前进程
                                    std::process::exit(0);
                                }
                                Err(e) => {
                                    self.upd.status = Some("自动替换失败".into());
                                    self.upd.error = Some(e.clone());
                                    self.toast_warning("更新失败", Some(e));
                                }
                            }
                        }
                        Err(e) => {
                            self.upd.status = Some("下载更新失败".into());
                            self.upd.error = Some(e.clone());
                            self.toast_warning("下载更新失败", Some(e));
                        }
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => break,
            }
        }
    }

    pub fn set_auto_apply(&mut self, enabled: bool) {
        self.settings.auto_apply = enabled;
        self.save_settings();
        if enabled {
            self.push_toast_in(
                "setting:auto_apply",
                "已开启自动应用",
                Some("每次连接设备后将自动恢复上次保存的调节项。".into()),
                ToastTone::Success,
            );
        } else {
            self.push_toast_in(
                "setting:auto_apply",
                "已关闭自动应用",
                Some("之后连接设备时不会自动修改设备设置。".into()),
                ToastTone::Info,
            );
        }
    }

    pub fn change_autostart(&mut self, enabled: bool) {
        match settings::set_autostart(enabled) {
            Ok(()) => {
                self.autostart = settings::is_autostart_enabled();
                if enabled {
                    self.push_toast_in(
                        "setting:autostart",
                        "已开启开机自启动",
                        Some("下次登录 Windows 时会自动启动，并恢复上次保存的调节项。".into()),
                        ToastTone::Success,
                    );
                } else {
                    self.push_toast_in("setting:autostart", "已关闭开机自启动", None, ToastTone::Info);
                }
            }
            Err(e) => {
                self.autostart = settings::is_autostart_enabled();
                self.toast_warning("设置开机自启动失败", Some(e));
            }
        }
    }

    pub fn delete_profile(&mut self, key: &str) {
        let removed = self.settings.profiles.remove(key);
        self.save_settings();
        if let Some(p) = removed {
            let name = p
                .bt_name
                .clone()
                .or(p.display_name.clone())
                .or(p.pid.map(|pid| catalog::product_name(pid).unwrap_or("EDIFIER 设备").to_string()))
                .unwrap_or_else(|| key.to_string());
            self.toast_info("已删除保存的设备配置", Some(format!("「{name}」再次连接时不会自动恢复。")));
        }
    }

    // ---------------- 系统托盘 ----------------

    /// 把当前设备状态同步到托盘菜单（仅在状态变化时更新）。
    fn sync_tray(&mut self) {
        let Some(tray) = &self.tray else { return; };
        let dark = matches!(self.settings.theme, UiTheme::Dark);
        let sig = match &self.conn {
            None => (false, 0u16, false, 0u8, 0u8, dark, 0u8, 0u8, false, false),
            Some(rt) => (
                true,
                rt.pid,
                rt.volume_known,
                rt.volume_cur,
                rt.volume_max,
                dark,
                rt.scene_type,
                rt.scene_index,
                rt.scene_known,
                rt.caps.as_ref().map(|c| c.volume).unwrap_or(false),
            ),
        };
        if self.tray_sig == Some(sig) {
            return;
        }
        self.tray_sig = Some(sig);
        let mut st = TrayState::default();
        st.dark = dark;
        if let Some(rt) = &self.conn {
            st.connected = true;
            st.product = rt.product.clone();
            st.show_volume = rt.volume_known || rt.caps.as_ref().map(|c| c.volume).unwrap_or(false);
            st.volume = rt.volume_cur as i32;
            st.volume_max = rt.volume_max.max(1) as i32;
            if rt.scene_known && rt.scene_type != 0 {
                st.scene = catalog::scene_options(rt.scene_type)
                    .iter()
                    .map(|o| (o.index, o.label.to_string()))
                    .collect();
                st.scene_index = Some(rt.scene_index);
            }
        }
        tray.set_state(st);
    }

    /// 托盘菜单调节音量：立即下发，不等待界面防抖（最小化时没有 UI 帧）。
    fn tray_set_volume(&mut self, target: i32, now: Instant) {
        self.set_volume(target, now);
        self.debounce.volume_at = None;
        let payload = self
            .conn
            .as_ref()
            .filter(|rt| rt.volume_known)
            .map(|rt| vec![rt.volume_cur.min(rt.volume_max.max(1))]);
        if let Some(payload) = payload {
            self.send_set(
                CM_VOLUME_SET,
                payload,
                now,
                Some(("调节音量失败", "设备未响应该操作，请检查连接后重试。")),
            );
        }
    }

    pub fn submit_rename(&mut self, now: Instant) {
        let Some(rt) = self.conn.clone() else { return; };
        let limit = match &rt.caps {
            Some(c) if c.name_limit > 0 => c.name_limit as usize,
            _ => 24,
        };
        let name: String = self.rename_input.trim().chars().take(limit).collect();
        if name.is_empty() {
            self.toast_warning("设备名称不能为空", None);
            return;
        }
        if rt.bt_name.as_deref() == Some(name.as_str()) {
            self.toast_info("名称没有变化", None);
            return;
        }
        self.rename_input = name.clone();
        self.rename_dirty = false;
        self.rename_pending = Some(name.clone());
        self.send_set(
            CM_NAME_SET,
            name.clone().into_bytes(),
            now,
            Some(("重命名超时", "设备未响应名称修改请求，请稍后重试。")),
        );
    }

    // ---------------- 页面可用性 / 导航信息 ----------------

    pub fn page_available(&self, p: Page) -> bool {
        let Some(rt) = &self.conn else {
            return matches!(p, Page::Overview | Page::Settings);
        };
        match p {
            Page::Overview | Page::Settings => true,
            Page::Control => self.settings.compact_control,
            Page::Anc => rt.caps.as_ref().map(|c| c.denoise_mode).unwrap_or(false),
            Page::Sound => !catalog::eq_options(rt.eq_type()).is_empty(),
            Page::Scene => rt.scene_known && rt.scene_type != 0,
            Page::Light => rt.caps.as_ref().map(|c| c.lighting()).unwrap_or(false) || rt.light.known,
        }
    }

    fn nav_items(&self) -> Vec<(Page, &'static str, IconName, Option<String>)> {
        let mut items: Vec<(Page, &'static str, IconName, Option<String>)> = Vec::new();
        // 极简模式：已连接时只保留一个「控制」页，设备全部控制在其中直接调整
        if self.settings.compact_control && self.conn.is_some() {
            items.push((Page::Control, "控制", IconName::Modules, None));
            items.push((Page::Settings, "设置", IconName::Settings, None));
            return items;
        }
        items.push((Page::Overview, "概览", IconName::Home, None));
        if let Some(rt) = &self.conn {
            if self.page_available(Page::Anc) {
                let mut sub = rt.anc_option().map(|o| o.label.to_string());
                if let Some(o) = rt.anc_option() {
                    if o.ambient {
                        sub = Some(format!("{} · {:+} dB", o.label, rt.anc_db));
                    }
                }
                items.push((Page::Anc, "降噪", IconName::ShieldCheck, sub));
            }
            if self.page_available(Page::Sound) {
                items.push((Page::Sound, "音效", IconName::MusicNote, rt.eq_option().map(|o| o.label.to_string())));
            }
            if self.page_available(Page::Scene) {
                items.push((Page::Scene, "场景", IconName::Zap, rt.scene_option().map(|o| o.label.to_string())));
            }
            if self.page_available(Page::Light) {
                items.push((
                    Page::Light,
                    "灯光",
                    IconName::Lightbulb,
                    rt.current_light_option().map(|o| o.name.to_string()),
                ));
            }
        }
        items.push((Page::Settings, "设置", IconName::Settings, None));
        items
    }

    fn ensure_page_valid(&mut self) {
        let compact = self.settings.compact_control;
        let connected = self.conn.is_some();
        if compact {
            // 极简模式：已连接时设备控制类页面统一落到「控制」页；未连接时回到概览
            match self.page {
                Page::Overview | Page::Anc | Page::Sound | Page::Scene | Page::Light if connected => {
                    self.page = Page::Control;
                }
                Page::Control if !connected => self.page = Page::Overview,
                _ => {}
            }
        } else if self.page == Page::Control {
            self.page = Page::Overview;
        }
        if !self.page_available(self.page) {
            self.page = if compact && connected { Page::Control } else { Page::Overview };
        }
    }

    fn header_text(&self, page: Page) -> (&'static str, &'static str) {
        match page {
            Page::Overview => {
                if self.conn.is_none() {
                    ("概览", "连接设备或进入演示模式，开始掌控你的 EDIFIER 设备")
                } else {
                    ("概览", "查看设备状态，并快速调整最常用的设置")
                }
            }
            Page::Control => ("极简控制", "音量、降噪、音效、场景与灯光，一页直接控制"),
            Page::Anc => ("降噪控制", "选择降噪模式，或在环境声中调节通透级别"),
            Page::Sound => ("音效模式", "切换设备内置的均衡器（EQ）预设"),
            Page::Scene => ("场景模式", "针对音乐、游戏与影音场景优化声音表现"),
            Page::Light => ("灯光效果", "选择灯效，并自定义颜色、亮度与速度"),
            Page::Settings => ("设置", "开机自启动、自动恢复、软件更新与配置文件管理"),
        }
    }

    // ---------------- 外壳绘制：侧边栏 + 顶栏 ----------------

    fn render_sidebar(&mut self, ui: &mut Ui<'_>) {
        ui.column().w(226).h_fill().bg(pal().sidebar).p(14).gap(12).children(|ui| {
            // 品牌
            ui.row().w_fill().items_center().gap(10).px(4).pt(2).children(|ui| {
                let _ = ui.canvas(36, 36).paint(|p| gfx::brand_logo(p));
                ui.column().gap(0).children(|ui| {
                    ui.text("RSTempoHub").text_size(17.0).font_bold().text_color(pal().text);
                    ui.text("EDIFIER 控制中心").text_size(11.0).text_color(pal().muted);
                });
            });

            // 迷你设备卡片
            self.render_sidebar_device(ui);

            // 页面模式切换：标准分页 / 极简控制页（在左侧控制栏直接切换）
            ui.column().w_fill().gap(5).children(|ui| {
                let mut compact = self.settings.compact_control;
                let changed = ui
                    .segmented(&mut compact)
                    .small()
                    .w_fill()
                    .aria_label("页面模式")
                    .children(|group| {
                        group.item(false, "标准").icon(IconName::Modules);
                        group.item(true, "极简").icon(IconName::List);
                    });
                if changed {
                    self.set_compact_mode(compact);
                }
                ui.text(if compact { "设备全部控制集中在一页" } else { "按功能分页显示" })
                    .text_size(10.5)
                    .text_color(pal().muted);
            });

            // 导航
            ui.column().w_fill().gap(4).mt(2).children(|ui| {
                let items = self.nav_items();
                for (page, label, icon, sub) in items {
                    let active = self.page == page;
                    // 未选中项使用与侧边栏一致的不透明底色，避免 hover 过渡时透出黑框
                    let bg = if active { pal().accent.alpha(0.16) } else { pal().sidebar };
                    let resp = ui
                        .container(
                            Style::row()
                                .w_fill()
                                .rounded(10)
                                .px(12)
                                .py(8)
                                .gap(10)
                                .items_center()
                                .bg(bg),
                        )
                        .hover(move |s| if active { s } else { s.bg(pal().hover) })
                        .children_with_response(|ui| {
                            ui.icon(icon).size(18.0).text_color(if active { pal().accent } else { pal().muted });
                            ui.column().gap(1).w_fill().children(|ui| {
                                ui.text(label)
                                    .text_size(14.0)
                                    .text_color(if active { pal().text } else { pal().text_soft })
                                    .when(active, |e| e.font_semibold());
                                if let Some(s) = &sub {
                                    ui.text(s.as_str()).text_size(11.0).text_color(pal().muted).truncate();
                                }
                            });
                            if active {
                                let _ = ui.container(Style::default().w(6).h(6).rounded(9999).bg(pal().accent));
                            }
                        })
                        .1;
                    if resp.hovered() {
                        ui.set_cursor(CursorIcon::Pointer);
                    }
                    if resp.clicked() {
                        self.page = page;
                    }
                }
            });

            // 弹性空白，把底部信息推到底端
            let _ = ui.container(Style::default().w_fill().h_fill());

            // 底部模式信息
            ui.column().w_fill().gap(6).px(4).children(|ui| {
                let (dot, text) = match &self.conn {
                    Some(rt) if rt.is_demo => (pal().warning, "演示模式 · 模拟设备"),
                    Some(_) => (pal().success, "本机 USB-HID 直连"),
                    None => (pal().muted, "正在搜索 EDIFIER 设备…"),
                };
                ui.row().items_center().gap(8).children(|ui| {
                    let _ = ui.container(Style::default().w(8).h(8).rounded(9999).bg(dot));
                    ui.text(text).text_size(11.5).text_color(pal().muted);
                });
                ui.text(format!("RSTempoHub v{APP_VERSION}"))
                    .text_size(11.5)
                    .text_color(pal().muted.alpha(0.75));
            });
        });
    }

    fn render_sidebar_device(&mut self, ui: &mut Ui<'_>) {
        let t = ui.theme();
        match self.conn.clone() {
            Some(rt) => {
                ui.column().w_fill().rounded(12).bg(pal().card).border(1.0, t.border).p(12).gap(8).children(|ui| {
                    ui.row().items_center().gap(10).children(|ui| {
                        let _ = ui.canvas(34, 34).paint(|p| gfx::device_badge(p, rt.is_demo));
                        ui.column().gap(1).w_fill().children(|ui| {
                            ui.text(rt.product.as_str()).text_size(13.5).font_semibold().text_color(pal().text).truncate();
                            let status = if rt.is_demo { "演示连接 · 已就绪" } else { "USB 已连接" };
                            ui.text(status).text_size(11.0).text_color(if rt.is_demo { pal().warning } else { pal().success });
                        });
                    });
                    if let Some(b) = rt.battery {
                        let bar_color = if b > 50 {
                            pal().success
                        } else if b > 20 {
                            pal().warning
                        } else {
                            pal().danger
                        };
                        ui.row().w_fill().items_center().gap(8).children(|ui| {
                            ui.icon(IconName::Battery).size(15.0).text_color(bar_color);
                            let _ = ui.canvas(Sizing::FILL, 6).paint(move |p| {
                                let (w, h) = p.size();
                                p.rounded(cpui::Rect::new(0.0, 0.0, w, h), 3.0, pal().track);
                                let fw = (w * (b as f32 / 100.0)).clamp(0.0, w);
                                if fw > 0.5 {
                                    p.rounded(cpui::Rect::new(0.0, 0.0, fw, h), 3.0, bar_color);
                                }
                            });
                            ui.text(format!("{b}%")).text_size(11.5).text_color(pal().text_soft).tabular_nums(true);
                        });
                    }
                });
            }
            None => {
                ui.container(Style::column().w_fill().rounded(12).bg(pal().card_deep).border(1.0, t.border).p(12).gap(4))
                    .children(|ui| {
                        ui.row().items_center().gap(8).children(|ui| {
                            ui.spinner().size(14.0);
                            ui.text("未连接设备").text_size(13.0).font_semibold().text_color(pal().text_soft);
                        });
                        ui.text("请通过 USB 数据线连接设备，或进入演示模式体验。")
                            .text_size(11.0)
                            .text_color(pal().muted);
                    });
            }
        }
    }

    fn render_header(&mut self, ui: &mut Ui<'_>) {
        let t = ui.theme();
        let (title, _) = self.header_text(self.page);
        ui.row().w_fill().px(26).py(14).items_center().justify_between().gap(16).children(|ui| {
            ui.text(title).text_size(21.0).font_semibold().text_color(pal().text);
            ui.row().items_center().gap(10).children(|ui| {
                // 连接状态胶囊
                let (dot, label, pill_bg, text_color) = match &self.conn {
                    Some(rt) if rt.is_demo => (pal().warning, format!("演示模式 · {}", rt.product), pal().warning.alpha(0.12), pal().warning),
                    Some(rt) => (pal().success, format!("已连接 · {}", rt.product), pal().success.alpha(0.10), pal().success),
                    None => (pal().muted, "正在搜索设备…".to_string(), pal().card, pal().muted),
                };
                ui.row()
                    .items_center()
                    .gap(8)
                    .rounded(9999)
                    .bg(pill_bg)
                    .border(1.0, t.border)
                    .px(12)
                    .py(6)
                .children(|ui| {
                    let _ = ui.container(Style::default().w(8).h(8).rounded(9999).bg(dot));
                    ui.text(label).text_size(12.5).text_color(text_color).font_medium();
                });
                if let Some(rt) = &self.conn {
                    if !rt.is_demo {
                        if ui.button("重新扫描").ghost().small().icon(IconName::Refresh).clicked() {
                            self.rescan();
                        }
                    }
                }
            });
        });
    }
}

// ---------------- 回包解析辅助 ----------------

fn anc_set_payload(rt: &DeviceRuntime) -> Vec<u8> {
    let mut p = vec![rt.anc_type, rt.anc_index + 1];
    if rt.anc_option().map(|o| o.ambient).unwrap_or(false) {
        p.push(rt.anc_db.clamp(-6, 6) as u8);
    }
    p
}

fn clean_name(payload: &[u8]) -> String {
    String::from_utf8_lossy(payload)
        .trim_matches(|c: char| c == '\0' || c.is_whitespace())
        .to_string()
}

fn format_mac(payload: &[u8]) -> String {
    if payload.len() < 6 {
        return String::new();
    }
    payload[..6].iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(":")
}

fn format_version(payload: &[u8]) -> Option<String> {
    let mut bytes: Vec<u8> = payload.to_vec();
    while bytes.last() == Some(&0) {
        bytes.pop();
    }
    if bytes.is_empty() {
        return None;
    }
    Some(bytes.iter().map(|b| b.to_string()).collect::<Vec<_>>().join("."))
}

fn parse_light_reply(light: &mut LightState, p: &[u8]) {
    if p.len() < 2 {
        return;
    }
    light.array_type = p[0];
    light.current = p[1];
    let mut i = 2;
    while i + 5 < p.len() {
        let idx = p[i];
        let (r, g, b, brightness, speed) = (p[i + 1], p[i + 2], p[i + 3], p[i + 4], p[i + 5]);
        // 忽略全 0 的占位分组
        if !(idx == 0 && r == 0 && g == 0 && b == 0 && brightness == 0 && speed == 0) {
            light.groups.insert(
                idx,
                LightGroup { r, g, b, brightness: brightness.min(100), speed: speed.min(10) },
            );
        }
        i += 6;
    }
    light.known = true;
}

// ---------------- App 实现 ----------------

impl App for RSTempoHubApp {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        let now = Instant::now();
        self.waker = Some(ui.waker());
        if !self.waker_set {
            let _ = self.cmd_tx.send(UiCommand::SetWaker(ui.waker()));
            self.waker_set = true;
        }
        ui.set_toast_position(cpui::ToastPosition::BottomRight);

        // 开机自启动：首帧绘制完成后直接最小化到任务栏（程序保持运行）
        if self.start_minimized {
            self.start_minimized = false;
            ui.minimize_window();
        }

        // 首帧把 exe 内嵌的白底黑耳机图标设置到主窗口，确保标题栏与任务栏图标统一
        if !self.icon_applied {
            self.icon_applied = true;
            tray::apply_window_icon();
        }

        // 1) 处理后台事件 → 2) 定时恢复 → 3) 重试 → 4) 防抖下发
        self.process_events(now);
        self.process_update_msgs();
        self.tick_restore(now);
        self.tick_pending(now);
        self.tick_debounce(now);
        self.ensure_page_valid();

        // 外观模式切换：同步全局调色板与 cpui 控件主题（点击设置页选项后的下一帧生效）
        let want_theme = self.settings.theme;
        if active_theme() != want_theme {
            set_active_theme(want_theme);
            ui.set_themes(build_theme(UiTheme::Light), build_theme(UiTheme::Dark));
            ui.set_appearance(want_theme.appearance());
        }

        // 页面 / 模式切换过渡：检测到页面变化时翻转动画方向，内容淡入并轻微上移。
        // 使用 CPUI 原生 animate_with 驱动，动画结束后自动停止请求帧。
        if self.page != self.last_page {
            self.last_page = self.page;
            self.page_anim_flip = !self.page_anim_flip;
        }
        let k = ui.animate_with(
            "page_switch",
            if self.page_anim_flip { 1.0 } else { 0.0 },
            Motion::new(0.22).ease_out(),
        );
        let enter = if self.page_anim_flip { k } else { 1.0 - k };

        // 侧边栏 + 主区域
        let root = ui.theme();
        ui.row().w_fill().h_fill().bg(pal().bg).children(|ui| {
            self.render_sidebar(ui);
            let _ = ui.container(Style::default().w(1).h_fill().bg(root.border));
            ui.column().w_fill().h_fill().children(|ui| {
                self.render_header(ui);
                ui.separator();
                ui.scroll().w_fill().h_fill().children(|ui| {
                    // 极简控制页信息密度高，收紧内边距，尽量一屏显示全部控制项
                    let compact_page = self.page == Page::Control;
                    ui.column()
                        .w_fill()
                        .p(if compact_page { 18.0 } else { 26.0 })
                        .gap(if compact_page { 10.0 } else { 18.0 })
                        .opacity(enter.clamp(0.0, 1.0))
                        .offset(0.0, (1.0 - enter) * 10.0)
                        .children(|ui| {
                            match self.page {
                                Page::Overview => self.page_overview(ui, now),
                                Page::Control => self.page_control(ui, now),
                                Page::Anc => self.page_anc(ui, now),
                                Page::Sound => self.page_sound(ui, now),
                                Page::Scene => self.page_scene(ui, now),
                                Page::Light => self.page_light(ui, now),
                                Page::Settings => self.page_settings(ui, now),
                            }
                        });
                });
            });
        });

        // 队列中的提示：每条使用独立 key，并先关闭同组上一条，
        // 保证多次切换时最新提示始终位于最前、文字随最新状态变化。
        let toasts = std::mem::take(&mut self.toasts);
        for msg in toasts {
            let id = self.toast_seq;
            self.toast_seq = self.toast_seq.wrapping_add(1);
            if let Some(prev) = self.toast_groups.insert(msg.group.clone(), id) {
                ui.close_toast(prev);
            }
            let mut toast = ui.toast(msg.title.as_str()).key(id);
            if let Some(d) = &msg.desc {
                toast = toast.description(d.as_str());
            }
            toast = match msg.tone {
                ToastTone::Success => toast.success(),
                ToastTone::Info => toast.primary(),
                ToastTone::Warning => toast.warning(),
                ToastTone::Danger => toast.danger(),
            };
            drop(toast);
        }

        // 同步托盘菜单状态（音量 / 音效）
        self.sync_tray();

        // 调度下一帧重绘
        let mut schedule: Option<Duration> = None;
        if self.conn.as_ref().is_some_and(|r| !r.restore_done) {
            min_dur(&mut schedule, Duration::from_millis(50));
        }
        if let Some(p) = self.pending.values().map(|p| p.next_at.saturating_duration_since(now)).min() {
            min_dur(&mut schedule, p.max(Duration::from_millis(25)));
        }
        let mut deb: Option<Instant> = None;
        for at in [self.debounce.anc_at, self.debounce.bass_at, self.debounce.light_at, self.debounce.volume_at]
            .into_iter()
            .flatten()
        {
            deb = Some(deb.map_or(at, |d: Instant| d.min(at)));
        }
        if let Some(at) = deb {
            min_dur(&mut schedule, at.saturating_duration_since(now).max(Duration::from_millis(20)));
        }
        // 页面动效由 CPUI 0.5.0 的 animated 自定义区域自行驱动（只重绘动画区域，不重新执行 ui()），
        // 这里不再按 60fps 请求整帧重绘。
        if self.scanning && self.conn.is_none() {
            min_dur(&mut schedule, Duration::from_millis(120));
        }
        if self.upd.checking || self.upd.downloading {
            min_dur(&mut schedule, Duration::from_millis(120));
        }
        if let Some(d) = schedule {
            ui.request_repaint_after(d);
        }
    }

    /// CPUI 0.5.0 原生动画：只重绘 `animated()` 自定义区域，不重新执行整个 `ui()`。
    fn paint(&mut self, tag: u32, frame: &mut Frame<'_>, rect: Rect) {
        let t = self.anim_start.elapsed().as_secs_f32();
        match tag {
            gfx::ANIM_EQUALIZER => gfx::equalizer(frame, rect, t),
            gfx::ANIM_HERO_ORB => gfx::hero_orb(frame, rect, t),
            gfx::ANIM_PULSE_RINGS => gfx::pulse_rings(frame, rect, t, pal().cyan),
            gfx::ANIM_EQ_BARS => gfx::eq_bars(frame, rect, t, pal().accent, 0.0),
            gfx::ANIM_SCENE_ORBIT => gfx::scene_orbit(frame, rect, t, pal().violet, pal().cyan),
            gfx::ANIM_LIGHT_PREVIEW => {
                let (r, g, b, bri, spd) = self.anim_light;
                gfx::light_preview(frame, rect, t, r, g, b, bri, spd);
            }
            gfx::ANIM_COMPACT_WAVE => gfx::compact_wave(frame, rect, t),
            gfx::ANIM_BATTERY_RING => gfx::battery_ring(frame, rect, self.anim_battery),
            _ => {}
        }
    }

    fn update(&mut self, app: &mut AppControl<'_>) {
        let now = Instant::now();
        if self.pending_hide {
            self.pending_hide = false;
            // 隐藏主窗口：从任务栏移除并退到后台，仅保留系统托盘图标，进程继续运行
            app.hide_window(Window::MAIN);
        }
        if self.tray.is_none() {
            self.tray = tray::spawn(app.waker());
            self.tray_sig = None;
        }
        if let Some(tray) = &self.tray {
            for cmd in tray.poll() {
                match cmd {
                    TrayCmd::Open => app.focus_window(Window::MAIN),
                    TrayCmd::Volume(v) => self.tray_set_volume(v, now),
                    TrayCmd::Scene(i) => self.choose_scene(i, now),
                    TrayCmd::Quit => app.quit(),
                }
            }
        }
        // Windows 上窗口最小化后不再执行 `ui()`，这里继续驱动设备状态与防抖下发，
        // 保证托盘调节音量 / 音效、自动恢复、自动重连在最小化时仍然生效。
        self.process_events(now);
        self.tick_restore(now);
        self.tick_pending(now);
        self.tick_debounce(now);
        self.sync_tray();
        if app.windows().is_empty() {
            app.quit();
        }
    }

    fn close_requested(&mut self, window: Window) -> bool {
        if window == Window::MAIN && self.settings.close_to_minimize {
            // 拦截关闭：进入后台（隐藏主窗口，托盘仍在），不退出程序
            self.pending_hide = true;
            if let Some(w) = &self.waker {
                w.wake();
            }
            false
        } else {
            true
        }
    }
}
