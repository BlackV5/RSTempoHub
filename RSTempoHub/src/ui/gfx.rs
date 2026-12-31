//! 画布绘制：品牌标识、设备徽标，以及基于 CPUI 0.5.0 `Frame` 的动画图形。
//!
//! 静态图标仍走 `ui.canvas(...).paint(|p| ...)`（`Painter`）；
//! 动效图形改为 `ui.custom_area(tag, w, h).animated()` + `App::paint`，
//! 由 CPUI 在刷新时只重绘动画区域，不再每帧重新执行整个 `ui()`。

use cpui::{Color, ColorStop, Font, FontWeight, Frame, GradientShape, IconName, Painter, Rect, Stroke, StrokeStyle};
use cpui_icons::Shape as IconShape;

use super::pal;

/// 动画区域标签（与 `App::paint` 中的分派一一对应）。
pub const ANIM_EQUALIZER: u32 = 1;
pub const ANIM_HERO_ORB: u32 = 2;
pub const ANIM_PULSE_RINGS: u32 = 3;
pub const ANIM_EQ_BARS: u32 = 4;
pub const ANIM_SCENE_ORBIT: u32 = 5;
pub const ANIM_LIGHT_PREVIEW: u32 = 6;
/// 极简控制页设备卡片右侧的精简波形。
pub const ANIM_COMPACT_WAVE: u32 = 7;
/// 极简控制页设备卡片中的电量进度环（按 revision 静态重绘）。
pub const ANIM_BATTERY_RING: u32 = 8;

fn mix3(a: Color, b: Color, c: Color, u: f32) -> Color {
    let u = u.clamp(0.0, 1.0);
    if u < 0.5 {
        a.mix(b, u * 2.0)
    } else {
        b.mix(c, (u - 0.5) * 2.0)
    }
}

// ---------------- 不规则波形噪声 ----------------

/// 整数哈希 → [0, 1)，用于为每根柱体生成固定的随机特征。
fn hash01(n: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9E37_79B1);
    x ^= x >> 16;
    x = x.wrapping_mul(0x7FEB_352D);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846C_A68B);
    x ^= x >> 16;
    (x >> 8) as f32 / 16_777_215.0
}

/// 一维平滑值噪声：在整数格点之间平滑插值，随时间连续变化但无固定周期。
fn noise1(x: f32) -> f32 {
    let i = x.floor();
    let fr = x - i;
    let u = fr * fr * (3.0 - 2.0 * fr);
    let a = hash01(i as i32 as u32);
    let b = hash01((i as i32 + 1) as u32);
    a + (b - a) * u
}

// ---------------- Frame 基础绘制辅助 ----------------

fn fill_round(f: &mut Frame<'_>, x: f32, y: f32, w: f32, h: f32, r: f32, color: Color) {
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    f.rounded(Rect::new(x, y, w, h), r.min(w.min(h) / 2.0), color);
}

fn ring(f: &mut Frame<'_>, c: (f32, f32), radius: f32, width: f32, color: Color, clip: Rect) {
    if radius <= 0.0 || width <= 0.0 {
        return;
    }
    let d = radius * 2.0;
    f.stroke_rounded(
        Rect::new(c.0 - radius, c.1 - radius, d, d),
        radius,
        StrokeStyle::new(width),
        color,
        clip,
    );
}

fn disc(f: &mut Frame<'_>, c: (f32, f32), radius: f32, color: Color) {
    if radius <= 0.0 {
        return;
    }
    let d = radius * 2.0;
    f.rounded(Rect::new(c.0 - radius, c.1 - radius, d, d), radius, color);
}

