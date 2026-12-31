//! 各功能页面的绘制：扁平化卡片式布局，精简文字，用图形与轻量动效表达功能。
//! 页面：概览 / 降噪 / 音效 / 场景 / 灯光 / 设置。

use std::time::Instant;

use cpui::{Align, Color, CursorIcon, IconName, Sizing, Style, Theme, Ui};

use super::gfx;
use super::*;
use crate::catalog;
use crate::light_cfg::LightOption;

// ---------------- 通用小部件 ----------------

/// 扁平卡片容器：纯色底 + 1px 描边，无渐变、无阴影。
fn page_card<'a>(ui: &mut Ui<'a>, f: impl FnOnce(&mut Ui<'a>)) {
    let t = ui.theme();
    ui.column()
        .w_fill()
        .rounded(14)
        .bg(pal().card)
        .border(1.0, t.border)
        .p(18)
        .gap(12)
        .children(f);
}

/// 卡片标题（精简文字：不再渲染冗长副标题）。
fn section_title<'a>(ui: &mut Ui<'a>, title: &str, _desc: Option<&str>) {
    ui.text(title).text_size(15.5).font_semibold().text_color(pal().text);
}

fn pill(ui: &mut Ui<'_>, text: &str, color: Color) {
    ui.container(Style::row().items_center().rounded(9999).bg(color.alpha(0.12)).px(9).py(3)).children(|ui| {
        ui.text(text).text_size(11.0).font_medium().text_color(color);
    });
}

fn loading_card(ui: &mut Ui<'_>, text: &str) {
    let t = ui.theme();
    ui.container(
        Style::row()
            .w_fill()
            .rounded(14)
            .bg(pal().card)
            .border(1.0, t.border)
            .p(24)
            .gap(12)
            .items_center()
            .justify_center(),
    )
    .children(|ui| {
        ui.spinner().size(16.0);
        ui.text(text).text_size(13.0).text_color(pal().muted);
    });
}

fn centered_note(ui: &mut Ui<'_>, icon: IconName, color: Color, title: &str, desc: &str) {
    let t = ui.theme();
    ui.container(
        Style::column()
            .w_fill()
            .rounded(14)
            .bg(pal().card)
            .border(1.0, t.border)
            .p(24)
            .gap(10)
            .items_center(),
    )
    .children(|ui| {
        let _ = ui.canvas(44, 44).paint(move |p| gfx::icon_tile(p, icon, color));
        ui.text(title).text_size(16.0).font_semibold().text_color(pal().text);
        ui.container(Style::default().max_w(520.0)).children(|ui| {
            ui.text(desc).text_size(12.5).text_color(pal().muted).text_align(Align::Center);
        });
    });
}

fn setting_row<'a>(
    ui: &mut Ui<'a>,
    icon: IconName,
    color: Color,
    title: &str,
    desc: Option<&str>,
    right: impl FnOnce(&mut Ui<'a>),
) {
    ui.row().w_fill().items_center().gap(12).children(|ui| {
        let _ = ui.canvas(36, 36).paint(move |p| gfx::icon_tile(p, icon, color));
        ui.column().gap(2).w_fill().children(|ui| {
            ui.text(title).text_size(14.5).font_semibold().text_color(pal().text);
            if let Some(d) = desc {
                ui.text(d).text_size(11.5).text_color(pal().muted);
            }
        });
        right(ui);
    });
}

fn option_card<'u, 'a, R>(
    ui: &'u mut Ui<'a>,
    t: &Theme,
    selected: bool,
    accent: Color,
    f: impl FnOnce(&mut Ui<'a>) -> R,
) -> (R, cpui::Response) {
    let style = Style::column()
        .w_fill()
        .rounded(12)
        .p(14)
        .gap(8)
        .bg(if selected { accent.alpha(0.10) } else { pal().card_deep })
        .border(if selected { 1.5 } else { 1.0 }, if selected { accent } else { t.border });
    ui.container(style)
        .hover(move |s| {
            if selected {
                s
            } else {
                s.bg(pal().hover).border(1.0, pal().border_light)
            }
        })
        .children_with_response(f)
}

fn info_tile(ui: &mut Ui<'_>, label: &str, value: &str) {
    let t = ui.theme();
    ui.column()
        .w_fill()
        .rounded(10)
        .bg(pal().card_deep)
        .border(1.0, t.border)
        .px(12)
        .py(8)
        .gap(2)
        .children(|ui| {
            ui.text(label).text_size(11.0).text_color(pal().muted);
            ui.text(value).text_size(12.5).font_medium().text_color(pal().text).truncate();
        });
}

/// 紧凑选择芯片：选中时用强调色描边与浅底，返回是否被点击。
fn chip_button(ui: &mut Ui<'_>, label: &str, selected: bool, accent: Color) -> bool {
    let t = ui.theme();
    let bg = if selected { accent.alpha(0.14) } else { pal().card_deep };
    let border = if selected { accent } else { t.border };
    let resp = ui
        .container(Style::row().items_center().gap(6).rounded(9999).bg(bg).border(1.0, border).px(12).py(6))
        .hover(move |s| if selected { s } else { s.bg(pal().hover).border(1.0, pal().border_light) })
        .children_with_response(|ui| {
            if selected {
                ui.icon(IconName::Check).size(12.0).text_color(accent);
            }
            ui.text(label)
                .text_size(13.0)
                .text_color(if selected { pal().text } else { pal().text_soft })
                .when(selected, |e| e.font_semibold());
        })
        .1;
    if resp.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    resp.clicked()
}

fn palette_color(i: usize) -> Color {
    let p = pal();
    let list = [p.accent, p.cyan, p.violet, p.success, p.warning, p.danger];
    list[i % list.len()]
}

fn scene_icon(label: &str) -> IconName {
    match label {
        "游戏模式" => IconName::Zap,
        "空间音频" | "空间音效" => IconName::Sparkle,
        _ => IconName::MusicNote,
    }
}

fn anc_icon(label: &str) -> IconName {
    if label.contains("深度") {
        IconName::ShieldCheck
    } else if label.contains("防风") {
        IconName::Cloud
    } else if label.contains("环境") {
        IconName::VolumeHigh
    } else if label.contains("关") {
        IconName::Power
    } else {
        IconName::Shield
    }
}

const COLOR_PRESETS: [u32; 10] = [
    0xFF5A8A, // 樱粉
    0xF87171, // 珊瑚红
    0xFB923C, // 暖橙
    0xFBBF24, // 琥珀
    0xA3E635, // 青柠
    0x34D399, // 翡翠绿
    0x2DD4BF, // 松石绿
    0x38BDF8, // 天蓝
    0x7C8CFF, // 靛蓝
    0xA78BFA, // 紫罗兰
];

fn light_kind_tag(opt: &LightOption) -> &'static str {
    match (opt.rgb, opt.rate, opt.bright) {
        (true, true, _) => "彩色 · 动态",
        (true, false, _) => "彩色 · 静态",
        (false, true, _) => "律动",
        (false, false, _) => "氛围",
    }
}

// ---------------- 概览 ----------------

impl RSTempoHubApp {
    pub(super) fn page_overview(&mut self, ui: &mut Ui<'_>, now: Instant) {
        if self.conn.is_none() {
            self.overview_disconnected(ui);
            return;
        }
        self.overview_connected(ui, now);
    }

