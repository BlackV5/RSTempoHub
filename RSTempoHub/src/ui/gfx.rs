//! 画布绘制：品牌标识、设备徽标、连接动画、均衡器与灯光预览。

use cpui::{Color, ColorStop, GradientShape, IconName, Painter, Rect};

use super::pal;

fn mix3(a: Color, b: Color, c: Color, u: f32) -> Color {
    let u = u.clamp(0.0, 1.0);
    if u < 0.5 {
        a.mix(b, u * 2.0)
    } else {
        b.mix(c, (u - 0.5) * 2.0)
    }
}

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

/// 未连接页面的雷达脉冲动画。
pub fn hero_orb(p: &mut Painter<'_>, t: f32) {
    let (w, h) = p.size();
    if w < 20.0 || h < 20.0 {
        return;
    }
    let center = (w / 2.0, h / 2.0);
    let accent = pal().accent;
    let violet = pal().violet;

    // 静止的细环
    p.circle(center, 46.0, 1.0, pal().border_light.alpha(0.7));
    p.circle(center, 62.0, 1.0, pal().border_light.alpha(0.35));

    // 向外扩散的脉冲环
    for k in 0..3 {
        let phase = (t * 0.5 + k as f32 / 3.0).fract();
        let radius = 28.0 + phase * 34.0;
        let alpha = (1.0 - phase) * 0.5;
        p.circle(center, radius, 1.6, accent.alpha(alpha));
    }

    // 中心白底圆角方块 + 黑色耳机（与应用图标一致）
    let s = 56.0;
    p.rounded(
        Rect::new(center.0 - s / 2.0, center.1 - s / 2.0, s, s),
        17.0,
        Color::hex(0xFFFFFF),
    );
    p.icon(
        IconName::Headphones,
        Rect::new(center.0 - 15.0, center.1 - 15.0, 30.0, 30.0),
        Color::hex(0x111111),
    );
    // 轨道上的小光点
    for k in 0..2 {
        let ang = t * (0.7 + k as f32 * 0.35) + k as f32 * 2.7;
        let r = 46.0 + k as f32 * 16.0;
        let px = center.0 + ang.cos() * r;
        let py = center.1 + ang.sin() * r;
        p.circle((px, py), 2.4, 3.2, if k == 0 { pal().cyan } else { violet });
    }
}

/// 概览页主卡片的动态均衡器条。
pub fn equalizer(p: &mut Painter<'_>, t: f32) {
    let (w, h) = p.size();
    if w < 40.0 || h < 10.0 {
        return;
    }
    let n = 26usize;
    let gap = 4.0;
    let bw = ((w - gap * (n as f32 - 1.0)) / n as f32).max(3.0);
    let cyan = pal().cyan;
    let accent = pal().accent;
    let violet = pal().violet;
    let floor = h * 0.14;

    for i in 0..n {
        let fi = i as f32;
        let u = fi / (n as f32 - 1.0);
        // 中间高、两侧略低 + 多频叠加的律动
        let envelope = 0.62 + 0.38 * (u * std::f32::consts::PI).sin();
        let wave = 0.5
            + 0.27 * (t * 2.3 + fi * 0.52).sin()
            + 0.15 * (t * 3.9 + fi * 1.13).sin()
            + 0.10 * (t * 1.35 + fi * 0.21).sin();
        let v = wave.clamp(0.06, 1.0) * envelope;
        let bh = (floor + v * (h - floor - 6.0)).clamp(8.0, h);
        let x = fi * (bw + gap);
        let color = mix3(cyan, accent, violet, u);
        p.rounded(Rect::new(x, h - bh, bw, bh), bw / 2.0, color.alpha(0.92));
        // 顶端亮点
        p.circle((x + bw / 2.0, h - bh + 2.0), bw * 0.22, bw * 0.44, Color::hex(0xFFFFFF).alpha(0.55));
    }
}

/// 扁平卡片上的单色声波条（轻量动效，用于音效页 / 概览页）。
pub fn eq_bars(p: &mut Painter<'_>, t: f32, color: Color, phase: f32) {
    let (w, h) = p.size();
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
        let x = fi * (bw + gap);
        p.rounded(Rect::new(x, h - bh, bw, bh), bw / 2.0, color.alpha(0.88));
    }
}

