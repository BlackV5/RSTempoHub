//! 自绘控件：加大版滑块、圆形步进按钮与常驻调色面板（饱和度/明度区 + 色相条 + 预设色）。
//!
//! 这些控件都基于 `ui.canvas(...).paint(...)` 绘制，命中区域比 cpui 默认滑块更大，方便拖动。

use cpui::{Color, ColorStop, CursorIcon, GradientShape, IconName, Rect, Sizing, Style, Ui};

use super::pal;

// ---------------- 加大版滑块 ----------------

/// 滑块外观参数。
#[derive(Clone, Copy)]
pub struct SliderLook {
    /// 整块可点击/可拖动区域的高度
    pub height: f32,
    /// 圆形滑块（thumb）直径
    pub thumb: f32,
    /// 轨道粗细
    pub track: f32,
}

/// 标准滑块：36 px 命中高度、22 px 滑块、10 px 轨道。
pub const SLIDER_MD: SliderLook = SliderLook { height: 36.0, thumb: 22.0, track: 10.0 };
/// 大号滑块：54 px 命中高度、30 px 滑块、14 px 轨道（用于音量等需要醒目操作的场景）。
pub const SLIDER_LG: SliderLook = SliderLook { height: 54.0, thumb: 30.0, track: 14.0 };
/// 小号滑块：24 px 命中高度、14 px 滑块、6 px 轨道（用于极简控制页的紧凑行内）。
pub const SLIDER_SM: SliderLook = SliderLook { height: 24.0, thumb: 14.0, track: 6.0 };

/// 自绘大号滑块。按下轨道任意位置立即跳到对应值，按住可继续拖动；松手后停止。
///
/// `value` 在拖动过程中被实时写回，返回值表示本帧数值是否发生变化。
pub fn big_slider(
    ui: &mut Ui,
    value: &mut f32,
    min: f32,
    max: f32,
    step: Option<f32>,
    look: SliderLook,
    accent: Color,
) -> bool {
    let span = (max - min).max(f32::EPSILON);
    let frac = if span > 0.0 { ((*value - min) / span).clamp(0.0, 1.0) } else { 0.0 };
    let resp = ui.canvas(Sizing::FILL, look.height).paint(|p| {
        let (w, h) = p.size();
        if w < 2.0 || h < 2.0 {
            return;
        }
        let r = p.response();
        let cy = h / 2.0;
        let radius = look.thumb / 2.0;
        let pad = radius + 1.0;
        let x0 = pad;
        let x1 = (w - pad).max(x0 + 1.0);
        let track_rect = Rect::new(x0, cy - look.track / 2.0, x1 - x0, look.track);
        let tx = x0 + frac * (x1 - x0);

        // 轨道底色
        p.rounded(track_rect, look.track / 2.0, pal().track);
        // 已填充部分
        if frac > 0.0 {
            let fill_w = (tx - x0).max(look.track).min(x1 - x0);
            p.rounded(Rect::new(x0, track_rect.y, fill_w, look.track), look.track / 2.0, accent);
        }
        // 悬停 / 拖动时的光晕
        if r.hovered() || r.pressed() {
            let halo = radius + if r.pressed() { 7.0 } else { 5.0 };
            let alpha = if r.pressed() { 0.24 } else { 0.15 };
            p.rounded(Rect::new(tx - halo, cy - halo, halo * 2.0, halo * 2.0), halo, accent.alpha(alpha));
        }
        // 滑块阴影 + 白色圆点 + 彩色描边
        let shadow = Rect::new(tx - radius, cy - radius + 1.5, look.thumb, look.thumb);
        p.rounded(shadow, radius, Color::hex(0x000000).alpha(0.22));
        p.rounded(Rect::new(tx - radius, cy - radius, look.thumb, look.thumb), radius, Color::hex(0xFFFFFF));
        p.circle((tx, cy), (radius - 1.25).max(2.0), 2.5, accent);
    });

    if resp.hovered() {
        // 滑动条统一使用手型光标
        ui.set_cursor(CursorIcon::Pointer);
    }

    let mut changed = false;
    if resp.pressed() {
        if let Some((px, _)) = ui.pointer() {
            let rect = resp.rect();
            let pad = look.thumb / 2.0 + 1.0;
            let usable = (rect.w - pad * 2.0).max(1.0);
            let raw = (px - rect.x - pad) / usable;
            let mut v = min + raw.clamp(0.0, 1.0) * span;
            if let Some(st) = step {
                if st > 0.0 {
                    v = min + ((v - min) / st).round() * st;
                }
            }
            let v = v.clamp(min, max);
            if (v - *value).abs() > 1e-4 {
                *value = v;
                changed = true;
                ui.request_repaint();
            }
        }
    }
    changed
}