    fn overview_connected(&mut self, ui: &mut Ui<'_>, now: Instant) {
        let Some(rt) = self.conn.clone() else { return; };
        let t = ui.theme();

        self.device_header_card(ui, &rt);
        self.volume_card(ui, &rt, now);
        self.rename_card(ui, &rt, now);

        // ---- 当前设置速览（卡片网格） ----
        let mut cards: Vec<(Page, IconName, Color, &'static str, String, String, Option<Color>)> = Vec::new();
        if self.page_available(Page::Anc) {
            if let Some(o) = rt.anc_option() {
                let sub = if o.ambient { format!("{:+} dB", rt.anc_db) } else { String::new() };
                cards.push((Page::Anc, anc_icon(o.label), pal().cyan, "降噪", o.label.to_string(), sub, None));
            } else {
                cards.push((Page::Anc, IconName::ShieldCheck, pal().cyan, "降噪", "…".into(), String::new(), None));
            }
        }
        if self.page_available(Page::Sound) {
            match rt.eq_option() {
                Some(o) => cards.push((Page::Sound, IconName::MusicNote, pal().accent, "音效", o.label.to_string(), String::new(), None)),
                None => cards.push((Page::Sound, IconName::MusicNote, pal().accent, "音效", "…".into(), String::new(), None)),
            }
        }
        if self.page_available(Page::Scene) {
            if let Some(o) = rt.scene_option() {
                cards.push((Page::Scene, scene_icon(o.label), pal().violet, "场景", o.label.to_string(), String::new(), None));
            }
        }
        if self.page_available(Page::Light) {
            if let Some(o) = rt.current_light_option() {
                let g = rt.light.group_for(&o);
                let mut parts: Vec<String> = Vec::new();
                if o.bright {
                    let max_raw = (o.bright_max * o.bright_mag).max(1.0);
                    let pct = (g.brightness as f32 / max_raw * 100.0).round().clamp(0.0, 100.0);
                    parts.push(format!("亮度 {pct:.0}%"));
                }
                if o.rate {
                    parts.push(format!("速度 {}", g.speed));
                }
                cards.push((
                    Page::Light,
                    IconName::Lightbulb,
                    pal().warning,
                    "灯光",
                    o.name.to_string(),
                    parts.join(" · "),
                    Some(g.rgb()),
                ));
            } else {
                cards.push((Page::Light, IconName::Lightbulb, pal().warning, "灯光", "…".into(), String::new(), Some(pal().border_light)));
            }
        }
        if rt.caps.as_ref().map(|c| c.bass_adjust).unwrap_or(false) || rt.bass_known {
            cards.push((
                Page::Sound,
                IconName::Flame,
                pal().danger,
                "低音",
                format!("{:+} 级", rt.bass_level()),
                String::new(),
                None,
            ));
        }

        if cards.is_empty() {
            loading_card(ui, "正在读取设备状态…");
        } else {
            ui.grid(200).gap(12).children(|ui| {
                for (target, icon, color, title, value, sub, swatch) in cards {
                    let resp = ui
                        .container(
                            Style::column()
                                .w_fill()
                                .rounded(12)
                                .bg(pal().card)
                                .border(1.0, t.border)
                                .p(14)
                                .gap(6),
                        )
                        .hover(move |s| s.bg(pal().hover).border(1.0, pal().border_light))
                        .children_with_response(|ui| {
                            ui.row().w_fill().items_center().justify_between().children(|ui| {
                                let _ = ui.canvas(32, 32).paint(move |p| gfx::icon_tile(p, icon, color));
                                match swatch {
                                    Some(c) => {
                                        let _ = ui.container(
                                            Style::default().w(10).h(10).rounded(9999).bg(c).border(2.0, pal().border_light),
                                        );
                                    }
                                    None => {
                                        ui.icon(IconName::ChevronRight).size(14.0).text_color(pal().muted);
                                    }
                                }
                            });
                            ui.text(value.as_str()).text_size(16.0).font_semibold().text_color(pal().text).truncate();
                            ui.text(title).text_size(11.5).text_color(pal().muted);
                            // 固定副标题行高，保证所有速览卡片等高（空副标题也占位）
                            ui.container(Style::row().w_fill().h(15.0).items_center()).children(|ui| {
                                if !sub.is_empty() {
                                    ui.text(sub.as_str()).text_size(11.0).text_color(pal().muted).truncate();
                                }
                            });
                        })
                        .1;
                    if resp.hovered() {
                        ui.set_cursor(CursorIcon::Pointer);
                    }
                    if resp.clicked() {
                        self.page = target;
                    }
                }
            });
        }

    }

    /// 设备主卡片：连接状态、产品名、自动恢复徽标、固件 / 电量与右上角不规则波形。
    fn device_header_card(&mut self, ui: &mut Ui<'_>, rt: &DeviceRuntime) {
        let t = ui.theme();
        ui.container(
            Style::row()
                .w_fill()
                .rounded(16)
                .bg(pal().card)
                .border(1.0, t.border)
                .p(20)
                .gap(18)
                .items_center(),
        )
        .children(|ui| self.device_header_body(ui, rt));
    }

    /// 设备信息主体：左侧状态 / 名称 / 固件电量，右侧不规则波形（概览与极简模块共用）。
    fn device_header_body(&mut self, ui: &mut Ui<'_>, rt: &DeviceRuntime) {
        ui.row().w_fill().items_center().gap(18).children(|ui| {
            ui.column().gap(7).w_fill().children(|ui| {
                ui.row().items_center().gap(8).children(|ui| {
                    let (text, color, bg) = if rt.is_demo {
                        ("演示模式", pal().warning, pal().warning.alpha(0.14))
                    } else {
                        ("已连接", pal().success, pal().success.alpha(0.14))
                    };
                    ui.row().items_center().gap(6).rounded(9999).bg(bg).px(9).py(3).children(|ui| {
                        let _ = ui.container(Style::default().w(6).h(6).rounded(9999).bg(color));
                        ui.text(text).text_size(11.5).font_medium().text_color(color);
                    });
                    if let Some(n) = &rt.bt_name {
                        ui.text(n.as_str()).text_size(12.0).text_color(pal().muted).truncate();
                    }
                });
                ui.row().items_center().gap(10).children(|ui| {
                    ui.text(rt.product.as_str()).text_size(26.0).font_bold().text_color(pal().text);
                    // 自动恢复状态徽标：绿色=开启，红色=关闭（开关只在设置页）
                    let auto_on = self.settings.auto_apply;
                    let (fg, bg, bd) = if auto_on {
                        (pal().success, pal().success.alpha(0.14), pal().success.alpha(0.45))
                    } else {
                        (pal().danger, pal().danger.alpha(0.14), pal().danger.alpha(0.45))
                    };
                    ui.container(
                        Style::row()
                            .items_center()
                            .rounded(9999)
                            .bg(bg)
                            .border(1.0, bd)
                            .px(10)
                            .py(4),
                    )
                    .children(|ui| {
                        ui.text(format!("自动恢复 {}", if auto_on { "已开启" } else { "已关闭" }))
                            .text_size(11.5)
                            .font_medium()
                            .text_color(fg);
                    });
                });
                let mut meta: Vec<String> = Vec::new();
                if let Some(v) = &rt.version {
                    meta.push(format!("固件 {v}"));
                }
                meta.push(format!("PID {}", rt.pid));
                ui.text(meta.join("  ·  ")).text_size(12.0).text_color(pal().muted).tabular_nums(true);

                if let Some(b) = rt.battery {
                    let bar_color = if b > 50 {
                        pal().success
                    } else if b > 20 {
                        pal().warning
                    } else {
                        pal().danger
                    };
                    ui.row().w_fill().gap(10).items_center().mt(4).children(|ui| {
                        ui.icon(IconName::Battery).size(15.0).text_color(bar_color);
                        let _ = ui.canvas(Sizing::FILL, 6).paint(move |p| {
                            let (w, h) = p.size();
                            p.rounded(cpui::Rect::new(0.0, 0.0, w, h), h / 2.0, pal().track);
                            let fw = (w * (b as f32 / 100.0)).clamp(0.0, w);
                            if fw > 0.5 {
                                p.rounded(cpui::Rect::new(0.0, 0.0, fw, h), h / 2.0, bar_color);
                            }
                        });
                        ui.text(format!("{b}%")).text_size(12.5).font_medium().text_color(pal().text_soft).tabular_nums(true);
                    });
                }
            });
            // 右上角动态波形：CPUI 原生动画区域（不规则噪声波形），只重绘该区域
            let _ = ui.custom_area(gfx::ANIM_EQUALIZER, 220, 104).animated();
        });
    }

    /// 音量卡片：加减按钮 + 大号数值 + 滑动条。
    fn volume_card(&mut self, ui: &mut Ui<'_>, rt: &DeviceRuntime, now: Instant) {
        if !(rt.caps.as_ref().map(|c| c.volume).unwrap_or(false) || rt.volume_known) {
            return;
        }
        page_card(ui, |ui| self.volume_body(ui, rt, now));
    }

    /// 音量控制主体（概览与极简模块共用）。
    fn volume_body(&mut self, ui: &mut Ui<'_>, rt: &DeviceRuntime, now: Instant) {
        let max = rt.volume_max.max(1) as i32;
        let cur = (rt.volume_cur as i32).clamp(0, max);
        ui.row().w_fill().items_center().gap(12).children(|ui| {
            let icon = if cur == 0 { IconName::VolumeOff } else { IconName::VolumeHigh };
            let _ = ui.canvas(38, 38).paint(move |p| gfx::icon_tile(p, icon, pal().accent));
            ui.text("音量").text_size(14.5).font_semibold().text_color(pal().text);
            let _ = ui.container(Style::default().w_fill());
            if controls::step_button(ui, IconName::Minus, 36.0) {
                self.set_volume(cur - 1, now);
            }
            ui.row().items_baseline().gap(4).children(|ui| {
                ui.text(format!("{cur}"))
                    .text_size(30.0)
                    .font_bold()
                    .text_color(pal().accent)
                    .tabular_nums(true);
                ui.text(format!("/ {max}"))
                    .text_size(12.5)
                    .text_color(pal().muted)
                    .tabular_nums(true);
            });
            if controls::step_button(ui, IconName::Plus, 36.0) {
                self.set_volume(cur + 1, now);
            }
        });
        let mut vol = cur as f32;
        if controls::big_slider(ui, &mut vol, 0.0, max as f32, Some(1.0), controls::SLIDER_MD, pal().accent) {
            self.set_volume(vol.round() as i32, now);
        }
    }

    /// 设备蓝牙名称卡片（针对当前设备单独修改）。
    fn rename_card(&mut self, ui: &mut Ui<'_>, rt: &DeviceRuntime, now: Instant) {
        if !rt.caps.as_ref().map(|c| c.query_name).unwrap_or(false) {
            return;
        }
        page_card(ui, |ui| {
            ui.row().w_fill().items_center().gap(10).children(|ui| {
                let _ = ui.canvas(32, 32).paint(|p| gfx::icon_tile(p, IconName::Bluetooth, pal().cyan));
                ui.text("设备蓝牙名称").text_size(14.0).font_semibold().text_color(pal().text);
            });
            self.rename_body(ui, rt, now);
        });
    }

    /// 蓝牙名称修改主体：输入框 + 字数计数 + 保存（概览与极简模块共用）。
    fn rename_body(&mut self, ui: &mut Ui<'_>, rt: &DeviceRuntime, now: Instant) {
        let Some(caps) = rt.caps.clone() else { return; };
        let limit = if caps.name_limit > 0 { caps.name_limit as usize } else { 24 };
        if !self.rename_dirty {
            if let Some(cur) = &rt.bt_name {
                if self.rename_input != *cur {
                    self.rename_input = cur.clone();
                }
            }
        }
        let count = self.rename_input.chars().count();
        let mut submit = false;
        ui.row().w_fill().items_center().gap(8).children(|ui| {
            let resp = ui
                .text_input(&mut self.rename_input)
                .placeholder("输入新的设备名称")
                .max_length(limit)
                .w_fill()
                .response();
            if resp.changed() {
                self.rename_dirty = true;
            }
            if resp.submitted() {
                submit = true;
            }
            ui.text(format!("{count}/{limit}")).text_size(11.5).text_color(pal().muted).tabular_nums(true);
            if ui.button("保存").primary().small().icon(IconName::Send).clicked() {
                submit = true;
            }
        });
        if submit {
            self.submit_rename(now);
        }
    }

    fn overview_disconnected(&mut self, ui: &mut Ui<'_>) {
        let t = ui.theme();

        ui.container(
            Style::column()
                .w_fill()
                .rounded(16)
                .bg(pal().card)
                .border(1.0, t.border)
                .p(28)
                .gap(10)
                .items_center(),
        )
        .children(|ui| {
            let _ = ui.custom_area(gfx::ANIM_HERO_ORB, 132, 132).animated();
            ui.text("连接 EDIFIER 设备").text_size(22.0).font_bold().text_color(pal().text);
            ui.text("使用 USB 数据线连接，或进入演示模式").text_size(12.5).text_color(pal().muted);
            ui.row().gap(10).mt(10).items_center().children(|ui| {
                if ui.button("重新扫描").primary().icon(IconName::Refresh).clicked() {
                    self.rescan();
                }
                if ui.button("演示模式").outline().icon(IconName::Sparkle).clicked() {
                    self.enter_demo();
                }
            });
        });

        ui.grid(220).gap(12).children(|ui| {
            let steps = [
                (IconName::Usb, "连接设备", "USB 数据线"),
                (IconName::Sparkle, "自动识别", "按设备能力显示"),
                (IconName::RotateCcw, "自动恢复", "连接后恢复上次设置"),
            ];
            for (icon, title, desc) in steps {
                ui.column()
                    .w_fill()
                    .rounded(12)
                    .bg(pal().card)
                    .border(1.0, t.border)
                    .p(16)
                    .gap(6)
                    .items_center()
                    .children(|ui| {
                        let _ = ui.canvas(34, 34).paint(move |p| gfx::icon_tile(p, icon, pal().accent));
                        ui.text(title).text_size(14.0).font_semibold().text_color(pal().text);
                        ui.text(desc).text_size(11.5).text_color(pal().muted);
                    });
            }
        });
    }
}

// ---------------- 降噪 ----------------

impl RSTempoHubApp {
    pub(super) fn page_anc(&mut self, ui: &mut Ui<'_>, now: Instant) {
        let Some(rt) = self.conn.clone() else { return; };
        let t = ui.theme();
        if rt.caps.is_none() && !rt.anc_known && !rt.caps_timed_out {
            loading_card(ui, "读取设备能力…");
            return;
        }
        let options = catalog::anc_options(rt.anc_type);
        if !rt.anc_known && options.is_empty() {
            loading_card(ui, "读取降噪状态…");
            return;
        }
        if options.is_empty() {
            centered_note(
                ui,
                IconName::ShieldCheck,
                pal().accent,
                "暂不支持该降噪方案",
                &format!("设备返回的降噪类型为 {}。", rt.anc_type),
            );
            return;
        }

        let cur = rt.anc_option();
        ui.container(
            Style::row()
                .w_fill()
                .rounded(16)
                .bg(pal().card)
                .border(1.0, t.border)
                .p(18)
                .gap(16)
                .items_center(),
        )
        .children(|ui| {
            let _ = ui.custom_area(gfx::ANIM_PULSE_RINGS, 92, 92).animated();
            ui.column().gap(6).w_fill().children(|ui| {
                ui.text(cur.map(|o| o.label).unwrap_or("未知模式"))
                    .text_size(22.0)
                    .font_bold()
                    .text_color(pal().text);
                if let Some(o) = cur {
                    pill(
                        ui,
                        if o.ambient { "环境声" } else { "主动降噪" },
                        if o.ambient { pal().success } else { pal().cyan },
                    );
                }
            });
        });

        ui.grid(190).gap(12).children(|ui| {
            for opt in options {
                let selected = rt.anc_known && rt.anc_index == opt.index;
                let accent = pal().cyan;
                let icon = anc_icon(opt.label);
                let resp = option_card(ui, &t, selected, accent, |ui| {
                    ui.column().w_fill().gap(8).items_center().children(|ui| {
                        let _ = ui.canvas(38, 38).paint(move |p| gfx::icon_tile(p, icon, accent));
                        ui.row().items_center().gap(6).children(|ui| {
                            ui.text(opt.label)
                                .text_size(14.0)
                                .font_semibold()
                                .text_color(if selected { pal().text } else { pal().text_soft });
                            if selected {
                                ui.icon(IconName::Check).size(13.0).text_color(accent);
                            }
                        });
                    });
                })
                .1;
                if resp.hovered() {
                    ui.set_cursor(CursorIcon::Pointer);
                }
                if resp.clicked() && !(selected && rt.anc_known) {
                    self.choose_anc(opt.index, now);
                }
            }
        });

        if let Some(o) = cur {
            if o.ambient && rt.anc_known {
                let db = rt.anc_db.clamp(-6, 6) as i32;
                page_card(ui, |ui| {
                    ui.row().w_fill().justify_between().items_center().children(|ui| {
                        ui.text("环境声级别").text_size(14.5).font_semibold().text_color(pal().text);
                        pill(ui, &format!("{db:+} dB"), pal().cyan);
                    });
                    let mut db_f = db as f32;
                    if controls::big_slider(ui, &mut db_f, -6.0, 6.0, Some(1.0), controls::SLIDER_MD, pal().cyan) {
                        self.set_anc_db(db_f.round() as i8, now);
                    }
                });
            }
        }
    }
}

// ---------------- 音效 ----------------

impl RSTempoHubApp {
    pub(super) fn page_sound(&mut self, ui: &mut Ui<'_>, now: Instant) {
        let Some(rt) = self.conn.clone() else { return; };
        let t = ui.theme();
        let eq_type = rt.eq_type();
        let options = catalog::eq_options(eq_type);

        if options.is_empty() {
            if rt.caps.is_none() && !rt.caps_timed_out {
                loading_card(ui, "读取音效配置…");
            } else {
                centered_note(
                    ui,
                    IconName::MusicNote,
                    pal().accent,
                    "暂无可用的音效预设",
                    &format!("设备返回的均衡器类型为 {eq_type}。"),
                );
            }
        } else {
            let current = options.iter().find(|o| o.index == rt.eq_index).copied();
            ui.container(
                Style::row()
                    .w_fill()
                    .rounded(16)
                    .bg(pal().card)
                    .border(1.0, t.border)
                    .p(18)
                    .gap(18)
                    .items_center(),
            )
            .children(|ui| {
                let _ = ui.custom_area(gfx::ANIM_EQ_BARS, 150, 56).animated();
                ui.text(current.map(|o| o.label).unwrap_or("未知模式"))
                    .text_size(22.0)
                    .font_bold()
                    .text_color(pal().text);
            });

            ui.grid(165).gap(12).children(|ui| {
                for (i, opt) in options.iter().enumerate() {
                    let selected = rt.eq_index == opt.index;
                    let accent = palette_color(i);
                    let resp = option_card(ui, &t, selected, accent, |ui| {
                        ui.column().w_fill().gap(8).items_center().children(|ui| {
                            let _ = ui.canvas(36, 36).paint(move |p| gfx::icon_tile(p, IconName::MusicNote, accent));
                            ui.row().items_center().gap(6).children(|ui| {
                                ui.text(opt.label)
                                    .text_size(14.0)
                                    .font_semibold()
                                    .text_color(if selected { pal().text } else { pal().text_soft });
                                if selected {
                                    ui.icon(IconName::Check).size(13.0).text_color(accent);
                                }
                            });
                        });
                    })
                    .1;
                    if resp.hovered() {
                        ui.set_cursor(CursorIcon::Pointer);
                    }
                    if resp.clicked() && !selected {
                        self.choose_eq(opt.index, now);
                    }
                }
            });
        }

        // ---- 低音调节 ----
        if rt.caps.as_ref().map(|c| c.bass_adjust).unwrap_or(false) || rt.bass_known {
            let level = rt.bass_level();
            page_card(ui, |ui| {
                ui.row().w_fill().justify_between().items_center().children(|ui| {
                    ui.row().items_center().gap(8).children(|ui| {
                        let _ = ui.canvas(30, 30).paint(|p| gfx::icon_tile(p, IconName::Flame, pal().danger));
                        ui.text("低音").text_size(14.5).font_semibold().text_color(pal().text);
                    });
                    pill(ui, &format!("{level:+} 级"), pal().danger);
                });
                let mut level_f = level as f32;
                if controls::big_slider(ui, &mut level_f, -6.0, 6.0, Some(1.0), controls::SLIDER_MD, pal().danger) {
                    self.set_bass(level_f.round() as i32, now);
                }
            });
        }
    }
}

// ---------------- 场景 ----------------

impl RSTempoHubApp {
    pub(super) fn page_scene(&mut self, ui: &mut Ui<'_>, now: Instant) {
        let Some(rt) = self.conn.clone() else { return; };
        let t = ui.theme();
        if !rt.scene_known || rt.scene_type == 0 {
            loading_card(ui, "读取场景模式…");
            return;
        }
        let options = catalog::scene_options(rt.scene_type);
        let cur = rt.scene_option();

        ui.container(
            Style::row()
                .w_fill()
                .rounded(16)
                .bg(pal().card)
                .border(1.0, t.border)
                .p(18)
                .gap(16)
                .items_center(),
        )
        .children(|ui| {
            let _ = ui.custom_area(gfx::ANIM_SCENE_ORBIT, 88, 88).animated();
            ui.text(cur.map(|o| o.label).unwrap_or("未知模式"))
                .text_size(22.0)
                .font_bold()
                .text_color(pal().text);
        });

        ui.grid(190).gap(12).children(|ui| {
            for (i, opt) in options.iter().enumerate() {
                let selected = rt.scene_index == opt.index;
                let accent = palette_color(i + 2);
                let icon = scene_icon(opt.label);
                let resp = option_card(ui, &t, selected, accent, |ui| {
                    ui.column().w_fill().gap(8).items_center().children(|ui| {
                        let _ = ui.canvas(38, 38).paint(move |p| gfx::icon_tile(p, icon, accent));
                        ui.row().items_center().gap(6).children(|ui| {
                            ui.text(opt.label)
                                .text_size(14.0)
                                .font_semibold()
                                .text_color(if selected { pal().text } else { pal().text_soft });
                            if selected {
                                ui.icon(IconName::Check).size(13.0).text_color(accent);
                            }
                        });
                    });
                })
                .1;
                if resp.hovered() {
                    ui.set_cursor(CursorIcon::Pointer);
                }
                if resp.clicked() && !selected {
                    self.choose_scene(opt.index, now);
                }
            }
        });
    }
}

// ---------------- 灯光 ----------------

impl RSTempoHubApp {
    pub(super) fn page_light(&mut self, ui: &mut Ui<'_>, now: Instant) {
        let Some(rt) = self.conn.clone() else { return; };
        let options = rt.light_options();
        if options.is_empty() {
            if !rt.light.known {
                loading_card(ui, "读取灯光配置…");
            } else {
                centered_note(
                    ui,
                    IconName::Lightbulb,
                    pal().warning,
                    "暂未收录该灯光方案",
                    &format!("设备返回的灯效数组为 {}。", rt.light.array_type),
                );
            }
            return;
        }
        let t = ui.theme();
        let opt = rt.current_light_option().unwrap_or(options[0]);
        let g = rt.light.group_for(&opt);
        // 同步预览参数快照，供 App::paint 在动画帧中读取
        let raw_max = (opt.bright_max * opt.bright_mag).max(1.0);
        let norm_bri = if opt.bright { (g.brightness as f32 / raw_max).clamp(0.18, 1.0) } else { 0.55 };
        let norm_speed = if opt.rate { g.speed as f32 / opt.rate_max.max(1.0) } else { 0.3 };
        self.anim_light = (g.r, g.g, g.b, norm_bri, norm_speed);

        // ---- 预览卡片（扁平） ----
        ui.container(
            Style::row()
                .w_fill()
                .rounded(16)
                .bg(pal().card)
                .border(1.0, t.border)
                .p(18)
                .gap(18)
                .items_center(),
        )
        .children(|ui| self.light_preview_body(ui, &opt, &g));

        // ---- 灯效选择 ----
        page_card(ui, |ui| self.light_effect_chips(ui, &rt, now));

        // ---- 参数调节 ----
        page_card(ui, |ui| {
            section_title(ui, &format!("「{}」参数", opt.name), None);
            self.light_params_body(ui, &opt, &g, now);
        });
    }