/// 在 `Frame` 上按 cpui-icons 的 24 格坐标系描边一个图标。
fn icon(f: &mut Frame<'_>, name: IconName, rect: Rect, color: Color, clip: Rect) {
    let shapes = name.shapes();
    if shapes.is_empty() || rect.w <= 0.0 || rect.h <= 0.0 {
        return;
    }
    let unit = rect.w.min(rect.h) / cpui_icons::GRID;
    let mut strokes: Vec<Stroke> = Vec::with_capacity(shapes.len());
    for shape in &shapes {
        strokes.push(match *shape {
            IconShape::Line { from, to } => Stroke::Line(
                rect.x + from.0 * unit,
                rect.y + from.1 * unit,
                rect.x + to.0 * unit,
                rect.y + to.1 * unit,
            ),
            IconShape::Circle { center, radius } => {
                Stroke::Circle(rect.x + center.0 * unit, rect.y + center.1 * unit, radius * unit)
            }
            IconShape::Arc { center, radius, start, end } => Stroke::Arc(
                rect.x + center.0 * unit,
                rect.y + center.1 * unit,
                radius * unit,
                start.to_radians(),
                end.to_radians(),
            ),
        });
    }
    f.stroke(&strokes, cpui_icons::STROKE_WIDTH * unit, color, clip);
}

// ---------------- 静态图形（Painter） ----------------

/// 通用图标底座：半透明彩色圆角方块 + 居中图标，尺寸由画布大小决定。
pub fn icon_tile(p: &mut Painter<'_>, icon: IconName, color: Color) {
    let (w, h) = p.size();
    let r = (w.min(h) * 0.28).max(4.0);
    p.rounded(Rect::new(0.0, 0.0, w, h), r, color.alpha(0.16));
    let s = w.min(h) * 0.5;
    p.icon(icon, Rect::new((w - s) / 2.0, (h - s) / 2.0, s, s), color);
}

/// 单选指示圆圈。
pub fn radio(p: &mut Painter<'_>, selected: bool, accent: Color) {
    let (w, h) = p.size();
    let center = (w / 2.0, h / 2.0);
    let r = w.min(h) * 0.42;
    if selected {
        p.circle(center, r, 2.0, accent);
        p.circle(center, r * 0.48, r * 0.96, accent);
    } else {
        p.circle(center, r, 1.5, pal().border_light);
    }
}

/// 侧边栏顶部的应用图标：白底圆角方块 + 黑色耳机图形。
pub fn brand_logo(p: &mut Painter<'_>) {
    let (w, h) = p.size();
    let r = (w.min(h) * 0.24).max(4.0);
    p.rounded(Rect::new(0.0, 0.0, w, h), r, pal().border_light);
    let bw = 1.25;
    p.rounded(
        Rect::new(bw, bw, (w - bw * 2.0).max(0.0), (h - bw * 2.0).max(0.0)),
        (r - bw).max(0.0),
        Color::hex(0xFFFFFF),
    );
    p.icon(
        IconName::Headphones,
        Rect::new(w * 0.2, h * 0.2, w * 0.6, h * 0.6),
        Color::hex(0x111111),
    );
}

/// 迷你设备卡片里的徽标。
pub fn device_badge(p: &mut Painter<'_>, is_demo: bool) {
    let (w, h) = p.size();
    let (bg, fg) = if is_demo {
        (pal().warning.alpha(0.16), pal().warning)
    } else {
        (pal().accent.alpha(0.18), pal().accent)
    };
    p.rounded(Rect::new(0.0, 0.0, w, h), 10.0, bg);
    p.icon(IconName::Headphones, Rect::new(w * 0.22, h * 0.22, w * 0.56, h * 0.56), fg);
}

// ---------------- 动画图形（Frame，由 App::paint 调用） ----------------

/// 未连接页面的雷达脉冲动画。
pub fn hero_orb(f: &mut Frame<'_>, rect: Rect, t: f32) {
    let (w, h) = (rect.w, rect.h);
    if w < 20.0 || h < 20.0 {
        return;
    }
    let c = (rect.x + w / 2.0, rect.y + h / 2.0);
    let accent = pal().accent;
    let violet = pal().violet;

    // 静止的细环
    ring(f, c, 46.0, 1.0, pal().border_light.alpha(0.7), rect);
    ring(f, c, 62.0, 1.0, pal().border_light.alpha(0.35), rect);

    // 向外扩散的脉冲环
    for k in 0..3 {
        let phase = (t * 0.5 + k as f32 / 3.0).fract();
        let radius = 28.0 + phase * 34.0;
        let alpha = (1.0 - phase) * 0.5;
        ring(f, c, radius, 1.6, accent.alpha(alpha), rect);
    }

    // 中心白底圆角方块 + 黑色耳机（与应用图标一致）
    let s = 56.0;
    fill_round(f, c.0 - s / 2.0, c.1 - s / 2.0, s, s, 17.0, Color::hex(0xFFFFFF));
    icon(
        f,
        IconName::Headphones,
        Rect::new(c.0 - 15.0, c.1 - 15.0, 30.0, 30.0),
        Color::hex(0x111111),
        rect,
    );
    // 轨道上的小光点
    for k in 0..2 {
        let ang = t * (0.7 + k as f32 * 0.35) + k as f32 * 2.7;
        let r = 46.0 + k as f32 * 16.0;
        let px = c.0 + ang.cos() * r;
        let py = c.1 + ang.sin() * r;
        disc(f, (px, py), 2.4, if k == 0 { pal().cyan } else { violet });
    }
}