/// 圆形步进按钮（音量 − / +）。返回是否被点击。
pub fn step_button(ui: &mut Ui, icon: IconName, size: f32) -> bool {
    let resp = ui
        .container(
            Style::default()
                .w(size)
                .h(size)
                .rounded(9999)
                .bg(pal().card_deep)
                .border(1.0, pal().border_light)
                .items_center()
                .justify_center(),
        )
        .hover(|s| s.bg(pal().hover).border(1.5, pal().accent))
        .children_with_response(|ui| {
            ui.icon(icon).size((size * 0.42).max(12.0)).text_color(pal().text_soft);
        })
        .1;
    if resp.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    resp.clicked()
}

// ---------------- 颜色转换 ----------------

/// RGB（0..255）→ HSV（H: 0..360，S/V: 0..1）。
pub fn rgb_to_hsv(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let (rf, gf, bf) = (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
    let max = rf.max(gf).max(bf);
    let min = rf.min(gf).min(bf);
    let d = max - min;
    let h = if d < 1e-6 {
        0.0
    } else if max == rf {
        60.0 * (((gf - bf) / d) % 6.0)
    } else if max == gf {
        60.0 * ((bf - rf) / d + 2.0)
    } else {
        60.0 * ((rf - gf) / d + 4.0)
    };
    let h = if h < 0.0 { h + 360.0 } else { h };
    let s = if max <= 1e-6 { 0.0 } else { d / max };
    (h, s, max)
}

/// HSV（H: 0..360，S/V: 0..1）→ RGB（0..255）。
pub fn hsv_to_rgb(h: f32, s: f32, v: f32) -> (u8, u8, u8) {
    let h = h.rem_euclid(360.0);
    let s = s.clamp(0.0, 1.0);
    let v = v.clamp(0.0, 1.0);
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let (r1, g1, b1) = match (h / 60.0) as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let to = |f: f32| ((f + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    (to(r1), to(g1), to(b1))
}

fn hue_color(h: f32) -> Color {
    let (r, g, b) = hsv_to_rgb(h, 1.0, 1.0);
    Color { r: r as f32 / 255.0, g: g as f32 / 255.0, b: b as f32 / 255.0, a: 1.0 }
}

fn rgb_color(rgb: (u8, u8, u8)) -> Color {
    Color { r: rgb.0 as f32 / 255.0, g: rgb.1 as f32 / 255.0, b: rgb.2 as f32 / 255.0, a: 1.0 }
}

// ---------------- 常驻调色面板 ----------------

/// 调色面板的状态。H/S/V 独立保存，这样拖到纯黑或纯白时色相不会丢失。
#[derive(Clone, Copy, Debug)]
pub struct PickerState {
    pub hue: f32,
    pub sat: f32,
    pub val: f32,
    /// 最近一次与设备/界面同步的 RGB；用于发现外部颜色变化。
    pub rgb: (u8, u8, u8),
}

impl Default for PickerState {
    fn default() -> Self {
        PickerState { hue: 0.0, sat: 0.0, val: 0.0, rgb: (0, 0, 0) }
    }
}

impl PickerState {
    pub fn new() -> Self {
        Self::default()
    }

    /// 若外部 RGB 与上次同步值不同，则用它重建 HSV（保留面板状态与设备一致）。
    pub fn sync(&mut self, r: u8, g: u8, b: u8) {
        if self.rgb != (r, g, b) {
            let (h, s, v) = rgb_to_hsv(r, g, b);
            self.hue = h;
            self.sat = s;
            self.val = v;
            self.rgb = (r, g, b);
        }
    }

    /// 当前 HSV 对应的 RGB。
    pub fn current(&self) -> (u8, u8, u8) {
        hsv_to_rgb(self.hue, self.sat, self.val)
    }

    /// 当前 HSV 对应的界面颜色。
    pub fn current_color(&self) -> Color {
        rgb_color(self.current())
    }

    /// 直接指定 RGB（例如点击预设色），并同步 HSV。
    pub fn set_rgb(&mut self, r: u8, g: u8, b: u8) {
        let (h, s, v) = rgb_to_hsv(r, g, b);
        self.hue = h;
        self.sat = s;
        self.val = v;
        self.rgb = (r, g, b);
    }
}

/// 常驻的饱和度/明度选择方块：横轴为饱和度，纵轴为明度。返回颜色是否变化。
pub fn sv_square(ui: &mut Ui, state: &mut PickerState, height: f32) -> bool {
    let rgb = state.current();
    let marker = rgb_color(rgb);
    let resp = ui.canvas(Sizing::FILL, height).paint(|p| {
        let (w, h) = p.size();
        if w < 40.0 || h < 40.0 {
            return;
        }
        let r = p.response();
        let rect = Rect::new(0.0, 0.0, w, h);
        let hue = state.hue;
        let white = Color::hex(0xFFFFFF);
        let black = Color::hex(0x000000);
        // 横向：白 → 纯色相
        p.fill_gradient(
            rect,
            12.0,
            GradientShape::Linear(90.0),
            &[ColorStop::new(white, 0.0), ColorStop::new(hue_color(hue), 1.0)],
        );
        // 纵向：透明 → 黑
        p.fill_gradient(
            rect,
            12.0,
            GradientShape::Linear(180.0),
            &[ColorStop::new(black.alpha(0.0), 0.0), ColorStop::new(black, 1.0)],
        );
        // 选点位置（内缩，避免圆点被裁切）
        let pad = 11.0;
        let mx = pad + state.sat * (w - pad * 2.0);
        let my = pad + (1.0 - state.val) * (h - pad * 2.0);
        let radius = if r.pressed() { 10.5 } else { 9.0 };
        let luma = 0.299 * (rgb.0 as f32) + 0.587 * (rgb.1 as f32) + 0.114 * (rgb.2 as f32);
        p.rounded(Rect::new(mx - radius, my - radius, radius * 2.0, radius * 2.0), radius, marker);
        if luma > 200.0 {
            // 白色 / 很浅的颜色：用深色描边，避免在白底角落看不见
            p.circle((mx, my), radius + 0.5, 2.2, Color::hex(0x111827));
            p.circle((mx, my), radius - 1.6, 1.4, white);
        } else {
            p.circle((mx, my), radius + 1.0, 1.5, black.alpha(0.40));
            p.circle((mx, my), radius, 2.5, white);
        }
    });

    if resp.hovered() || resp.pressed() {
        ui.set_cursor(CursorIcon::Crosshair);
    }

    let mut changed = false;
    if resp.pressed() {
        if let Some((px, py)) = ui.pointer() {
            let rect = resp.rect();
            let pad = 11.0;
            let u = ((px - rect.x - pad) / (rect.w - pad * 2.0).max(1.0)).clamp(0.0, 1.0);
            let v = 1.0 - ((py - rect.y - pad) / (rect.h - pad * 2.0).max(1.0)).clamp(0.0, 1.0);
            if (u - state.sat).abs() > 1e-4 || (v - state.val).abs() > 1e-4 {
                state.sat = u;
                state.val = v;
                state.rgb = state.current();
                changed = true;
                ui.request_repaint();
            }
        }
    }
    changed
}

/// 常驻色相条：横向彩虹渐变。返回色相是否变化。
pub fn hue_bar(ui: &mut Ui, state: &mut PickerState, height: f32) -> bool {
    let h = height.max(14.0);
    let resp = ui.canvas(Sizing::FILL, h + 10.0).paint(|p| {
        let (w, ch) = p.size();
        if w < 40.0 || ch < 14.0 {
            return;
        }
        let r = p.response();
        let cy = ch / 2.0;
        let bar = Rect::new(0.0, cy - h / 2.0, w, h);
        let stops: Vec<ColorStop> = (0..=6)
            .map(|i| ColorStop::new(hue_color(i as f32 * 60.0), i as f32 / 6.0))
            .collect();
        p.fill_gradient(bar, h / 2.0, GradientShape::Linear(90.0), &stops);
        // 位置指示：白色竖条 + 细描边
        let pad = 7.0;
        let x = pad + (state.hue / 360.0).clamp(0.0, 1.0) * (w - pad * 2.0);
        let bw = if r.pressed() { 6.0 } else { 5.0 };
        let bh = h + 4.0;
        p.rounded(Rect::new(x - bw / 2.0, cy - bh / 2.0, bw, bh), bw / 2.0, Color::hex(0x000000).alpha(0.35));
        p.rounded(Rect::new(x - bw / 2.0 + 1.0, cy - bh / 2.0 + 1.0, (bw - 2.0).max(1.0), bh - 2.0), bw / 2.0, Color::hex(0xFFFFFF));
    });

    if resp.hovered() || resp.pressed() {
        ui.set_cursor(CursorIcon::Pointer);
    }

    let mut changed = false;
    if resp.pressed() {
        if let Some((px, _)) = ui.pointer() {
            let rect = resp.rect();
            let pad = 7.0;
            let u = ((px - rect.x - pad) / (rect.w - pad * 2.0).max(1.0)).clamp(0.0, 1.0);
            let hue = u * 360.0;
            if (hue - state.hue).abs() > 0.05 {
                state.hue = hue;
                state.rgb = state.current();
                changed = true;
                ui.request_repaint();
            }
        }
    }
    changed
}

/// 解析颜色文本：支持 `#RRGGBB`、`RRGGBB` 以及 3 位缩写 `#RGB`。
pub fn parse_hex_color(text: &str) -> Option<(u8, u8, u8)> {
    let t = text.trim().trim_start_matches('#').trim();
    let digit = |b: u8| (b as char).to_digit(16).map(|d| d as u8);
    let bytes = t.as_bytes();
    match bytes.len() {
        6 => {
            let r = digit(bytes[0])? * 16 + digit(bytes[1])?;
            let g = digit(bytes[2])? * 16 + digit(bytes[3])?;
            let b = digit(bytes[4])? * 16 + digit(bytes[5])?;
            Some((r, g, b))
        }
        3 => {
            let r = digit(bytes[0])? * 17;
            let g = digit(bytes[1])? * 17;
            let b = digit(bytes[2])? * 17;
            Some((r, g, b))
        }
        _ => None,
    }
}

/// 自定义颜色色块：点击选择，右侧小 × 删除。返回 (是否被选择, 是否被删除)。
pub fn custom_swatch(ui: &mut Ui, hex: u32, selected: bool) -> (bool, bool) {
    let fill = Color::hex(hex);
    let ring = if selected { pal().text } else { pal().border_light };
    let luma = 0.299 * fill.r + 0.587 * fill.g + 0.114 * fill.b;
    let check_color = if luma > 0.6 { Color::hex(0x101828) } else { Color::hex(0xFFFFFF) };
    let mut clicked = false;
    let mut removed = false;
    ui.row().items_center().gap(1).children(|ui| {
        let resp = ui
            .container(
                Style::default()
                    .w(28)
                    .h(28)
                    .rounded(9999)
                    .bg(fill)
                    .border(if selected { 2.5 } else { 1.0 }, ring)
                    .items_center()
                    .justify_center(),
            )
            .hover(|s| s.border(2.5, pal().text))
            .children_with_response(|ui| {
                if selected {
                    ui.icon(IconName::Check).size(13.0).text_color(check_color);
                }
            })
            .1;
        if resp.hovered() {
            ui.set_cursor(CursorIcon::Pointer);
        }
        if resp.clicked() {
            clicked = true;
        }
        let del = ui
            .container(
                Style::default()
                    .w(18)
                    .h(18)
                    .rounded(9999)
                    .items_center()
                    .justify_center(),
            )
            .hover(|s| s.bg(pal().danger.alpha(0.16)))
            .children_with_response(|ui| {
                ui.icon(IconName::Close).size(11.0).text_color(pal().muted);
            })
            .1;
        if del.hovered() {
            ui.set_cursor(CursorIcon::Pointer);
        }
        if del.clicked() {
            removed = true;
        }
    });
    (clicked, removed)
}

/// 预设色圆形色块，常驻显示；选中时显示对勾。返回是否被点击。
pub fn preset_swatch(ui: &mut Ui, hex: u32, selected: bool) -> bool {
    let fill = Color::hex(hex);
    let ring = if selected { pal().text } else { pal().border_light };
    // 依据色块亮度挑选对勾颜色，浅色与深色预设上都能看清
    let luma = 0.299 * fill.r + 0.587 * fill.g + 0.114 * fill.b;
    let check_color = if luma > 0.6 { Color::hex(0x101828) } else { Color::hex(0xFFFFFF) };
    let resp = ui
        .container(
            Style::default()
                .w(28)
                .h(28)
                .rounded(9999)
                .bg(fill)
                .border(if selected { 2.5 } else { 1.0 }, ring)
                .items_center()
                .justify_center(),
        )
        .hover(|s| s.border(2.5, pal().text))
        .children_with_response(|ui| {
            if selected {
                ui.icon(IconName::Check).size(13.0).text_color(check_color);
            }
        })
        .1;
    if resp.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    resp.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsv_roundtrip_primary_and_muted_colors() {
        let samples: [(u8, u8, u8); 7] = [
            (255, 0, 0),
            (0, 255, 0),
            (0, 0, 255),
            (255, 255, 0),
            (0, 255, 255),
            (255, 0, 255),
            (147, 197, 253),
        ];
        for (r, g, b) in samples {
            let (h, s, v) = rgb_to_hsv(r, g, b);
            let (r2, g2, b2) = hsv_to_rgb(h, s, v);
            assert_eq!((r, g, b), (r2, g2, b2), "roundtrip failed for {:?}", (r, g, b));
        }
    }

    #[test]
    fn hsv_handles_gray_black_white() {
        assert_eq!(rgb_to_hsv(0, 0, 0), (0.0, 0.0, 0.0));
        let (_, s, v) = rgb_to_hsv(255, 255, 255);
        assert!(s.abs() < 1e-6 && (v - 1.0).abs() < 1e-6);
        let (h, s, v) = rgb_to_hsv(128, 128, 128);
        assert!(h == 0.0 && s.abs() < 1e-6 && (v - 128.0 / 255.0).abs() < 1e-6);
        assert_eq!(hsv_to_rgb(360.0, 1.0, 1.0), (255, 0, 0));
        assert_eq!(hsv_to_rgb(0.0, 0.0, 0.0), (0, 0, 0));
        assert_eq!(hsv_to_rgb(0.0, 0.0, 1.0), (255, 255, 255));
    }

    #[test]
    fn parse_hex_color_formats() {
        assert_eq!(parse_hex_color("#FF66C4"), Some((255, 102, 196)));
        assert_eq!(parse_hex_color("ff66c4"), Some((255, 102, 196)));
        assert_eq!(parse_hex_color("  #abc "), Some((170, 187, 204)));
        assert_eq!(parse_hex_color("#12345"), None);
        assert_eq!(parse_hex_color("xyzxyz"), None);
        assert_eq!(parse_hex_color(""), None);
    }

    #[test]
    fn picker_state_syncs_only_when_rgb_changes() {
        let mut st = PickerState::new();
        st.sync(85, 100, 232);
        assert_eq!(st.rgb, (85, 100, 232));
        assert_eq!(st.current(), (85, 100, 232));
        // 同一个 RGB 不覆盖内部 HSV（保留黑色时手动设置色相的能力）
        st.set_rgb(0, 0, 0);
        let saved_hue = st.hue;
        st.sync(0, 0, 0);
        assert_eq!(st.hue, saved_hue);
    }
}