    /// 灯光预览主体：当前灯效名称、颜色 / 亮度 / 速度摘要与动态预览。
    fn light_preview_body(&mut self, ui: &mut Ui<'_>, opt: &LightOption, g: &LightGroup) {
        let rgb = g.rgb();
        let raw_max = (opt.bright_max * opt.bright_mag).max(1.0);
        ui.column().gap(8).w_fill().children(|ui| {
            ui.row().items_center().gap(10).children(|ui| {
                let _ = ui.container(
                    Style::default().w(12).h(12).rounded(9999).bg(rgb).border(2.0, pal().border_light),
                );
                ui.text(opt.name).text_size(22.0).font_bold().text_color(pal().text);
            });
            let mut meta: Vec<String> = Vec::new();
            if opt.rgb {
                meta.push(format!("#{:02X}{:02X}{:02X}", g.r, g.g, g.b));
            }
            if opt.bright {
                let pct = (g.brightness as f32 / raw_max * 100.0).round().clamp(0.0, 100.0);
                meta.push(format!("亮度 {pct:.0}%"));
            }
            if opt.rate {
                meta.push(format!("速度 {}", g.speed));
            }
            if !meta.is_empty() {
                ui.text(meta.join("  ·  ")).text_size(12.5).text_color(pal().muted).tabular_nums(true);
            }
            pill(ui, light_kind_tag(opt), pal().warning);
        });
        let _ = ui.custom_area(gfx::ANIM_LIGHT_PREVIEW, 250, 86).animated();
    }