/// 概览页主卡片的动态波形：每根柱体独立的随机振幅 / 频率 + 一维值噪声，呈现不规则起伏。
pub fn equalizer(f: &mut Frame<'_>, rect: Rect, t: f32) {
    let (w, h) = (rect.w, rect.h);
    if w < 40.0 || h < 10.0 {
        return;
    }
    let n = 26usize;
    let gap = 4.0;
    let bw = ((w - gap * (n as f32 - 1.0)) / n as f32).max(3.0);
    let cyan = pal().cyan;
    let accent = pal().accent;
    let violet = pal().violet;
    let floor = h * 0.12;

    for i in 0..n {
        let fi = i as f32;
        let u = fi / (n as f32 - 1.0);
        let seed = i as u32 * 131 + 17;
        // 每根柱体固定但互不相同的随机特征：振幅、频率与初相位
        let amp = 0.34 + 0.66 * hash01(seed.wrapping_mul(7) + 3);
        let freq = 1.05 + hash01(seed + 11) * 1.0;
        let base = noise1(t * freq + fi * 1.73 + hash01(seed + 5) * 9.0);
        let detail = noise1(t * freq * 2.35 + fi * 3.91 + 53.0);
        let pulse = 0.5 + 0.5 * (t * (0.55 + hash01(seed + 19) * 0.9) + hash01(seed + 23) * 6.283).sin();
        let v = ((0.56 * base + 0.26 * detail + 0.18 * pulse) * amp).clamp(0.07, 1.0);
        let bh = (floor + v * (h - floor - 6.0)).clamp(8.0, h);
        let x = rect.x + fi * (bw + gap);
        let color = mix3(cyan, accent, violet, u);
        fill_round(f, x, rect.y + h - bh, bw, bh, bw / 2.0, color.alpha(0.92));
        // 顶端亮点
        disc(
            f,
            (x + bw / 2.0, rect.y + h - bh + 2.0),
            bw * 0.22,
            Color::hex(0xFFFFFF).alpha(0.55),
        );
    }
}

/// 极简控制页设备卡片右侧的精简波形：更少的柱体、去掉顶端亮点，保留不规则噪声起伏。
pub fn compact_wave(f: &mut Frame<'_>, rect: Rect, t: f32) {
    let (w, h) = (rect.w, rect.h);
    if w < 24.0 || h < 8.0 {
        return;
    }
    let n = 16usize;
    let gap = 2.5;
    let bw = ((w - gap * (n as f32 - 1.0)) / n as f32).max(2.0);
    let cyan = pal().cyan;
    let accent = pal().accent;
    let floor = h * 0.16;

    for i in 0..n {
        let fi = i as f32;
        let u = fi / (n as f32 - 1.0);
        let seed = i as u32 * 131 + 17;
        let amp = 0.36 + 0.64 * hash01(seed.wrapping_mul(7) + 3);
        let freq = 1.1 + hash01(seed + 11) * 0.9;
        let base = noise1(t * freq + fi * 1.95 + hash01(seed + 5) * 9.0);
        let detail = noise1(t * freq * 2.3 + fi * 4.1 + 53.0);
        let v = ((0.68 * base + 0.32 * detail) * amp).clamp(0.08, 1.0);
        let bh = (floor + v * (h - floor - 1.0)).clamp(5.0, h);
        let x = rect.x + fi * (bw + gap);
        let color = cyan.mix(accent, u);
        fill_round(f, x, rect.y + h - bh, bw, bh, bw / 2.0, color.alpha(0.9));
    }
}