/// 降噪页的扩散脉冲环 + 居中盾牌（简洁的主动降噪示意）。
pub fn pulse_rings(p: &mut Painter<'_>, t: f32, color: Color) {
    let (w, h) = p.size();
    if w < 24.0 || h < 24.0 {
        return;
    }
    let c = (w / 2.0, h / 2.0);
    let rmax = (w.min(h) / 2.0) - 2.0;
    p.circle(c, rmax * 0.92, 1.0, pal().border_light.alpha(0.8));
    for k in 0..2 {
        let phase = (t * 0.45 + k as f32 * 0.5).fract();
        let r = rmax * (0.28 + phase * 0.64);
        p.circle(c, r, 1.5, color.alpha((1.0 - phase) * 0.55));
    }
    p.circle(c, rmax * 0.30, rmax * 0.60, color.alpha(0.16));
    p.icon(
        IconName::ShieldCheck,
        Rect::new(c.0 - rmax * 0.26, c.1 - rmax * 0.26, rmax * 0.52, rmax * 0.52),
        color,
    );
}

/// 场景页的轨道光点 + 中心星标（轻量动效）。
pub fn scene_orbit(p: &mut Painter<'_>, t: f32, c1: Color, c2: Color) {
    let (w, h) = p.size();
    if w < 24.0 || h < 24.0 {
        return;
    }
    let c = (w / 2.0, h / 2.0);
    let rmax = (w.min(h) / 2.0) - 2.0;
    p.circle(c, rmax * 0.72, 1.0, pal().border_light.alpha(0.8));
    p.circle(c, rmax * 0.40, rmax * 0.80, pal().accent.alpha(0.14));
    p.icon(
        IconName::Sparkle,
        Rect::new(c.0 - rmax * 0.26, c.1 - rmax * 0.26, rmax * 0.52, rmax * 0.52),
        pal().accent,
    );
    for k in 0..3 {
        let ang = t * 0.6 + k as f32 * std::f32::consts::TAU / 3.0;
        let r = rmax * 0.72;
        let px = c.0 + ang.cos() * r;
        let py = c.1 + ang.sin() * r;
        let col = if k % 2 == 0 { c1 } else { c2 };
        p.circle((px, py), 3.0, 6.0, col);
    }
}

/// 灯光页的灯效预览：随速度与亮度变化的彩色声波条。
pub fn light_preview(p: &mut Painter<'_>, t: f32, r: u8, g: u8, b: u8, brightness: f32, speed: f32) {
    let (w, h) = p.size();
    if w < 40.0 || h < 12.0 {
        return;
    }
    let base = Color { r: r as f32 / 255.0, g: g as f32 / 255.0, b: b as f32 / 255.0, a: 1.0 };
    let bright = brightness.clamp(0.0, 1.0);
    let speed = speed.clamp(0.0, 1.0);

    // 深色预览底：白色 / 浅色灯光在明亮主题的浅色卡片上同样清晰可见
    p.rounded(Rect::new(0.0, 0.0, w, h), 14.0, Color::hex(0x0F1319));
    // 背景光晕
    p.fill_gradient(
        Rect::new(1.0, 1.0, w - 2.0, h - 2.0),
        13.0,
        GradientShape::Linear(120.0),
        &[
            ColorStop::new(base.alpha(0.22 + 0.30 * bright), 0.0),
            ColorStop::new(base.alpha(0.06), 0.65),
            ColorStop::new(base.alpha(0.0), 1.0),
        ],
    );

    let n = 24usize;
    let pad = 10.0;
    let gap = 4.0;
    let bw = ((w - pad * 2.0 - gap * (n as f32 - 1.0)) / n as f32).max(3.0);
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
        let x = pad + fi * (bw + gap);
        let color = base.mix(white, 0.12 + 0.40 * wave.clamp(0.0, 1.0));
        p.rounded(Rect::new(x, (h - bh) / 2.0, bw, bh), bw / 2.0, color.alpha(0.50 + 0.45 * bright));
    }
}