    /// 灯效选择芯片。
    fn light_effect_chips(&mut self, ui: &mut Ui<'_>, rt: &DeviceRuntime, now: Instant) {
        ui.flow().w_fill().gap_x(8).gap_y(8).children(|ui| {
            for o in rt.light_options() {
                let selected = rt.light.current == o.index;
                if chip_button(ui, o.name, selected, pal().accent) && !selected {
                    self.choose_light_effect(o.index, now);
                }
            }
        });
    }

    /// 灯光参数主体：颜色（取色器 / 预设 / 自定义 / HEX）、亮度与速度。
    fn light_params_body(
        &mut self,
        ui: &mut Ui<'_>,
        opt: &LightOption,
        g: &LightGroup,
        now: Instant,
    ) {
        let t = ui.theme();
        let raw_max = (opt.bright_max * opt.bright_mag).max(1.0);
        let show_rgb = opt.rgb;
        let show_bright = opt.bright;
        let show_speed = opt.rate;
        if !show_rgb && !show_bright && !show_speed {
            ui.text("该灯效无可调参数").text_size(12.5).text_color(pal().muted);
            return;
        }
        if show_rgb {
            self.picker.sync(g.r, g.g, g.b);
            let cur_rgb = (g.r, g.g, g.b);
            if !self.color_hex_dirty {
                let s = format!("#{:02X}{:02X}{:02X}", cur_rgb.0, cur_rgb.1, cur_rgb.2);
                if self.color_hex_input != s {
                    self.color_hex_input = s;
                }
            }
            let mut new_rgb: Option<(u8, u8, u8)> = None;
            let mut save_custom = false;
            let mut remove_custom: Option<u32> = None;
            let mut apply_hex = false;
            let custom_colors = self.settings.custom_colors.clone();
            ui.row().w_fill().gap(18).items_start().children(|ui| {
                ui.column().w_fill().gap(8).children(|ui| {
                    if controls::sv_square(ui, &mut self.picker, 176.0) {
                        new_rgb = Some(self.picker.current());
                    }
                    if controls::hue_bar(ui, &mut self.picker, 16.0) {
                        new_rgb = Some(self.picker.current());
                    }
                });
                ui.column().w(264).gap(10).children(|ui| {
                    ui.text("预设颜色").text_size(12.0).font_medium().text_color(pal().muted);
                    ui.flow().w_fill().gap_x(8).gap_y(8).children(|ui| {
                        for hex in COLOR_PRESETS {
                            let (pr, pg, pb) = (
                                ((hex >> 16) & 0xFF) as u8,
                                ((hex >> 8) & 0xFF) as u8,
                                (hex & 0xFF) as u8,
                            );
                            let selected = cur_rgb == (pr, pg, pb);
                            if controls::preset_swatch(ui, hex, selected) {
                                self.picker.set_rgb(pr, pg, pb);
                                new_rgb = Some((pr, pg, pb));
                            }
                        }
                    });
                    // ---- 自定义颜色（位于预设颜色下方） ----
                    ui.row().w_fill().items_center().justify_between().children(|ui| {
                        ui.text("自定义颜色").text_size(12.0).font_medium().text_color(pal().muted);
                        if ui.button("保存当前颜色").small().outline().icon(IconName::Save).clicked() {
                            save_custom = true;
                        }
                    });
                    if !custom_colors.is_empty() {
                        ui.flow().w_fill().gap_x(6).gap_y(6).children(|ui| {
                            for &hex in &custom_colors {
                                let (pr, pg, pb) = (
                                    ((hex >> 16) & 0xFF) as u8,
                                    ((hex >> 8) & 0xFF) as u8,
                                    (hex & 0xFF) as u8,
                                );
                                let selected = cur_rgb == (pr, pg, pb);
                                let (clicked, removed) = controls::custom_swatch(ui, hex, selected);
                                if clicked {
                                    self.picker.set_rgb(pr, pg, pb);
                                    new_rgb = Some((pr, pg, pb));
                                }
                                if removed {
                                    remove_custom = Some(hex);
                                }
                            }
                        });
                    }
                    ui.column()
                        .w_fill()
                        .rounded(12)
                        .bg(pal().card_deep)
                        .border(1.0, t.border)
                        .p(12)
                        .gap(8)
                        .children(|ui| {
                            ui.row().w_fill().items_center().gap(10).children(|ui| {
                                let _ = ui.container(
                                    Style::default()
                                        .w(28)
                                        .h(28)
                                        .rounded(9999)
                                        .bg(self.picker.current_color())
                                        .border(2.0, pal().border_light),
                                );
                                ui.text(format!("#{:02X}{:02X}{:02X}", cur_rgb.0, cur_rgb.1, cur_rgb.2))
                                    .text_size(17.0)
                                    .font_semibold()
                                    .text_color(pal().text)
                                    .mono();
                                ui.text(format!("R{} G{} B{}", cur_rgb.0, cur_rgb.1, cur_rgb.2))
                                    .text_size(11.0)
                                    .text_color(pal().muted)
                                    .tabular_nums(true);
                            });
                            ui.row().w_fill().items_center().gap(6).children(|ui| {
                                let resp = ui
                                    .text_input(&mut self.color_hex_input)
                                    .placeholder("#RRGGBB")
                                    .max_length(7)
                                    .w_fill()
                                    .response();
                                if resp.changed() {
                                    self.color_hex_dirty = true;
                                }
                                if resp.submitted() {
                                    apply_hex = true;
                                }
                                if ui.button("应用").small().primary().clicked() {
                                    apply_hex = true;
                                }
                            });
                        });
                });
            });
            if let Some(hex) = remove_custom {
                self.remove_custom_color(hex);
            }
            if save_custom {
                self.save_custom_color(cur_rgb.0, cur_rgb.1, cur_rgb.2);
            }
            if apply_hex {
                match controls::parse_hex_color(&self.color_hex_input) {
                    Some((r, gg, b)) => {
                        self.picker.set_rgb(r, gg, b);
                        new_rgb = Some((r, gg, b));
                        self.color_hex_dirty = false;
                    }
                    None => {
                        self.toast_warning("颜色格式不正确", Some("示例：#FF66C4".into()));
                    }
                }
            }
            if let Some((r, gg, b)) = new_rgb {
                self.color_hex_dirty = false;
                if (r, gg, b) != cur_rgb {
                    self.update_light_group(now, move |grp| {
                        grp.r = r;
                        grp.g = gg;
                        grp.b = b;
                    });
                }
            }
        }

        if show_bright || show_speed {
            ui.grid(260).gap(14).children(|ui| {
                if show_bright {
                    let bmax = opt.bright_max;
                    let level = (g.brightness as f32 / opt.bright_mag.max(0.01)).clamp(opt.bright_min, bmax);
                    ui.column()
                        .w_fill()
                        .rounded(12)
                        .bg(pal().card_deep)
                        .border(1.0, t.border)
                        .p(12)
                        .gap(6)
                        .children(|ui| {
                            ui.row().w_fill().justify_between().items_center().children(|ui| {
                                ui.text("亮度").text_size(13.5).font_semibold().text_color(pal().text);
                                ui.text(format!("{:.0}%", (g.brightness as f32 / raw_max * 100.0).clamp(0.0, 100.0)))
                                    .text_size(12.0)
                                    .text_color(pal().warning)
                                    .tabular_nums(true);
                            });
                            let step = opt.bright_step.max(0.01);
                            let mut level_f = level;
                            if controls::big_slider(ui, &mut level_f, opt.bright_min, bmax, Some(step), controls::SLIDER_MD, pal().warning) {
                                let raw = (level_f * opt.bright_mag).round().clamp(0.0, 255.0) as u8;
                                self.update_light_group(now, move |grp| grp.brightness = raw);
                            }
                        });
                }
                if show_speed {
                    let spd = (g.speed as f32).clamp(opt.rate_min, opt.rate_max);
                    ui.column()
                        .w_fill()
                        .rounded(12)
                        .bg(pal().card_deep)
                        .border(1.0, t.border)
                        .p(12)
                        .gap(6)
                        .children(|ui| {
                            ui.row().w_fill().justify_between().items_center().children(|ui| {
                                ui.text("速度").text_size(13.5).font_semibold().text_color(pal().text);
                                ui.text(format!("{:.0}", spd.round()))
                                    .text_size(12.0)
                                    .text_color(pal().cyan)
                                    .tabular_nums(true);
                            });
                            let mut spd_f = spd;
                            if controls::big_slider(ui, &mut spd_f, opt.rate_min, opt.rate_max, Some(1.0), controls::SLIDER_MD, pal().cyan) {
                                let raw = spd_f.round().clamp(0.0, 10.0) as u8;
                                self.update_light_group(now, move |grp| grp.speed = raw);
                            }
                        });
                }
            });
        }
    }
}

// ---------------- 极简控制页 ----------------

/// 极简控制页的模块：每个模块是一张紧凑卡片，可通过 CPUI 可重排列表拖动排序，
/// 顺序保存在 settings.json 的 `compact_order`。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
enum ControlModule {
    Device,
    Volume,
    Anc,
    Sound,
    Scene,
    Light,
    Rename,
}

impl ControlModule {
    const ALL: [ControlModule; 7] = [
        ControlModule::Device,
        ControlModule::Volume,
        ControlModule::Anc,
        ControlModule::Sound,
        ControlModule::Scene,
        ControlModule::Light,
        ControlModule::Rename,
    ];