/// 扁平卡片上的单色声波条（轻量动效，用于音效页）。
pub fn eq_bars(f: &mut Frame<'_>, rect: Rect, t: f32, color: Color, phase: f32) {
    let (w, h) = (rect.w, rect.h);
    if w < 30.0 || h < 12.0 {
        return;
    }
    let n = 16usize;
    let gap = 3.0;
    let bw = ((w - gap * (n as f32 - 1.0)) / n as f32).max(2.5);
    let floor = h * 0.16;
    for i in 0..n {
        let fi = i as f32;
        let u = fi / (n as f32 - 1.0);
        let env = 0.55 + 0.45 * (u * std::f32::consts::PI).sin();
        let wave = 0.5
            + 0.30 * (t * 2.4 + fi * 0.55 + phase).sin()
            + 0.20 * (t * 3.7 + fi * 1.10 + phase * 0.7).sin();
        let v = wave.clamp(0.05, 1.0) * env;
        let bh = (floor + v * (h - floor - 4.0)).clamp(6.0, h);
        let x = rect.x + fi * (bw + gap);
        fill_round(f, x, rect.y + h - bh, bw, bh, bw / 2.0, color.alpha(0.88));
    }
}

/// 降噪页的扩散脉冲环 + 居中盾牌（简洁的主动降噪示意）。
pub fn pulse_rings(f: &mut Frame<'_>, rect: Rect, t: f32, color: Color) {
    let (w, h) = (rect.w, rect.h);
    if w < 24.0 || h < 24.0 {
        return;
    }
    let c = (rect.x + w / 2.0, rect.y + h / 2.0);
    let rmax = (w.min(h) / 2.0) - 2.0;
    ring(f, c, rmax * 0.92, 1.0, pal().border_light.alpha(0.8), rect);
    for k in 0..2 {
        let phase = (t * 0.45 + k as f32 * 0.5).fract();
        let r = rmax * (0.28 + phase * 0.64);
        ring(f, c, r, 1.5, color.alpha((1.0 - phase) * 0.55), rect);
    }
    disc(f, c, rmax * 0.30, color.alpha(0.16));
    icon(
        f,
        IconName::ShieldCheck,
        Rect::new(c.0 - rmax * 0.26, c.1 - rmax * 0.26, rmax * 0.52, rmax * 0.52),
        color,
        rect,
    );
}

/// 场景页的轨道光点 + 中心星标（轻量动效）。
pub fn scene_orbit(f: &mut Frame<'_>, rect: Rect, t: f32, c1: Color, c2: Color) {
    let (w, h) = (rect.w, rect.h);
    if w < 24.0 || h < 24.0 {
        return;
    }
    let c = (rect.x + w / 2.0, rect.y + h / 2.0);
    let rmax = (w.min(h) / 2.0) - 2.0;
    ring(f, c, rmax * 0.72, 1.0, pal().border_light.alpha(0.8), rect);
    disc(f, c, rmax * 0.40, pal().accent.alpha(0.14));
    icon(
        f,
        IconName::Sparkle,
        Rect::new(c.0 - rmax * 0.26, c.1 - rmax * 0.26, rmax * 0.52, rmax * 0.52),
        pal().accent,
        rect,
    );
    for k in 0..3 {
        let ang = t * 0.6 + k as f32 * std::f32::consts::TAU / 3.0;
        let r = rmax * 0.72;
        let px = c.0 + ang.cos() * r;
        let py = c.1 + ang.sin() * r;
        let col = if k % 2 == 0 { c1 } else { c2 };
        disc(f, (px, py), 3.0, col);
    }
}