    fn id(self) -> &'static str {
        match self {
            ControlModule::Device => "device",
            ControlModule::Volume => "volume",
            ControlModule::Anc => "anc",
            ControlModule::Sound => "sound",
            ControlModule::Scene => "scene",
            ControlModule::Light => "light",
            ControlModule::Rename => "rename",
        }
    }

    fn from_id(s: &str) -> Option<ControlModule> {
        ControlModule::ALL.into_iter().find(|m| m.id() == s)
    }

    fn label(self) -> &'static str {
        match self {
            ControlModule::Device => "设备信息",
            ControlModule::Volume => "音量",
            ControlModule::Anc => "降噪",
            ControlModule::Sound => "音效",
            ControlModule::Scene => "场景",
            ControlModule::Light => "灯光",
            ControlModule::Rename => "蓝牙名称",
        }
    }

    fn icon(self) -> IconName {
        match self {
            ControlModule::Device => IconName::Headphones,
            ControlModule::Volume => IconName::VolumeHigh,
            ControlModule::Anc => IconName::ShieldCheck,
            ControlModule::Sound => IconName::MusicNote,
            ControlModule::Scene => IconName::Zap,
            ControlModule::Light => IconName::Lightbulb,
            ControlModule::Rename => IconName::Bluetooth,
        }
    }

    fn color(self) -> Color {
        match self {
            ControlModule::Device => pal().accent,
            ControlModule::Volume => pal().accent,
            ControlModule::Anc => pal().cyan,
            ControlModule::Sound => pal().accent,
            ControlModule::Scene => pal().violet,
            ControlModule::Light => pal().warning,
            ControlModule::Rename => pal().cyan,
        }
    }
}

/// 通用单选选择器：选项不超过 6 个时使用 CPUI 分段控件常驻显示，
/// 更多选项时使用 CPUI 下拉选择，保持紧凑单行。返回被选中的新值。
fn choice_picker(ui: &mut Ui<'_>, current: i32, options: &[(i32, &str)], label: &str) -> Option<i32> {
    if options.is_empty() {
        return None;
    }
    let mut sel = current;
    let changed = if options.len() <= 6 {
        ui.segmented(&mut sel)
            .small()
            .aria_label(label)
            .children(|group| {
                for &(idx, text) in options {
                    group.item(idx, text);
                }
            })
    } else {
        ui.select(&mut sel, options).small().changed()
    };
    (changed && sel != current).then_some(sel)
}

impl RSTempoHubApp {
    /// 极简控制页：设备全部控制拆分为紧凑的单行卡片，使用 CPUI 可重排列表拖动排序
    /// （拖动时整张卡片内容随光标抬起，松手立即重排并保存）。
    pub(super) fn page_control(&mut self, ui: &mut Ui<'_>, now: Instant) {
        let Some(rt) = self.conn.clone() else { return; };

        ui.column().w_fill().gap(8).children(|ui| {
            // 顶部提示与恢复默认顺序
            ui.row().w_fill().items_center().gap(8).children(|ui| {
                ui.icon(IconName::GripVertical).size(13.0).text_color(pal().muted);
                ui.text("拖动卡片可调整顺序，松手立即生效")
                    .text_size(11.0)
                    .text_color(pal().muted);
                let _ = ui.container(Style::default().w_fill());
                if ui.button("恢复默认顺序").ghost().small().icon(IconName::RotateCcw).clicked() {
                    self.reset_control_order();
                }
            });

            // CPUI 可重排列表：整张卡片即拖动项，拖动中完整显示卡片内容
            let mut order = self.control_order(&rt);
            let moved = ui
                .reorderable(&mut order, |m| *m)
                .gap(8)
                .w_fill()
                .show(|ui, module, _| {
                    let module = *module;
                    self.control_module_card(ui, module, &rt, now);
                });
            if moved.is_some() {
                self.settings.compact_order = order.iter().map(|m| m.id().to_string()).collect();
                self.save_settings();
            }
        });
    }

    /// 某模块在当前设备上是否可用。
    fn module_available(&self, rt: &DeviceRuntime, m: ControlModule) -> bool {
        match m {
            ControlModule::Device => true,
            ControlModule::Volume => rt.caps.as_ref().map(|c| c.volume).unwrap_or(false) || rt.volume_known,
            ControlModule::Anc => self.page_available(Page::Anc),
            ControlModule::Sound => self.page_available(Page::Sound),
            ControlModule::Scene => self.page_available(Page::Scene),
            ControlModule::Light => self.page_available(Page::Light),
            ControlModule::Rename => rt.caps.as_ref().map(|c| c.query_name).unwrap_or(false),
        }
    }

    /// 当前生效的模块顺序：先按保存的顺序，再补齐未记录的可用模块。
    fn control_order(&self, rt: &DeviceRuntime) -> Vec<ControlModule> {
        let mut order: Vec<ControlModule> = Vec::new();
        for id in &self.settings.compact_order {
            if let Some(m) = ControlModule::from_id(id) {
                if self.module_available(rt, m) && !order.contains(&m) {
                    order.push(m);
                }
            }
        }
        for m in ControlModule::ALL {
            if self.module_available(rt, m) && !order.contains(&m) {
                order.push(m);
            }
        }
        order
    }

    /// 恢复默认模块顺序。
    fn reset_control_order(&mut self) {
        if self.settings.compact_order.is_empty() {
            return;
        }
        self.settings.compact_order.clear();
        self.save_settings();
        self.toast_info("已恢复默认顺序", None);
    }

    /// 单个模块卡片：统一为一行布局——拖动手柄 + 图标 + 标题（设备卡片直接用产品名）+ 紧凑内容。
    fn control_module_card(&mut self, ui: &mut Ui<'_>, module: ControlModule, rt: &DeviceRuntime, now: Instant) {
        let t = ui.theme();
        let style = Style::row()
            .w_fill()
            .rounded(14)
            .bg(pal().card)
            .border(1.0, t.border)
            .px(14)
            .py(9)
            .gap(10)
            .items_center();
        ui.container(style).children(|ui| {
            // 拖动手柄（视觉提示；卡片空白处均可按住拖动）
            ui.icon(IconName::GripVertical).size(15.0).text_color(pal().muted.alpha(0.85));
            let color = module.color();
            let icon = module.icon();
            let _ = ui.canvas(28, 28).paint(move |p| gfx::icon_tile(p, icon, color));
            if module != ControlModule::Device {
                ui.container(Style::default().w(58.0)).children(|ui| {
                    ui.text(module.label()).text_size(13.5).font_semibold().text_color(pal().text);
                });
            }
            match module {
                ControlModule::Device => self.compact_device_body(ui, rt),
                ControlModule::Volume => self.compact_volume_body(ui, rt, now),
                ControlModule::Anc => self.compact_anc_body(ui, rt, now),
                ControlModule::Sound => self.compact_sound_body(ui, rt, now),
                ControlModule::Scene => self.compact_scene_body(ui, rt, now),
                ControlModule::Light => self.compact_light_body(ui, rt, now),
                ControlModule::Rename => self.compact_rename_body(ui, rt, now),
            }
        });
    }

    /// 设备信息（精简版）：状态、产品名、自动恢复徽标、固件 / PID、电量与精简波形全部排在一行。
    fn compact_device_body(&mut self, ui: &mut Ui<'_>, rt: &DeviceRuntime) {
        // 状态胶囊
        let (text, color, bg) = if rt.is_demo {
            ("演示", pal().warning, pal().warning.alpha(0.14))
        } else {
            ("已连接", pal().success, pal().success.alpha(0.14))
        };
        ui.row().items_center().gap(5).rounded(9999).bg(bg).px(8).py(2).children(|ui| {
            let _ = ui.container(Style::default().w(6).h(6).rounded(9999).bg(color));
            ui.text(text).text_size(11.0).font_medium().text_color(color);
        });
        // 产品名（过长截断）
        ui.container(Style::default().max_w(168.0).min_w(0.0)).children(|ui| {
            ui.text(rt.product.as_str())
                .text_size(16.0)
                .font_bold()
                .text_color(pal().text)
                .truncate();
        });
        // 自动恢复状态徽标：绿色=开启，红色=关闭
        let auto_on = self.settings.auto_apply;
        let (fg, bg, bd) = if auto_on {
            (pal().success, pal().success.alpha(0.14), pal().success.alpha(0.45))
        } else {
            (pal().danger, pal().danger.alpha(0.14), pal().danger.alpha(0.45))
        };
        ui.container(Style::row().items_center().rounded(9999).bg(bg).border(1.0, bd).px(8).py(3)).children(|ui| {
            ui.text(format!("自动恢复 {}", if auto_on { "已开启" } else { "已关闭" }))
                .text_size(11.0)
                .font_medium()
                .text_color(fg);
        });
        // 其他信息（固件 · PID）放在同一行，空间不足时截断
        let mut meta: Vec<String> = Vec::new();
        if let Some(v) = &rt.version {
            meta.push(format!("固件 {v}"));
        }
        meta.push(format!("PID {}", rt.pid));
        ui.container(Style::default().w_fill().min_w(0.0)).children(|ui| {
            ui.text(meta.join(" · "))
                .text_size(11.0)
                .text_color(pal().muted)
                .tabular_nums(true)
                .truncate();
        });
        // 电量进度环：环内显示电量百分比文字
        if let Some(b) = rt.battery {
            self.anim_battery = b.min(100);
            let _ = ui
                .custom_area(gfx::ANIM_BATTERY_RING, 34, 34)
                .revision(self.anim_battery as u64);
        }
        // 精简波形
        let _ = ui.custom_area(gfx::ANIM_COMPACT_WAVE, 96, 32).animated();
    }

    /// 音量（精简版）：加减按钮、数值与滑动条排在一行。
    fn compact_volume_body(&mut self, ui: &mut Ui<'_>, rt: &DeviceRuntime, now: Instant) {
        let max = rt.volume_max.max(1) as i32;
        let cur = (rt.volume_cur as i32).clamp(0, max);
        let mut vol = cur as f32;
        ui.row().w_fill().items_center().gap(10).children(|ui| {
            if controls::step_button(ui, IconName::Minus, 28.0) {
                self.set_volume(cur - 1, now);
            }
            ui.row().items_baseline().gap(3).children(|ui| {
                ui.text(format!("{cur}"))
                    .text_size(21.0)
                    .font_bold()
                    .text_color(pal().accent)
                    .tabular_nums(true);
                ui.text(format!("/ {max}"))
                    .text_size(11.5)
                    .text_color(pal().muted)
                    .tabular_nums(true);
            });
            if controls::step_button(ui, IconName::Plus, 28.0) {
                self.set_volume(cur + 1, now);
            }
            if controls::big_slider(ui, &mut vol, 0.0, max as f32, Some(1.0), controls::SLIDER_SM, pal().accent) {
                self.set_volume(vol.round() as i32, now);
            }
        });
    }

    /// 降噪（精简版）：模式使用分段控件；环境声模式单独增加一行小滑块。
    fn compact_anc_body(&mut self, ui: &mut Ui<'_>, rt: &DeviceRuntime, now: Instant) {
        let options = catalog::anc_options(rt.anc_type);
        if options.is_empty() {
            let text = if rt.anc_known { "暂不支持该降噪方案" } else { "读取降噪状态…" };
            ui.text(text).text_size(12.0).text_color(pal().muted);
            return;
        }
        let current = if rt.anc_known {
            options.iter().find(|o| o.index == rt.anc_index).map(|o| o.index as i32).unwrap_or(-1)
        } else {
            -1
        };
        let ambient = rt.anc_known && rt.anc_option().map(|o| o.ambient).unwrap_or(false);
        let list: Vec<(i32, &str)> = options.iter().map(|o| (o.index as i32, o.label)).collect();
        if ambient {
            let db = rt.anc_db.clamp(-6, 6) as i32;
            ui.column().w_fill().gap(6).children(|ui| {
                if let Some(idx) = choice_picker(ui, current, &list, "降噪模式") {
                    self.choose_anc(idx as u8, now);
                }
                ui.row().w_fill().items_center().gap(8).children(|ui| {
                    ui.text("环境声").text_size(11.5).text_color(pal().muted);
                    let mut db_f = db as f32;
                    if controls::big_slider(ui, &mut db_f, -6.0, 6.0, Some(1.0), controls::SLIDER_SM, pal().cyan) {
                        self.set_anc_db(db_f.round() as i8, now);
                    }
                    ui.text(format!("{db:+} dB"))
                        .text_size(11.5)
                        .font_medium()
                        .text_color(pal().cyan)
                        .tabular_nums(true);
                });
            });
        } else if let Some(idx) = choice_picker(ui, current, &list, "降噪模式") {
            self.choose_anc(idx as u8, now);
        }
    }

    /// 音效（精简版）：EQ 预设使用分段控件；支持低音时单独增加一行小滑块。
    fn compact_sound_body(&mut self, ui: &mut Ui<'_>, rt: &DeviceRuntime, now: Instant) {
        let options = catalog::eq_options(rt.eq_type());
        let has_bass = rt.caps.as_ref().map(|c| c.bass_adjust).unwrap_or(false) || rt.bass_known;
        if options.is_empty() && !has_bass {
            let text = if rt.caps.is_none() && !rt.caps_timed_out {
                "读取音效配置…"
            } else {
                "暂无可用的音效预设"
            };
            ui.text(text).text_size(12.0).text_color(pal().muted);
            return;
        }
        let current = options
            .iter()
            .find(|o| o.index == rt.eq_index)
            .map(|o| o.index as i32)
            .unwrap_or(-1);
        let list: Vec<(i32, &str)> = options.iter().map(|o| (o.index as i32, o.label)).collect();
        if options.is_empty() {
            self.compact_bass_row(ui, rt, now);
        } else if !has_bass {
            if let Some(idx) = choice_picker(ui, current, &list, "音效模式") {
                self.choose_eq(idx as u8, now);
            }
        } else {
            ui.column().w_fill().gap(6).children(|ui| {
                if let Some(idx) = choice_picker(ui, current, &list, "音效模式") {
                    self.choose_eq(idx as u8, now);
                }
                self.compact_bass_row(ui, rt, now);
            });
        }
    }

    /// 低音小滑块行（极简音效模块）。
    fn compact_bass_row(&mut self, ui: &mut Ui<'_>, rt: &DeviceRuntime, now: Instant) {
        let level = rt.bass_level();
        ui.row().w_fill().items_center().gap(8).children(|ui| {
            ui.text("低音").text_size(11.5).text_color(pal().muted);
            let mut level_f = level as f32;
            if controls::big_slider(ui, &mut level_f, -6.0, 6.0, Some(1.0), controls::SLIDER_SM, pal().danger) {
                self.set_bass(level_f.round() as i32, now);
            }
            ui.text(format!("{level:+} 级"))
                .text_size(11.5)
                .font_medium()
                .text_color(pal().danger)
                .tabular_nums(true);
        });
    }

    /// 场景（精简版）：场景模式使用分段控件。
    fn compact_scene_body(&mut self, ui: &mut Ui<'_>, rt: &DeviceRuntime, now: Instant) {
        if !rt.scene_known || rt.scene_type == 0 {
            ui.text("读取场景模式…").text_size(12.0).text_color(pal().muted);
            return;
        }
        let options = catalog::scene_options(rt.scene_type);
        let current = options
            .iter()
            .find(|o| o.index == rt.scene_index)
            .map(|o| o.index as i32)
            .unwrap_or(-1);
        let list: Vec<(i32, &str)> = options.iter().map(|o| (o.index as i32, o.label)).collect();
        if let Some(idx) = choice_picker(ui, current, &list, "场景模式") {
            self.choose_scene(idx as u8, now);
        }
    }