/// 极简控制页设备卡片中的电量进度环：底环 + 进度弧，中间显示百分比文字。
/// 颜色随电量分级：>50% 绿色、>20% 橙色、其余红色。
pub fn battery_ring(f: &mut Frame<'_>, rect: Rect, pct: u8) {
    let pct = pct.min(100);
    let (w, h) = (rect.w, rect.h);
    if w < 16.0 || h < 16.0 {
        return;
    }
    let color = if pct > 50 {
        pal().success
    } else if pct > 20 {
        pal().warning
    } else {
        pal().danger
    };
    let c = (rect.x + w / 2.0, rect.y + h / 2.0);
    let width = 3.0;
    let radius = (w.min(h) / 2.0) - width / 2.0 - 0.5;

    // 底环
    ring(f, c, radius, width, pal().border_light.alpha(0.55), rect);

    // 进度弧：从正上方开始顺时针扫过
    if pct > 0 {
        let from = -std::f32::consts::FRAC_PI_2;
        let sweep = std::f32::consts::TAU * (pct as f32 / 100.0);
        f.stroke(&[Stroke::Arc(c.0, c.1, radius, from, from + sweep)], width, color, rect);
    }

    // 中间文字：电量百分比（三位数时字号略小以保证完整显示在环内）
    let text = format!("{pct}%");
    let size = if pct >= 100 { 8.5 } else { 9.5 };
    let font = Font::ui(size).weight(FontWeight::SEMIBOLD).tabular_nums();
    let tw = f.measure(font, &text);
    let m = f.metrics(font);
    let baseline = c.1 + (m.ascent - m.descent) / 2.0;
    f.text(font, (c.0 - tw / 2.0, baseline), &text, color, rect);
}

/// 灯光页的灯效预览：随速度与亮度变化的彩色声波条。
pub fn light_preview(
    f: &mut Frame<'_>,
    rect: Rect,
    t: f32,
    r: u8,
    g: u8,
    b: u8,
    brightness: f32,
    speed: f32,
) {
    let (w, h) = (rect.w, rect.h);
    if w < 40.0 || h < 12.0 {
        return;
    }
    let base = Color { r: r as f32 / 255.0, g: g as f32 / 255.0, b: b as f32 / 255.0, a: 1.0 };
    let bright = brightness.clamp(0.0, 1.0);
    let speed = speed.clamp(0.0, 1.0);

    // 深色预览底：白色 / 浅色灯光在明亮主题的浅色卡片上同样清晰可见
    fill_round(f, rect.x, rect.y, w, h, 14.0, Color::hex(0x0F1319));
    // 背景光晕
    f.fill_gradient(
        Rect::new(rect.x + 1.0, rect.y + 1.0, w - 2.0, h - 2.0),
        13.0,
        GradientShape::Linear(120.0),
        &[
            ColorStop::new(base.alpha(0.22 + 0.30 * bright), 0.0),
            ColorStop::new(base.alpha(0.06), 0.65),
            ColorStop::new(base.alpha(0.0), 1.0),
        ],
        rect,
    );

    // 柱体数量随画布宽度自适应：大预览最多 24 根，极简控制页的小预览自动减少
    let pad = if w < 140.0 { 6.0 } else { 10.0 };
    let gap = if w < 140.0 { 2.5 } else { 4.0 };
    let n = (((w - pad * 2.0 + gap) / (3.0 + gap)).floor() as usize).clamp(4, 24);
    let bw = ((w - pad * 2.0 - gap * (n as f32 - 1.0)) / n as f32).max(1.5);
    let white = Color::hex(0xFFFFFF);

    for i in 0..n {
        let fi = i as f32;
        let u = fi / (n as f32 - 1.0);
        let envelope = 0.55 + 0.45 * (u * std::f32::consts::PI).sin();
        // 速度越快，波动频率越高
        let freq = 0.35 + speed * 0.9;
        let wave = 0.5
            + 0.32 * (t * (1.2 + speed * 3.4) + fi * freq).sin()
            + 0.18 * (t * (0.8 + speed * 1.9) + fi * freq * 1.7 + 1.3).sin();
        let amp = (0.18 + 0.82 * wave.clamp(0.0, 1.0)) * envelope;
        let bh = (h * 0.12 + amp * (h * 0.72) * (0.25 + 0.75 * bright)).clamp(6.0, h - 4.0);
        let x = rect.x + pad + fi * (bw + gap);
        let color = base.mix(white, 0.12 + 0.40 * wave.clamp(0.0, 1.0));
        fill_round(f, x, rect.y + (h - bh) / 2.0, bw, bh, bw / 2.0, color.alpha(0.50 + 0.45 * bright));
    }
}