    /// 灯光（精简版）：小预览 + 灯效选择（CPUI 分段 / 下拉）+ CPUI 原生取色器 + 亮度 / 速度小滑块。
    fn compact_light_body(&mut self, ui: &mut Ui<'_>, rt: &DeviceRuntime, now: Instant) {
        let options = rt.light_options();
        if options.is_empty() {
            let text = if !rt.light.known { "读取灯光配置…" } else { "暂未收录该灯光方案" };
            ui.text(text).text_size(12.0).text_color(pal().muted);
            return;
        }
        let opt = rt.current_light_option().unwrap_or(options[0]);
        let g = rt.light.group_for(&opt);
        let raw_max = (opt.bright_max * opt.bright_mag).max(1.0);
        let norm_bri = if opt.bright { (g.brightness as f32 / raw_max).clamp(0.18, 1.0) } else { 0.55 };
        let norm_speed = if opt.rate { g.speed as f32 / opt.rate_max.max(1.0) } else { 0.3 };
        self.anim_light = (g.r, g.g, g.b, norm_bri, norm_speed);

        let (show_rgb, show_bright, show_speed) = (opt.rgb, opt.bright, opt.rate);

        ui.column().w_fill().gap(8).children(|ui| {
            // 第一排：精简预览 + 灯效选择 + 颜色选择器（CPUI 原生组件，常驻显示）
            ui.row().w_fill().items_center().gap(10).children(|ui| {
                let _ = ui.custom_area(gfx::ANIM_LIGHT_PREVIEW, 96, 32).animated();
                if options.len() > 1 {
                    let list: Vec<(i32, &str)> =
                        options.iter().map(|o| (o.index as i32, o.name)).collect();
                    if let Some(idx) = choice_picker(ui, rt.light.current as i32, &list, "灯效") {
                        self.choose_light_effect(idx as u8, now);
                    }
                } else {
                    ui.text(opt.name).text_size(13.0).font_semibold().text_color(pal().text);
                }
                if show_rgb {
                    let cur = (g.r, g.g, g.b);
                    let mut color = Color {
                        r: cur.0 as f32 / 255.0,
                        g: cur.1 as f32 / 255.0,
                        b: cur.2 as f32 / 255.0,
                        a: 1.0,
                    };
                    // 预设色 + 已保存的自定义颜色，直接出现在取色面板中
                    let mut presets: Vec<Color> = COLOR_PRESETS.iter().map(|&h| Color::hex(h)).collect();
                    for &h in &self.settings.custom_colors {
                        presets.push(Color::hex(h));
                    }
                    if ui.color_picker(&mut color).presets(&presets).changed() {
                        let (r, gg, b) = (
                            (color.r * 255.0).round().clamp(0.0, 255.0) as u8,
                            (color.g * 255.0).round().clamp(0.0, 255.0) as u8,
                            (color.b * 255.0).round().clamp(0.0, 255.0) as u8,
                        );
                        if (r, gg, b) != cur {
                            self.update_light_group(now, move |grp| {
                                grp.r = r;
                                grp.g = gg;
                                grp.b = b;
                            });
                        }
                    }
                    if ui
                        .button("")
                        .ghost()
                        .small()
                        .icon(IconName::Save)
                        .icon_only()
                        .tooltip("保存当前颜色")
                        .clicked()
                    {
                        self.save_custom_color(cur.0, cur.1, cur.2);
                    }
                    // 管理已保存的自定义颜色：点击色块应用，点击 × 删除
                    if !self.settings.custom_colors.is_empty() {
                        let custom_colors = self.settings.custom_colors.clone();
                        let manage = ui
                            .button("")
                            .ghost()
                            .small()
                            .icon(IconName::Palette)
                            .icon_only()
                            .tooltip("管理自定义颜色")
                            .response();
                        let _ = ui.popover(&manage).w(228.0).align(Align::End).children(|ui| {
                            ui.column().w_fill().gap(8).children(|ui| {
                                ui.text(format!("自定义颜色（{}）", custom_colors.len()))
                                    .text_size(12.0)
                                    .font_medium()
                                    .text_color(pal().muted);
                                ui.flow().w_fill().gap_x(8).gap_y(8).children(|ui| {
                                    for &hex in &custom_colors {
                                        let (pr, pg, pb) = (
                                            ((hex >> 16) & 0xFF) as u8,
                                            ((hex >> 8) & 0xFF) as u8,
                                            (hex & 0xFF) as u8,
                                        );
                                        let selected = cur == (pr, pg, pb);
                                        let (clicked, removed) = controls::custom_swatch(ui, hex, selected);
                                        if clicked {
                                            self.update_light_group(now, move |grp| {
                                                grp.r = pr;
                                                grp.g = pg;
                                                grp.b = pb;
                                            });
                                        }
                                        if removed {
                                            self.remove_custom_color(hex);
                                        }
                                    }
                                });
                                ui.text("点击色块应用，点击 × 删除").text_size(10.5).text_color(pal().muted);
                            });
                        });
                    }
                }
            });

            // 第二排：亮度 / 速度小滑块（与降噪、音效的滑块统一放在第二排）
            if !show_bright && !show_speed {
                return;
            }
            ui.row().w_fill().items_center().gap(14).children(|ui| {
                if show_bright {
                    let bmax = opt.bright_max;
                    let level = (g.brightness as f32 / opt.bright_mag.max(0.01)).clamp(opt.bright_min, bmax);
                    let step = opt.bright_step.max(0.01);
                    let pct = (g.brightness as f32 / raw_max * 100.0).clamp(0.0, 100.0);
                    ui.row().w_fill().items_center().gap(6).children(|ui| {
                        ui.text("亮度").text_size(11.5).text_color(pal().muted);
                        let mut level_f = level;
                        if controls::big_slider(ui, &mut level_f, opt.bright_min, bmax, Some(step), controls::SLIDER_SM, pal().warning) {
                            let raw = (level_f * opt.bright_mag).round().clamp(0.0, 255.0) as u8;
                            self.update_light_group(now, move |grp| grp.brightness = raw);
                        }
                        ui.text(format!("{pct:.0}%"))
                            .text_size(11.5)
                            .font_medium()
                            .text_color(pal().warning)
                            .tabular_nums(true);
                    });
                }
                if show_speed {
                    let spd = (g.speed as f32).clamp(opt.rate_min, opt.rate_max);
                    ui.row().w_fill().items_center().gap(6).children(|ui| {
                        ui.text("速度").text_size(11.5).text_color(pal().muted);
                        let mut spd_f = spd;
                        if controls::big_slider(ui, &mut spd_f, opt.rate_min, opt.rate_max, Some(1.0), controls::SLIDER_SM, pal().cyan) {
                            let raw = spd_f.round().clamp(0.0, 10.0) as u8;
                            self.update_light_group(now, move |grp| grp.speed = raw);
                        }
                        ui.text(format!("{:.0}", spd.round()))
                            .text_size(11.5)
                            .font_medium()
                            .text_color(pal().cyan)
                            .tabular_nums(true);
                    });
                }
            });
        });
    }

    /// 蓝牙名称（精简版）：输入框 + 字数计数 + 保存，排在一行。
    fn compact_rename_body(&mut self, ui: &mut Ui<'_>, rt: &DeviceRuntime, now: Instant) {
        let Some(caps) = rt.caps.clone() else { return; };
        let limit = if caps.name_limit > 0 { caps.name_limit as usize } else { 24 };
        if !self.rename_dirty {
            if let Some(cur) = &rt.bt_name {
                if self.rename_input != *cur {
                    self.rename_input = cur.clone();
                }
            }
        }
        let count = self.rename_input.chars().count();
        let mut submit = false;
        ui.row().w_fill().items_center().gap(8).children(|ui| {
            let resp = ui
                .text_input(&mut self.rename_input)
                .placeholder("输入新的设备名称")
                .max_length(limit)
                .w_fill()
                .response();
            if resp.changed() {
                self.rename_dirty = true;
            }
            if resp.submitted() {
                submit = true;
            }
            ui.text(format!("{count}/{limit}"))
                .text_size(11.0)
                .text_color(pal().muted)
                .tabular_nums(true);
            if ui.button("保存").primary().small().icon(IconName::Send).clicked() {
                submit = true;
            }
        });
        if submit {
            self.submit_rename(now);
        }
    }
}

// ---------------- 设置 ----------------

impl RSTempoHubApp {
    pub(super) fn page_settings(&mut self, ui: &mut Ui<'_>, now: Instant) {
        self.settings_standard_body(ui, now);
    }

    /// 标准设置页：按功能分组的卡片布局。
    fn settings_standard_body(&mut self, ui: &mut Ui<'_>, _now: Instant) {
        let t = ui.theme();

        // ---- 外观模式 ----
        page_card(ui, |ui| {
            ui.row().w_fill().gap(12).children(|ui| {
                let options = [
                    (UiTheme::Light, IconName::Sun, "明亮"),
                    (UiTheme::Dark, IconName::Moon, "黑暗"),
                ];
                let mut picked: Option<UiTheme> = None;
                for (mode, icon, label) in options {
                    let selected = self.settings.theme == mode;
                    let accent = if selected { pal().accent } else { pal().muted };
                    let resp = option_card(ui, &t, selected, pal().accent, |ui| {
                        ui.row().w_fill().items_center().gap(12).children(|ui| {
                            let _ = ui.canvas(36, 36).paint(move |p| gfx::icon_tile(p, icon, accent));
                            ui.text(label)
                                .text_size(14.5)
                                .font_semibold()
                                .text_color(if selected { pal().text } else { pal().text_soft });
                            let _ = ui.container(Style::default().w_fill());
                            if selected {
                                ui.icon(IconName::Check).size(15.0).text_color(pal().accent);
                            }
                        });
                    })
                    .1;
                    if resp.hovered() {
                        ui.set_cursor(CursorIcon::Pointer);
                    }
                    if resp.clicked() && !selected {
                        picked = Some(mode);
                    }
                }
                if let Some(mode) = picked {
                    self.set_theme_mode(mode);
                }
            });
        });

        // ---- 启动与恢复 ----
        page_card(ui, |ui| {
            setting_row(ui, IconName::Rocket, pal().accent, "开机自启动", None, |ui| {
                let mut on = self.autostart;
                let label = if on { "已开启" } else { "已关闭" };
                if ui.switch(&mut on, label).changed() {
                    self.change_autostart(on);
                }
            });
            ui.separator();
            setting_row(ui, IconName::RotateCcw, pal().cyan, "连接后自动恢复", None, |ui| {
                let mut on = self.settings.auto_apply;
                let label = if on { "已开启" } else { "已关闭" };
                if ui.switch(&mut on, label).changed() {
                    self.set_auto_apply(on);
                }
            });
            ui.separator();
            setting_row(ui, IconName::Close, pal().violet, "后台运行", None, |ui| {
                let mut on = self.settings.close_to_minimize;
                let label = if on { "已开启" } else { "已关闭" };
                if ui.switch(&mut on, label).changed() {
                    self.set_close_to_minimize(on);
                }
            });
        });

        // ---- 软件更新 ----
        page_card(ui, |ui| {
            ui.row().w_fill().items_center().gap(12).children(|ui| {
                let _ = ui.canvas(36, 36).paint(|p| gfx::icon_tile(p, IconName::Download, pal().accent));
                ui.text("软件更新").text_size(14.5).font_semibold().text_color(pal().text);
                // 版本号放大并用强调色，一眼可见
                ui.container(
                    Style::row()
                        .items_center()
                        .rounded(9999)
                        .bg(pal().accent.alpha(0.12))
                        .border(1.0, pal().accent.alpha(0.35))
                        .px(11)
                        .py(4),
                )
                .children(|ui| {
                    ui.text(format!("v{APP_VERSION}"))
                        .text_size(15.0)
                        .font_semibold()
                        .text_color(pal().accent)
                        .tabular_nums(true);
                });
                let _ = ui.container(Style::default().w_fill());
                if ui
                    .button("检查更新")
                    .outline()
                    .small()
                    .icon(IconName::Refresh)
                    .loading(self.upd.checking)
                    .clicked()
                {
                    self.start_check_update();
                }
            });

            if let Some(status) = &self.upd.status {
                ui.text(status.as_str()).text_size(12.5).text_color(pal().text_soft);
            }
            if let Some(err) = &self.upd.error {
                ui.text(err.as_str()).text_size(12.0).text_color(pal().danger);
            }

            if self.upd.downloading {
                let (done, total) = self.upd.progress.unwrap_or((0, None));
                let text = match total {
                    Some(t) if t > 0 => format!(
                        "{:.1} / {:.1} MB（{:.0}%）",
                        done as f64 / 1_048_576.0,
                        t as f64 / 1_048_576.0,
                        done as f64 / t as f64 * 100.0
                    ),
                    _ => format!("{:.1} MB", done as f64 / 1_048_576.0),
                };
                ui.row().w_fill().items_center().gap(10).children(|ui| {
                    ui.spinner().size(14.0);
                    ui.text(text).text_size(12.0).text_color(pal().muted).tabular_nums(true);
                });
            }

            ui.separator();

            // 下载镜像源（始终可见，不依赖是否已检查到更新）
            setting_row(ui, IconName::Cloud, pal().cyan, "下载镜像源", None, |ui| {
                let opts: Vec<(String, String)> = update::MIRRORS
                    .iter()
                    .map(|(id, name)| (id.to_string(), name.to_string()))
                    .collect();
                let mut mirror = self.settings.update_mirror.clone();
                if !update::MIRRORS.iter().any(|(id, _)| *id == mirror) {
                    mirror = "direct".to_string();
                }
                if ui.select(&mut mirror, &opts).w(190).changed() {
                    self.settings.update_mirror = mirror.clone();
                    self.save_settings();
                }
            });
            if self.settings.update_mirror == "custom" {
                ui.row().w_fill().items_center().gap(10).children(|ui| {
                    let resp = ui
                        .text_input(&mut self.settings.custom_mirror)
                        .placeholder("镜像前缀（如 https://ghfast.top/）或含 {url} 的地址")
                        .w_fill()
                        .response();
                    if resp.changed() || resp.submitted() {
                        self.save_settings();
                    }
                });
            }

            if let Some(info) = self.upd.latest.clone() {
                ui.separator();
                ui.container(
                    Style::column()
                        .w_fill()
                        .rounded(12)
                        .bg(pal().card_deep)
                        .border(1.0, t.border)
                        .p(12)
                        .gap(8),
                )
                .children(|ui| {
                    ui.row().w_fill().items_center().gap(8).children(|ui| {
                        ui.text(format!("发现新版本 {}", info.tag))
                            .text_size(14.0)
                            .font_semibold()
                            .text_color(pal().text);
                        if !info.exe_name.is_empty() {
                            ui.text(info.exe_name.as_str()).text_size(11.0).text_color(pal().muted).mono().truncate();
                        }
                    });
                    let notes = info.notes.trim();
                    if !notes.is_empty() {
                        ui.text(notes).text_size(11.5).text_color(pal().text_soft).line_clamp(8);
                    }
                    ui.row().w_fill().items_center().gap(10).children(|ui| {
                        if ui
                            .button("下载并安装更新")
                            .primary()
                            .small()
                            .icon(IconName::Download)
                            .loading(self.upd.downloading)
                            .clicked()
                        {
                            self.start_download_update();
                        }
                        ui.text("自动替换并重启").text_size(11.0).text_color(pal().muted);
                    });
                });
            }
        });

        // ---- 已保存的设备配置 ----
        page_card(ui, |ui| {
            ui.row().w_fill().items_center().justify_between().children(|ui| {
                ui.text("已保存的设备配置").text_size(14.5).font_semibold().text_color(pal().text);
                pill(ui, &format!("{} 台", self.settings.profiles.len()), pal().accent);
            });
            if self.settings.profiles.is_empty() {
                ui.text("暂无已保存配置").text_size(12.0).text_color(pal().muted);
            } else {
                let entries: Vec<(String, DeviceProfile)> =
                    self.settings.profiles.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
                let mut to_delete: Option<String> = None;
                for (key, p) in entries {
                    let is_current = self.conn.as_ref().map(|r| r.profile_key == key).unwrap_or(false);
                    let title = p
                        .bt_name
                        .clone()
                        .or_else(|| p.display_name.clone())
                        .or_else(|| p.pid.and_then(|pid| catalog::product_name(pid).map(|s| s.to_string())))
                        .unwrap_or_else(|| key.clone());
                    ui.row()
                        .w_fill()
                        .items_center()
                        .gap(10)
                        .rounded(10)
                        .bg(pal().card_deep)
                        .border(1.0, t.border)
                        .px(12)
                        .py(8)
                        .children(|ui| {
                            let _ = ui.canvas(36, 36).paint(|p| gfx::icon_tile(p, IconName::Headphones, pal().accent));
                            ui.column().gap(1).w_fill().children(|ui| {
                                ui.row().items_center().gap(6).children(|ui| {
                                    ui.text(title.as_str())
                                        .text_size(13.5)
                                        .font_semibold()
                                        .text_color(pal().text)
                                        .truncate();
                                    if is_current {
                                        pill(ui, "当前", pal().success);
                                    }
                                });
                                ui.text(format!("{} 项 · {key}", p.saved_count()))
                                    .text_size(10.5)
                                    .text_color(pal().muted)
                                    .mono()
                                    .truncate_middle();
                            });
                            if ui.button("删除").small().ghost().icon(IconName::Trash).clicked() {
                                to_delete = Some(key.clone());
                            }
                        });
                }
                if let Some(k) = to_delete {
                    self.delete_profile(&k);
                }
            }
        });

        // ---- 连接与设备 ----
        page_card(ui, |ui| {
            let mut do_rescan = false;
            let mut do_demo_on = false;
            let mut do_demo_off = false;
            match self.conn.clone() {
                Some(rt) => {
                    let (status, color) = if rt.is_demo {
                        ("演示模式", pal().warning)
                    } else {
                        ("USB 已连接", pal().success)
                    };
                    setting_row(
                        ui,
                        if rt.is_demo { IconName::Sparkle } else { IconName::Usb },
                        color,
                        rt.product.as_str(),
                        Some(status),
                        |ui| {
                            if rt.is_demo {
                                if ui.button("退出演示").outline().small().clicked() {
                                    do_demo_off = true;
                                }
                            } else if ui.button("重新扫描").outline().small().icon(IconName::Refresh).clicked() {
                                do_rescan = true;
                            }
                        },
                    );
                    ui.grid(210).gap(8).children(|ui| {
                        info_tile(ui, "蓝牙名称", rt.bt_name.as_deref().unwrap_or("—"));
                        info_tile(ui, "固件版本", rt.version.as_deref().unwrap_or("—"));
                        info_tile(ui, "MAC 地址", rt.mac.as_deref().unwrap_or("—"));
                        info_tile(ui, "USB 标识", &format!("VID 0x{:04X} · PID {}", rt.vid, rt.pid));
                    });
                }
                None => {
                    setting_row(ui, IconName::Search, pal().muted, "未连接设备", None, |ui| {
                        if ui.button("重新扫描").outline().small().icon(IconName::Refresh).clicked() {
                            do_rescan = true;
                        }
                        if ui.button("演示模式").primary().small().icon(IconName::Sparkle).clicked() {
                            do_demo_on = true;
                        }
                    });
                }
            }
            if do_rescan {
                self.rescan();
            }
            if do_demo_on {
                self.enter_demo();
            }
            if do_demo_off {
                self.exit_demo();
            }
        });

        // ---- 配置与关于 ----
        page_card(ui, |ui| {
            setting_row(ui, IconName::FolderOpen, pal().violet, "配置文件", None, |ui| {
                if ui.button("打开目录").outline().small().icon(IconName::FolderOpen).clicked() {
                    let dir = settings::settings_dir();
                    let _ = std::fs::create_dir_all(&dir);
                    let _ = std::process::Command::new("explorer").arg(&dir).spawn();
                }
            });
            let path_text = settings::settings_path().display().to_string();
            ui.row().w_fill().items_center().gap(8).children(|ui| {
                ui.text(path_text.as_str())
                    .text_size(10.5)
                    .text_color(pal().muted)
                    .mono()
                    .truncate_middle()
                    .w_fill();
                // CPUI 0.5.0：点击复制路径，复制成功后图标短暂变为对勾
                ui.copy_button(path_text.as_str()).small();
            });
            if let Some(err) = &self.settings_error {
                ui.text(format!("保存配置失败：{err}")).text_size(11.5).text_color(pal().danger);
            }
            ui.separator();
            let build_info = format!(
                "RSTempoHub v{APP_VERSION}\n界面框架: CPUI {CPUI_VERSION}\nRust: {RUST_VERSION}\n系统: Windows x64\n开源协议: {LICENSE_NAME}"
            );
            ui.row().w_fill().items_center().gap(12).children(|ui| {
                let _ = ui.canvas(36, 36).paint(|p| gfx::brand_logo(p));
                ui.column().gap(1).w_fill().children(|ui| {
                    ui.text(format!("RSTempoHub v{APP_VERSION}")).text_size(13.5).font_semibold().text_color(pal().text_soft);
                    ui.text(format!("仅用于个人学习与研究，与 EDIFIER 官方无关 · {LICENSE_NAME} 开源"))
                        .text_size(11.0)
                        .text_color(pal().muted);
                });
                ui.copy_button(build_info).small();
            });
            // 框架、工具链与开源协议标签：一眼可见，与 README 的版本记录对应
            ui.row().w_fill().items_center().gap(8).children(|ui| {
                pill(ui, &format!("CPUI {CPUI_VERSION}"), pal().accent);
                pill(ui, &format!("Rust {RUST_VERSION}"), pal().cyan);
                pill(ui, "Windows x64", pal().violet);
                pill(ui, LICENSE_NAME, pal().success);
            });
        });
    }
}
