//! 各功能页面的绘制：概览 / 降噪 / 音效 / 场景 / 灯光 / 设置。

use std::time::Instant;

use cpui::{Align, Color, CursorIcon, IconName, Sizing, Style, Theme, Ui};

use super::gfx;
use super::*;
use crate::catalog;
use crate::light_cfg::LightOption;

// ---------------- 通用小部件 ----------------

fn page_card<'a>(ui: &mut Ui<'a>, f: impl FnOnce(&mut Ui<'a>)) {
    let t = ui.theme();
    ui.column()
        .w_fill()
        .rounded(16)
        .bg(pal().card)
        .border(1.0, t.border)
        .p(20)
        .gap(14)
        .children(f);
}

fn section_title<'a>(ui: &mut Ui<'a>, title: &str, desc: Option<&str>) {
    ui.column().gap(3).w_fill().children(|ui| {
        ui.text(title).text_size(16.0).font_semibold().text_color(pal().text);
        if let Some(d) = desc {
            ui.text(d).text_size(12.5).text_color(pal().muted);
        }
    });
}

fn pill(ui: &mut Ui<'_>, text: &str, color: Color) {
    ui.container(Style::row().items_center().rounded(9999).bg(color.alpha(0.15)).px(9).py(3)).children(|ui| {
        ui.text(text).text_size(11.0).font_medium().text_color(color);
    });
}

fn loading_card(ui: &mut Ui<'_>, text: &str) {
    let t = ui.theme();
    ui.container(
        Style::row()
            .w_fill()
            .rounded(16)
            .bg(pal().card)
            .border(1.0, t.border)
            .p(28)
            .gap(12)
            .items_center()
            .justify_center(),
    )
    .children(|ui| {
        ui.spinner().size(18.0);
        ui.text(text).text_size(13.5).text_color(pal().muted);
    });
}

fn centered_note(ui: &mut Ui<'_>, icon: IconName, color: Color, title: &str, desc: &str) {
    let t = ui.theme();
    ui.container(
        Style::column()
            .w_fill()
            .rounded(16)
            .bg(pal().card)
            .border(1.0, t.border)
            .p(26)
            .gap(10)
            .items_center(),
    )
    .children(|ui| {
        let _ = ui.canvas(48, 48).paint(move |p| gfx::icon_tile(p, icon, color));
        ui.text(title).text_size(17.0).font_semibold().text_color(pal().text);
        ui.container(Style::default().max_w(540.0)).children(|ui| {
            ui.text(desc).text_size(13.0).text_color(pal().muted).text_align(Align::Center);
        });
    });
}

fn setting_row<'a>(
    ui: &mut Ui<'a>,
    icon: IconName,
    color: Color,
    title: &str,
    desc: &str,
    right: impl FnOnce(&mut Ui<'a>),
) {
    ui.row().w_fill().items_center().gap(14).children(|ui| {
        let _ = ui.canvas(40, 40).paint(move |p| gfx::icon_tile(p, icon, color));
        ui.column().gap(3).w_fill().children(|ui| {
            ui.text(title).text_size(15.0).font_semibold().text_color(pal().text);
            ui.text(desc).text_size(12.5).text_color(pal().muted);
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
        .rounded(14)
        .p(16)
        .gap(10)
        .bg(if selected { accent.alpha(0.13) } else { pal().card })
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
        .rounded(12)
        .bg(pal().card_deep)
        .border(1.0, t.border)
        .px(14)
        .py(10)
        .gap(3)
        .children(|ui| {
            ui.text(label).text_size(11.5).text_color(pal().muted);
            ui.text(value).text_size(13.0).font_medium().text_color(pal().text).truncate();
        });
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
        let tsec = ui.elapsed().as_secs_f32();

        let hero = pal().hero;
        ui.container(
            Style::column()
                .w_fill()
                .rounded(20)
                .p(26)
                .gap(16)
                .bg_gradient(linear_gradient(hero, 125.0))
                .border(1.0, hero.border),
        )
        .children(|ui| {
            ui.row().w_fill().gap(20).items_center().justify_between().children(|ui| {
                ui.column().gap(10).w_fill().children(|ui| {
                    ui.row().items_center().gap(10).children(|ui| {
                        let (text, color, bg) = if rt.is_demo {
                            ("演示模式", pal().warning, pal().warning.alpha(0.14))
                        } else {
                            ("已连接", pal().success, pal().success.alpha(0.14))
                        };
                        ui.row().items_center().gap(6).rounded(9999).bg(bg).px(10).py(4).children(|ui| {
                            let _ = ui.container(Style::default().w(7).h(7).rounded(9999).bg(color));
                            ui.text(text).text_size(12.0).font_medium().text_color(color);
                        });
                        ui.text(format!("USB · VID 0x{:04X} · PID {}", rt.vid, rt.pid))
                            .text_size(11.5)
                            .text_color(pal().muted)
                            .mono();
                    });
                    ui.text(rt.product.as_str()).text_size(30.0).font_bold().text_color(pal().text);
                    let mut meta: Vec<String> = Vec::new();
                    if let Some(n) = &rt.bt_name {
                        meta.push(format!("蓝牙名称：{n}"));
                    }
                    if let Some(v) = &rt.version {
                        meta.push(format!("固件版本：{v}"));
                    }
                    if meta.is_empty() {
                        meta.push("正在读取设备信息…".to_string());
                    }
                    ui.text(meta.join("   ·   ")).text_size(13.0).text_color(pal().text_soft);

                    if let Some(b) = rt.battery {
                        ui.row().w_fill().gap(24).items_center().mt(6).children(|ui| {
                            ui.column().w(180).gap(7).children(|ui| {
                                ui.row().w_fill().justify_between().items_center().children(|ui| {
                                    let bar_color = if b > 50 {
                                        pal().success
                                    } else if b > 20 {
                                        pal().warning
                                    } else {
                                        pal().danger
                                    };
                                    ui.row().items_center().gap(6).children(|ui| {
                                        ui.icon(IconName::Battery).size(15.0).text_color(bar_color);
                                        ui.text("电量").text_size(12.0).text_color(pal().muted);
                                    });
                                    ui.text(format!("{b}%")).text_size(17.0).font_semibold().text_color(pal().text).tabular_nums(true);
                                });
                                let _ = ui.canvas(Sizing::FILL, 8).paint(move |p| {
                                    let (w, h) = p.size();
                                    let bar_color = if b > 50 {
                                        pal().success
                                    } else if b > 20 {
                                        pal().warning
                                    } else {
                                        pal().danger
                                    };
                                    p.rounded(cpui::Rect::new(0.0, 0.0, w, h), h / 2.0, pal().track);
                                    let fw = (w * (b as f32 / 100.0)).clamp(0.0, w);
                                    if fw > 1.0 {
                                        p.rounded(cpui::Rect::new(0.0, 0.0, fw, h), h / 2.0, bar_color);
                                    }
                                });
                            });
                        });
                    }
                });
                let _ = ui.canvas(270, 136).paint(move |p| gfx::equalizer(p, tsec));
            });
        });

        // ---- 音量：独立的大号控制卡片 ----
        if rt.caps.as_ref().map(|c| c.volume).unwrap_or(false) || rt.volume_known {
            let max = rt.volume_max.max(1) as i32;
            let cur = (rt.volume_cur as i32).clamp(0, max);
            page_card(ui, |ui| {
                ui.row().w_fill().items_center().gap(16).children(|ui| {
                    let icon = if cur == 0 { IconName::VolumeOff } else { IconName::VolumeHigh };
                    let _ = ui.canvas(52, 52).paint(move |p| gfx::icon_tile(p, icon, pal().accent));
                    ui.column().gap(3).w_fill().children(|ui| {
                        ui.text("音量").text_size(18.0).font_semibold().text_color(pal().text);
                        ui.text("拖动滑块或点击两侧按钮调节，自动保存并同步")
                            .text_size(12.5)
                            .text_color(pal().muted);
                    });
                    if controls::step_button(ui, IconName::Minus, 46.0) {
                        self.set_volume(cur - 1, now);
                    }
                    ui.row().items_baseline().gap(5).children(|ui| {
                        ui.text(format!("{cur}"))
                            .text_size(42.0)
                            .font_bold()
                            .text_color(pal().accent)
                            .tabular_nums(true);
                        ui.text(format!("/ {max}"))
                            .text_size(14.0)
                            .text_color(pal().muted)
                            .tabular_nums(true);
                    });
                    if controls::step_button(ui, IconName::Plus, 46.0) {
                        self.set_volume(cur + 1, now);
                    }
                });
                let mut vol = cur as f32;
                if controls::big_slider(ui, &mut vol, 0.0, max as f32, Some(1.0), controls::SLIDER_LG, pal().accent) {
                    self.set_volume(vol.round() as i32, now);
                }
                ui.row().w_fill().justify_between().children(|ui| {
                    ui.text("0 · 静音").text_size(11.5).text_color(pal().muted);
                    ui.text(format!("{max} · 最大")).text_size(11.5).text_color(pal().muted).tabular_nums(true);
                });
            });
        }

        // ---- 当前设置速览 ----
        let mut cards: Vec<(Page, IconName, Color, &'static str, String, String, Option<Color>)> = Vec::new();
        if self.page_available(Page::Anc) {
            if let Some(o) = rt.anc_option() {
                let sub = if o.ambient {
                    format!("环境声 {:+} dB", rt.anc_db)
                } else {
                    o.desc.to_string()
                };
                cards.push((Page::Anc, IconName::ShieldCheck, pal().cyan, "降噪", o.label.to_string(), sub, None));
            } else {
                cards.push((
                    Page::Anc,
                    IconName::ShieldCheck,
                    pal().cyan,
                    "降噪",
                    "读取中…".into(),
                    "正在读取…".into(),
                    None,
                ));
            }
        }
        if self.page_available(Page::Sound) {
            match rt.eq_option() {
                Some(o) => cards.push((
                    Page::Sound,
                    IconName::MusicNote,
                    pal().accent,
                    "音效",
                    o.label.to_string(),
                    catalog::eq_desc(o.label).to_string(),
                    None,
                )),
                None => cards.push((
                    Page::Sound,
                    IconName::MusicNote,
                    pal().accent,
                    "音效",
                    "读取中…".into(),
                    "正在读取…".into(),
                    None,
                )),
            }
        }
        if self.page_available(Page::Scene) {
            if let Some(o) = rt.scene_option() {
                cards.push((
                    Page::Scene,
                    scene_icon(o.label),
                    pal().violet,
                    "场景",
                    o.label.to_string(),
                    o.desc.to_string(),
                    None,
                ));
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
                if parts.is_empty() {
                    parts.push("该灯效无需额外参数".into());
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
                cards.push((
                    Page::Light,
                    IconName::Lightbulb,
                    pal().warning,
                    "灯光",
                    "读取中…".into(),
                    "正在读取…".into(),
                    Some(pal().border_light),
                ));
            }
        }
        if rt.caps.as_ref().map(|c| c.bass_adjust).unwrap_or(false) || rt.bass_known {
            let lvl = rt.bass_level();
            cards.push((
                Page::Sound,
                IconName::Flame,
                pal().danger,
                "低音",
                format!("{lvl:+} 级"),
                "增强或减弱低频量感".into(),
                None,
            ));
        }

        if cards.is_empty() {
            loading_card(ui, "正在读取设备能力与当前状态…");
        } else {
            ui.grid(220).gap(14).children(|ui| {
                for (target, icon, color, title, value, sub, swatch) in cards {
                    let resp = ui
                        .container(
                            Style::column()
                                .w_fill()
                                .rounded(14)
                                .bg(pal().card)
                                .border(1.0, t.border)
                                .p(16)
                                .gap(8),
                        )
                        .hover(move |s| s.bg(pal().hover).border(1.0, pal().border_light))
                        .children_with_response(|ui| {
                            ui.row().w_fill().items_center().justify_between().children(|ui| {
                                // icon_tile 需要 color 为 Color，闭包内再取一次
                                let _ = ui.canvas(36, 36).paint(move |p| gfx::icon_tile(p, icon, color));
                                match swatch {
                                    Some(c) => {
                                        let _ = ui.container(
                                            Style::default()
                                                .w(12)
                                                .h(12)
                                                .rounded(9999)
                                                .bg(c)
                                                .border(2.0, pal().border_light),
                                        );
                                    }
                                    None => {
                                        ui.icon(IconName::ChevronRight).size(16.0).text_color(pal().muted);
                                    }
                                }
                            });
                            ui.column().gap(2).w_fill().children(|ui| {
                                ui.text(title).text_size(12.0).text_color(pal().muted);
                                ui.text(value.as_str()).text_size(17.0).font_semibold().text_color(pal().text).truncate();
                                ui.text(sub.as_str()).text_size(11.5).text_color(pal().muted).line_clamp(2);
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

        // ---- 自动恢复开关 ----
        let profile = self.settings.profiles.get(&rt.profile_key).cloned();
        let count = profile.as_ref().map(|p| p.saved_count()).unwrap_or(0);
        let desc = if count > 0 {
            format!("已保存 {count} 项，每次连接（含开机自启动）自动下发")
        } else {
            "调节任意选项自动保存，连接后自动恢复".to_string()
        };
        ui.container(
            Style::row()
                .w_fill()
                .rounded(16)
                .bg(pal().card)
                .border(1.0, t.border)
                .p(18)
                .gap(14)
                .items_center(),
        )
        .children(|ui| {
            let _ = ui.canvas(40, 40).paint(|p| gfx::icon_tile(p, IconName::RotateCcw, pal().success));
            ui.column().gap(3).w_fill().children(|ui| {
                ui.text("启动时自动恢复上次调节").text_size(15.0).font_semibold().text_color(pal().text);
                ui.text(desc.as_str()).text_size(12.5).text_color(pal().muted);
            });
            let mut auto = self.settings.auto_apply;
            let label = if auto { "已开启" } else { "已关闭" };
            if ui.switch(&mut auto, label).changed() {
                self.set_auto_apply(auto);
            }
        });
    }

    fn overview_disconnected(&mut self, ui: &mut Ui<'_>) {
        let t = ui.theme();
        let tsec = ui.elapsed().as_secs_f32();
        let orb = pal().orb;

        ui.container(
            Style::column()
                .w_fill()
                .rounded(22)
                .p(34)
                .gap(8)
                .items_center()
                .bg_gradient(linear_gradient(orb, 150.0))
                .border(1.0, orb.border),
        )
        .children(|ui| {
            let _ = ui.canvas(136, 136).paint(move |p| gfx::hero_orb(p, tsec));
            ui.text("连接你的 EDIFIER 设备").text_size(26.0).font_bold().text_color(pal().text).mt(6);
            ui.container(Style::default().max_w(580.0).mt(2.0)).children(|ui| {
                ui.text("使用 USB 数据线连接耳机或音箱，应用会自动识别并接管。\n没有实体设备？可先进入演示模式体验。")
                    .text_size(13.5)
                    .text_color(pal().muted)
                    .text_align(Align::Center)
                    .line_height(22.0);
            });
            ui.row().gap(12).mt(16).items_center().children(|ui| {
                if ui.button("重新扫描").primary().large().icon(IconName::Refresh).clicked() {
                    self.rescan();
                }
                if ui.button("进入演示模式").outline().large().icon(IconName::Sparkle).clicked() {
                    self.enter_demo();
                }
            });
            let mut hints: Vec<String> = Vec::new();
            if self.autostart {
                hints.push("开机自启动已开启".to_string());
            }
            let n = self.settings.profiles.len();
            if n > 0 {
                hints.push(format!("已保存 {n} 台设备的偏好设置"));
                if self.settings.auto_apply {
                    hints.push("连接后自动恢复上次调节".to_string());
                }
            }
            if !hints.is_empty() {
                ui.text(hints.join("  ·  ")).text_size(12.0).text_color(pal().success).mt(8);
            }
        });

        ui.grid(240).gap(14).children(|ui| {
            let steps = [
                (IconName::Usb, "1 · 连接设备", "使用支持数据传输的 USB 线连接"),
                (IconName::Sparkle, "2 · 自动识别", "读取设备能力，仅显示支持的功能"),
                (IconName::RotateCcw, "3 · 自动恢复", "调节自动保存，重连或开机时恢复"),
            ];
            for (icon, title, desc) in steps {
                ui.column()
                    .w_fill()
                    .rounded(16)
                    .bg(pal().card)
                    .border(1.0, t.border)
                    .p(18)
                    .gap(8)
                    .children(|ui| {
                        let _ = ui.canvas(36, 36).paint(move |p| gfx::icon_tile(p, icon, pal().accent));
                        ui.text(title).text_size(15.0).font_semibold().text_color(pal().text);
                        ui.text(desc).text_size(12.5).text_color(pal().muted);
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
            loading_card(ui, "正在读取设备能力…");
            return;
        }
        let options = catalog::anc_options(rt.anc_type);
        if !rt.anc_known && options.is_empty() {
            loading_card(ui, "正在读取设备降噪状态…");
            return;
        }
        if options.is_empty() {
            centered_note(
                ui,
                IconName::ShieldCheck,
                pal().accent,
                "当前降噪方案暂未收录",
                &format!("设备返回的降噪类型为 {}，本应用尚未内置该类型的选项。", rt.anc_type),
            );
            return;
        }

        let cur = rt.anc_option();
        let hero = pal().anc_hero;
        ui.container(
            Style::row()
                .w_fill()
                .rounded(18)
                .p(22)
                .gap(16)
                .items_center()
                .bg_gradient(linear_gradient(hero, 120.0))
                .border(1.0, hero.border),
        )
        .children(|ui| {
            let _ = ui.canvas(54, 54).paint(|p| gfx::icon_tile(p, IconName::ShieldCheck, pal().cyan));
            ui.column().gap(3).w_fill().children(|ui| {
                ui.text("当前降噪模式").text_size(12.0).text_color(pal().muted);
                ui.text(cur.map(|o| o.label).unwrap_or("未知模式")).text_size(24.0).font_bold().text_color(pal().text);
                ui.text(match cur {
                    Some(o) if o.ambient => "保留周围声音，可在下方调节级别",
                    Some(o) => o.desc,
                    None => "请在下方重新选择模式",
                })
                .text_size(13.0)
                .text_color(pal().text_soft);
            });
            if let Some(o) = cur {
                pill(ui, if o.ambient { "环境声" } else { "主动降噪" }, if o.ambient { pal().success } else { pal().cyan });
            }
        });

        ui.grid(250).gap(14).children(|ui| {
            for opt in options {
                let selected = rt.anc_known && rt.anc_index == opt.index;
                let resp = option_card(ui, &t, selected, pal().cyan, |ui| {
                    ui.row().w_fill().gap(12).items_start().children(|ui| {
                        let _ = ui.canvas(22, 22).paint(move |p| gfx::radio(p, selected, pal().cyan));
                        ui.column().gap(3).w_fill().children(|ui| {
                            ui.row().w_fill().items_center().justify_between().children(|ui| {
                                ui.text(opt.label)
                                    .text_size(15.5)
                                    .font_semibold()
                                    .text_color(if selected { pal().text } else { pal().text_soft });
                                if opt.ambient {
                                    pill(ui, "可调级别", pal().success);
                                }
                                if selected {
                                    ui.icon(IconName::Check).size(15.0).text_color(pal().cyan);
                                }
                            });
                            ui.text(opt.desc).text_size(12.0).text_color(pal().muted);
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
                        ui.column().gap(3).children(|ui| {
                            ui.text("环境声级别").text_size(15.5).font_semibold().text_color(pal().text);
                            ui.text("正值更通透，负值更轻柔").text_size(12.5).text_color(pal().muted);
                        });
                        ui.container(Style::default().rounded(9999).bg(pal().cyan.alpha(0.16)).px(12).py(5)).children(|ui| {
                            ui.text(format!("{db:+} dB"))
                                .text_size(14.0)
                                .font_semibold()
                                .text_color(pal().cyan)
                                .tabular_nums(true);
                        });
                    });
                    let mut db_f = db as f32;
                    if controls::big_slider(ui, &mut db_f, -6.0, 6.0, Some(1.0), controls::SLIDER_MD, pal().cyan) {
                        self.set_anc_db(db_f.round() as i8, now);
                    }
                    ui.row().w_fill().justify_between().children(|ui| {
                        ui.text("-6 dB · 更安静").text_size(11.5).text_color(pal().muted);
                        ui.text("0 dB").text_size(11.5).text_color(pal().muted);
                        ui.text("+6 dB · 更通透").text_size(11.5).text_color(pal().muted);
                    });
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
                loading_card(ui, "正在读取设备音效配置…");
            } else {
                centered_note(
                    ui,
                    IconName::MusicNote,
                    pal().accent,
                    "暂无可用的音效预设",
                    &format!("设备报告的均衡器类型为 {eq_type}，本应用尚未内置该类型的预设列表。"),
                );
            }
        } else {
            let current = options.iter().find(|o| o.index == rt.eq_index).copied();
            let hero = pal().sound_hero;
            ui.container(
                Style::row()
                    .w_fill()
                    .rounded(18)
                    .p(22)
                    .gap(16)
                    .items_center()
                    .bg_gradient(linear_gradient(hero, 120.0))
                    .border(1.0, hero.border),
            )
            .children(|ui| {
                let _ = ui.canvas(54, 54).paint(|p| gfx::icon_tile(p, IconName::MusicNote, pal().accent));
                ui.column().gap(3).w_fill().children(|ui| {
                    ui.text("当前音效模式").text_size(12.0).text_color(pal().muted);
                    ui.text(current.map(|o| o.label).unwrap_or("未知模式")).text_size(24.0).font_bold().text_color(pal().text);
                    ui.text(
                        current
                            .map(|o| catalog::eq_desc(o.label))
                            .filter(|s| !s.is_empty())
                            .unwrap_or("请在下方选择音效模式"),
                    )
                    .text_size(13.0)
                    .text_color(pal().text_soft);
                });
                pill(ui, &format!("EQ 类型 0x{eq_type:02X}"), pal().accent);
            });

            ui.grid(240).gap(14).children(|ui| {
                for (i, opt) in options.iter().enumerate() {
                    let selected = rt.eq_index == opt.index;
                    let accent = palette_color(i);
                    let resp = option_card(ui, &t, selected, accent, |ui| {
                        ui.column().w_fill().gap(9).children(|ui| {
                            ui.row().w_fill().items_center().justify_between().children(|ui| {
                                let _ = ui.canvas(38, 38).paint(move |p| gfx::icon_tile(p, IconName::MusicNote, accent));
                                if selected {
                                    ui.container(
                                        Style::row()
                                            .items_center()
                                            .gap(4)
                                            .rounded(9999)
                                            .bg(accent.alpha(0.18))
                                            .px(8)
                                            .py(3),
                                    )
                                    .children(|ui| {
                                        ui.icon(IconName::Check).size(12.0).text_color(accent);
                                        ui.text("使用中").text_size(11.0).font_medium().text_color(accent);
                                    });
                                }
                            });
                            ui.text(opt.label).text_size(17.0).font_semibold().text_color(pal().text);
                            let desc = catalog::eq_desc(opt.label);
                            ui.text(if desc.is_empty() { "内置预设" } else { desc })
                                .text_size(12.5)
                                .text_color(pal().muted)
                                .line_clamp(2);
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
                ui.row().w_fill().justify_between().items_center().gap(14).children(|ui| {
                    ui.row().items_center().gap(12).children(|ui| {
                        let _ = ui.canvas(40, 40).paint(|p| gfx::icon_tile(p, IconName::Flame, pal().danger));
                        ui.column().gap(2).children(|ui| {
                            ui.text("低音调节").text_size(15.5).font_semibold().text_color(pal().text);
                            ui.text("增强或减弱低频量感").text_size(12.5).text_color(pal().muted);
                        });
                    });
                    ui.container(Style::default().rounded(9999).bg(pal().danger.alpha(0.16)).px(12).py(5)).children(|ui| {
                        ui.text(format!("{level:+} 级"))
                            .text_size(14.0)
                            .font_semibold()
                            .text_color(pal().danger)
                            .tabular_nums(true);
                    });
                });
                let mut level_f = level as f32;
                if controls::big_slider(ui, &mut level_f, -6.0, 6.0, Some(1.0), controls::SLIDER_MD, pal().danger) {
                    self.set_bass(level_f.round() as i32, now);
                }
                ui.row().w_fill().justify_between().children(|ui| {
                    ui.text("-6 · 更柔和").text_size(11.5).text_color(pal().muted);
                    ui.text("0 · 默认").text_size(11.5).text_color(pal().muted);
                    ui.text("+6 · 更澎湃").text_size(11.5).text_color(pal().muted);
                });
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
            loading_card(ui, "正在读取场景模式…");
            return;
        }
        let options = catalog::scene_options(rt.scene_type);
        let cur = rt.scene_option();
        let hero = pal().scene_hero;

        ui.container(
            Style::row()
                .w_fill()
                .rounded(18)
                .p(22)
                .gap(16)
                .items_center()
                .bg_gradient(linear_gradient(hero, 120.0))
                .border(1.0, hero.border),
        )
        .children(|ui| {
            let icon = cur.map(|o| scene_icon(o.label)).unwrap_or(IconName::Sparkle);
            let _ = ui.canvas(54, 54).paint(move |p| gfx::icon_tile(p, icon, pal().violet));
            ui.column().gap(3).w_fill().children(|ui| {
                ui.text("当前场景模式").text_size(12.0).text_color(pal().muted);
                ui.text(cur.map(|o| o.label).unwrap_or("未知模式")).text_size(24.0).font_bold().text_color(pal().text);
                ui.text(cur.map(|o| o.desc).unwrap_or("请在下方选择场景模式"))
                    .text_size(13.0)
                    .text_color(pal().text_soft);
            });
            pill(ui, "场景联动", pal().violet);
        });

        ui.grid(250).gap(14).children(|ui| {
            for (i, opt) in options.iter().enumerate() {
                let selected = rt.scene_index == opt.index;
                let accent = palette_color(i + 2);
                let icon = scene_icon(opt.label);
                let resp = option_card(ui, &t, selected, accent, |ui| {
                    ui.column().w_fill().gap(9).children(|ui| {
                        ui.row().w_fill().items_center().justify_between().children(|ui| {
                            let _ = ui.canvas(40, 40).paint(move |p| gfx::icon_tile(p, icon, accent));
                            if selected {
                                ui.container(
                                    Style::row()
                                        .items_center()
                                        .gap(4)
                                        .rounded(9999)
                                        .bg(accent.alpha(0.18))
                                        .px(8)
                                        .py(3),
                                )
                                .children(|ui| {
                                    ui.icon(IconName::Check).size(12.0).text_color(accent);
                                    ui.text("当前模式").text_size(11.0).font_medium().text_color(accent);
                                });
                            }
                        });
                        ui.text(opt.label).text_size(17.0).font_semibold().text_color(pal().text);
                        ui.text(opt.desc).text_size(12.5).text_color(pal().muted).line_clamp(2);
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
        let t = ui.theme();
        let options = rt.light_options();
        if options.is_empty() {
            if !rt.light.known && !rt.caps_timed_out {
                loading_card(ui, "正在读取灯光配置…");
            } else if !rt.light.known {
                loading_card(ui, "正在读取灯光配置…");
            } else {
                centered_note(
                    ui,
                    IconName::Lightbulb,
                    pal().warning,
                    "当前灯光方案暂未收录",
                    &format!("设备返回的灯效数组为 {}，本应用尚未内置该方案的灯效列表。", rt.light.array_type),
                );
            }
            return;
        }
        let opt = rt.current_light_option().unwrap_or(options[0]);
        let g = rt.light.group_for(&opt);
        let rgb = g.rgb();
        let tsec = ui.elapsed().as_secs_f32();
        let raw_max = (opt.bright_max * opt.bright_mag).max(1.0);
        let norm_bri = if opt.bright { (g.brightness as f32 / raw_max).clamp(0.18, 1.0) } else { 0.55 };
        let norm_speed = if opt.rate { g.speed as f32 / opt.rate_max.max(1.0) } else { 0.3 };

        // ---- 预览卡片 ----
        let hero = pal().light_hero;
        ui.container(
            Style::row()
                .w_fill()
                .rounded(20)
                .p(24)
                .gap(18)
                .items_center()
                .bg_gradient(linear_gradient(hero, 120.0))
                .border(1.0, hero.border),
        )
        .children(|ui| {
            ui.column().gap(8).w_fill().children(|ui| {
                ui.row().items_center().gap(8).children(|ui| {
                    ui.text("当前灯效").text_size(12.0).text_color(pal().muted);
                    pill(ui, light_kind_tag(&opt), pal().warning);
                });
                ui.row().items_center().gap(10).children(|ui| {
                    let _ = ui.container(
                        Style::default()
                            .w(14)
                            .h(14)
                            .rounded(9999)
                            .bg(rgb)
                            .border(2.0, pal().border_light),
                    );
                    ui.text(opt.name).text_size(24.0).font_bold().text_color(pal().text);
                });
                let mut meta: Vec<String> = Vec::new();
                if opt.rgb {
                    meta.push(format!("颜色 #{:02X}{:02X}{:02X}", g.r, g.g, g.b));
                }
                if opt.bright {
                    let pct = (g.brightness as f32 / raw_max * 100.0).round().clamp(0.0, 100.0);
                    meta.push(format!("亮度 {pct:.0}%"));
                }
                if opt.rate {
                    meta.push(format!("速度 {}", g.speed));
                }
                if meta.is_empty() {
                    meta.push("该灯效无需额外参数".into());
                }
                ui.text(meta.join("  ·  ")).text_size(13.0).text_color(pal().text_soft);
            });
            let (r, gg, b) = (g.r, g.g, g.b);
            let _ = ui.canvas(272, 100).paint(move |p| gfx::light_preview(p, tsec, r, gg, b, norm_bri, norm_speed));
        });

        // ---- 灯效选择 ----
        page_card(ui, |ui| {
            section_title(ui, "选择灯效", Some("点击即可切换并保存"));
            ui.flow().w_fill().gap_x(10).gap_y(10).children(|ui| {
                for o in options {
                    let selected = rt.light.current == o.index;
                    let bg = if selected { pal().accent.alpha(0.20) } else { pal().muted_bg };
                    let border = if selected { pal().accent } else { t.border };
                    let resp = ui
                        .container(
                            Style::row()
                                .items_center()
                                .gap(6)
                                .rounded(9999)
                                .bg(bg)
                                .border(1.0, border)
                                .px(14)
                                .py(7),
                        )
                        .hover(move |s| if selected { s } else { s.bg(pal().hover2).border(1.0, pal().border_light) })
                        .children_with_response(|ui| {
                            if selected {
                                ui.icon(IconName::Check).size(13.0).text_color(pal().accent);
                            }
                            ui.text(o.name)
                                .text_size(13.5)
                                .text_color(if selected { pal().text } else { pal().text_soft })
                                .when(selected, |e| e.font_semibold());
                        })
                        .1;
                    if resp.hovered() {
                        ui.set_cursor(CursorIcon::Pointer);
                    }
                    if resp.clicked() && !selected {
                        self.choose_light_effect(o.index, now);
                    }
                }
            });
        });

        // ---- 参数调节 ----
        let show_rgb = opt.rgb;
        let show_bright = opt.bright;
        let show_speed = opt.rate;
        page_card(ui, |ui| {
            section_title(ui, &format!("「{}」参数", opt.name), Some("拖动滑块调节，松开后自动同步"));
            if !show_rgb && !show_bright && !show_speed {
                ui.text("该灯效没有可调节的参数。").text_size(13.0).text_color(pal().muted);
                return;
            }
            if show_rgb {
                // 常驻调色面板：饱和度/明度方块 + 色相条 + 预设色 + 当前颜色读数
                // 与当前分组颜色同步（保留拖到纯黑/纯白时的色相）
                self.picker.sync(g.r, g.g, g.b);
                let cur_rgb = (g.r, g.g, g.b);
                let mut new_rgb: Option<(u8, u8, u8)> = None;
                ui.row().w_fill().gap(20).items_start().children(|ui| {
                    ui.column().w_fill().gap(10).children(|ui| {
                        if controls::sv_square(ui, &mut self.picker, 196.0) {
                            new_rgb = Some(self.picker.current());
                        }
                        ui.column().gap(2).children(|ui| {
                            ui.text("色相").text_size(12.0).font_medium().text_color(pal().muted);
                            if controls::hue_bar(ui, &mut self.picker, 18.0) {
                                new_rgb = Some(self.picker.current());
                            }
                        });
                    });
                    ui.column().w(268).gap(12).children(|ui| {
                        ui.text("预设颜色").text_size(12.5).font_medium().text_color(pal().muted);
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
                        ui.column()
                            .w_fill()
                            .rounded(12)
                            .bg(pal().card_deep)
                            .border(1.0, t.border)
                            .p(14)
                            .gap(8)
                            .children(|ui| {
                                ui.row().w_fill().items_center().gap(10).children(|ui| {
                                    let _ = ui.container(
                                        Style::default()
                                            .w(30)
                                            .h(30)
                                            .rounded(9999)
                                            .bg(self.picker.current_color())
                                            .border(2.0, pal().border_light),
                                    );
                                    ui.text(format!("#{:02X}{:02X}{:02X}", cur_rgb.0, cur_rgb.1, cur_rgb.2))
                                        .text_size(18.0)
                                        .font_semibold()
                                        .text_color(pal().text)
                                        .mono();
                                });
                                ui.text(format!("R {}   G {}   B {}", cur_rgb.0, cur_rgb.1, cur_rgb.2))
                                    .text_size(12.0)
                                    .text_color(pal().muted)
                                    .tabular_nums(true);
                                ui.text("拖动方块与色相条实时预览，停止后自动同步到设备")
                                    .text_size(11.5)
                                    .text_color(pal().muted);
                            });
                    });
                });
                if let Some((r, gg, b)) = new_rgb {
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
                ui.grid(260).gap(18).children(|ui| {
                    if show_bright {
                        let bmax = opt.bright_max;
                        let raw_max_i = raw_max.round() as i32;
                        let level = (g.brightness as f32 / opt.bright_mag.max(0.01)).clamp(opt.bright_min, bmax);
                        ui.column().w_fill().rounded(12).bg(pal().card_deep).border(1.0, t.border).p(14).gap(8).children(|ui| {
                            ui.row().w_fill().justify_between().items_center().children(|ui| {
                                ui.text("亮度").text_size(14.0).font_semibold().text_color(pal().text);
                                ui.text(format!("{} / {}", g.brightness.min(100), raw_max_i))
                                    .text_size(12.5)
                                    .text_color(pal().warning)
                                    .tabular_nums(true);
                            });
                            let step = opt.bright_step.max(0.01);
                            let mut level_f = level;
                            if controls::big_slider(ui, &mut level_f, opt.bright_min, bmax, Some(step), controls::SLIDER_MD, pal().warning) {
                                let raw = (level_f * opt.bright_mag).round().clamp(0.0, 255.0) as u8;
                                self.update_light_group(now, move |grp| grp.brightness = raw);
                            }
                            ui.row().w_fill().justify_between().children(|ui| {
                                ui.text(format!("{:.0}", opt.bright_min * opt.bright_mag)).text_size(11.5).text_color(pal().muted);
                                ui.text(format!("{:.0}", bmax * opt.bright_mag)).text_size(11.5).text_color(pal().muted);
                            });
                        });
                    }
                    if show_speed {
                        let spd = (g.speed as f32).clamp(opt.rate_min, opt.rate_max);
                        ui.column().w_fill().rounded(12).bg(pal().card_deep).border(1.0, t.border).p(14).gap(8).children(|ui| {
                            ui.row().w_fill().justify_between().items_center().children(|ui| {
                                ui.text("速度").text_size(14.0).font_semibold().text_color(pal().text);
                                ui.text(format!("{:.0} / {:.0}", spd.round(), opt.rate_max))
                                    .text_size(12.5)
                                    .text_color(pal().cyan)
                                    .tabular_nums(true);
                            });
                            let mut spd_f = spd;
                            if controls::big_slider(ui, &mut spd_f, opt.rate_min, opt.rate_max, Some(1.0), controls::SLIDER_MD, pal().cyan) {
                                let raw = spd_f.round().clamp(0.0, 10.0) as u8;
                                self.update_light_group(now, move |grp| grp.speed = raw);
                            }
                            ui.row().w_fill().justify_between().children(|ui| {
                                ui.text(format!("{:.0}", opt.rate_min)).text_size(11.5).text_color(pal().muted);
                                ui.text(format!("{:.0}", opt.rate_max)).text_size(11.5).text_color(pal().muted);
                            });
                        });
                    }
                });
            }
        });
    }
}

// ---------------- 设置 ----------------

impl RSTempoHubApp {
    pub(super) fn page_settings(&mut self, ui: &mut Ui<'_>, now: Instant) {
        let t = ui.theme();

        // ---- 外观模式（明亮 / 黑暗） ----
        page_card(ui, |ui| {
            section_title(ui, "外观模式", Some("选择明亮或黑暗界面，设置会自动保存"));
            ui.row().w_fill().gap(14).children(|ui| {
                let options = [
                    (UiTheme::Light, IconName::Sun, "明亮模式", "浅色背景，适合白天与明亮环境"),
                    (UiTheme::Dark, IconName::Moon, "黑暗模式", "深色背景，夜间使用更柔和"),
                ];
                let mut picked: Option<UiTheme> = None;
                for (mode, icon, label, desc) in options {
                    let selected = self.settings.theme == mode;
                    let accent = if selected { pal().accent } else { pal().muted };
                    let resp = option_card(ui, &t, selected, pal().accent, |ui| {
                        ui.row().w_fill().items_center().gap(12).children(|ui| {
                            let _ = ui.canvas(40, 40).paint(move |p| gfx::icon_tile(p, icon, accent));
                            ui.column().gap(3).w_fill().children(|ui| {
                                ui.row().items_center().gap(8).children(|ui| {
                                    ui.text(label)
                                        .text_size(15.5)
                                        .font_semibold()
                                        .text_color(if selected { pal().text } else { pal().text_soft });
                                    if selected {
                                        pill(ui, "使用中", pal().accent);
                                    }
                                });
                                ui.text(desc).text_size(12.5).text_color(pal().muted);
                            });
                            if selected {
                                ui.icon(IconName::Check).size(16.0).text_color(pal().accent);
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
            section_title(ui, "启动与恢复", Some("开机自动启动，连接后恢复上次调节"));

            setting_row(
                ui,
                IconName::Rocket,
                pal().accent,
                "开机自启动",
                "登录 Windows 后自动启动并恢复上次调节",
                |ui| {
                    let mut on = self.autostart;
                    let label = if on { "已开启" } else { "已关闭" };
                    if ui.switch(&mut on, label).changed() {
                        self.change_autostart(on);
                    }
                },
            );
            ui.separator();
            setting_row(
                ui,
                IconName::RotateCcw,
                pal().cyan,
                "连接后自动应用上次保存的调节",
                "每次连接成功后自动下发已保存的调节项",
                |ui| {
                    let mut on = self.settings.auto_apply;
                    let label = if on { "已开启" } else { "已关闭" };
                    if ui.switch(&mut on, label).changed() {
                        self.set_auto_apply(on);
                    }
                },
            );
            ui.text(format!("启动命令：{}", settings::autostart_command()))
                .text_size(11.0)
                .text_color(pal().muted.alpha(0.85))
                .mono();
        });

        // ---- 设备名称 ----
        if let Some(rt) = self.conn.clone() {
            if let Some(caps) = rt.caps.clone() {
                if caps.query_name {
                    let limit = if caps.name_limit > 0 { caps.name_limit as usize } else { 24 };
                    if !self.rename_dirty {
                        if let Some(cur) = &rt.bt_name {
                            if self.rename_input != *cur {
                                self.rename_input = cur.clone();
                            }
                        }
                    }
                    let count = self.rename_input.chars().count();
                    let current_name = rt.bt_name.clone().unwrap_or_else(|| "未知".to_string());
                    let mut submit = false;
                    page_card(ui, |ui| {
                        ui.row().w_fill().items_center().gap(12).children(|ui| {
                            let _ = ui.canvas(40, 40).paint(|p| gfx::icon_tile(p, IconName::Bluetooth, pal().cyan));
                            ui.column().gap(2).children(|ui| {
                                ui.text("设备蓝牙名称").text_size(15.5).font_semibold().text_color(pal().text);
                                ui.text(format!("修改设备蓝牙名称，最多 {limit} 个字符"))
                                    .text_size(12.5)
                                    .text_color(pal().muted);
                            });
                        });
                        ui.row().w_fill().items_center().gap(10).children(|ui| {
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
                            if ui.button("保存名称").primary().icon(IconName::Send).clicked() {
                                submit = true;
                            }
                        });
                        ui.row().w_fill().justify_between().children(|ui| {
                            ui.text(format!("当前设备名称：{current_name}"))
                                .text_size(11.5)
                                .text_color(pal().muted);
                            ui.text(format!("{count} / {limit}"))
                                .text_size(11.5)
                                .text_color(pal().muted)
                                .tabular_nums(true);
                        });
                    });
                    if submit {
                        self.submit_rename(now);
                    }
                }
            }
        }

        // ---- 已保存的设备配置 ----
        page_card(ui, |ui| {
            ui.row().w_fill().justify_between().items_center().gap(12).children(|ui| {
                ui.column().gap(3).w_fill().children(|ui| {
                    ui.text("已保存的设备配置").text_size(16.0).font_semibold().text_color(pal().text);
                    ui.text("调整任意选项后自动保存；删除后该设备不再自动恢复")
                        .text_size(12.5)
                        .text_color(pal().muted);
                });
                pill(ui, &format!("{} 台设备", self.settings.profiles.len()), pal().accent);
            });

            if self.settings.profiles.is_empty() {
                ui.container(
                    Style::column()
                        .w_fill()
                        .rounded(12)
                        .bg(pal().card_deep)
                        .border(1.0, t.border)
                        .p(18)
                        .gap(5)
                        .items_center(),
                )
                .children(|ui| {
                    ui.icon(IconName::Info).size(20.0).text_color(pal().muted);
                    ui.text("暂无已保存的设备配置").text_size(13.5).font_medium().text_color(pal().text_soft);
                    ui.text("调整降噪、音效、灯光等任意选项后会自动保存")
                        .text_size(12.0)
                        .text_color(pal().muted);
                });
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
                    let pid_label = p.pid.map(|pid| format!(" · PID {pid}")).unwrap_or_default();
                    ui.row()
                        .w_fill()
                        .items_center()
                        .gap(12)
                        .rounded(12)
                        .bg(pal().card_deep)
                        .border(1.0, t.border)
                        .px(14)
                        .py(10)
                        .children(|ui| {
                            let _ = ui.canvas(34, 34).paint(|p| gfx::icon_tile(p, IconName::Headphones, pal().accent));
                            ui.column().gap(2).w_fill().children(|ui| {
                                ui.row().items_center().gap(8).children(|ui| {
                                    ui.text(title.as_str())
                                        .text_size(14.0)
                                        .font_semibold()
                                        .text_color(pal().text)
                                        .truncate();
                                    if is_current {
                                        pill(ui, "当前设备", pal().success);
                                    }
                                });
                                ui.text(format!("{key} · 已保存 {} 项{pid_label}", p.saved_count()))
                                    .text_size(11.5)
                                    .text_color(pal().muted)
                                    .mono();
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
            section_title(ui, "连接与设备", Some("当前连接方式与设备信息"));
            let mut do_rescan = false;
            let mut do_demo_on = false;
            let mut do_demo_off = false;
            match self.conn.clone() {
                Some(rt) => {
                    let (status, color) = if rt.is_demo {
                        ("演示模式（模拟 Halo Space）", pal().warning)
                    } else {
                        ("已通过 USB 连接", pal().success)
                    };
                    let desc = format!("{status} · 路径 {}", rt.path);
                    setting_row(
                        ui,
                        if rt.is_demo { IconName::Sparkle } else { IconName::Usb },
                        color,
                        rt.product.as_str(),
                        &desc,
                        |ui| {
                            if rt.is_demo {
                                if ui.button("退出演示模式").outline().small().clicked() {
                                    do_demo_off = true;
                                }
                            } else if ui.button("重新扫描").outline().small().icon(IconName::Refresh).clicked() {
                                do_rescan = true;
                            }
                        },
                    );
                    ui.grid(220).gap(10).children(|ui| {
                        info_tile(ui, "设备型号", rt.product.as_str());
                        info_tile(ui, "蓝牙名称", rt.bt_name.as_deref().unwrap_or("—"));
                        info_tile(ui, "固件版本", rt.version.as_deref().unwrap_or("—"));
                        info_tile(ui, "MAC 地址", rt.mac.as_deref().unwrap_or("—"));
                        info_tile(ui, "USB 标识", &format!("VID 0x{:04X} · PID {}", rt.vid, rt.pid));
                        let key_text = if rt.profile_key.is_empty() { "解析中…" } else { rt.profile_key.as_str() };
                        info_tile(ui, "配置键", key_text);
                    });
                }
                None => {
                    setting_row(
                        ui,
                        IconName::Search,
                        pal().muted,
                        "未连接设备",
                        "正在搜索 USB 设备，或先进入演示模式",
                        |ui| {
                            if ui.button("重新扫描").outline().small().icon(IconName::Refresh).clicked() {
                                do_rescan = true;
                            }
                            if ui.button("进入演示模式").primary().small().icon(IconName::Sparkle).clicked() {
                                do_demo_on = true;
                            }
                        },
                    );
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

        // ---- 数据与关于 ----
        page_card(ui, |ui| {
            setting_row(
                ui,
                IconName::FolderOpen,
                pal().violet,
                "配置文件与数据",
                &format!("全部保存在本机：{}", settings::settings_path().display()),
                |ui| {
                    if ui.button("打开配置目录").outline().small().icon(IconName::FolderOpen).clicked() {
                        let dir = settings::settings_dir();
                        let _ = std::fs::create_dir_all(&dir);
                        let _ = std::process::Command::new("explorer").arg(&dir).spawn();
                    }
                },
            );
            if let Some(err) = &self.settings_error {
                ui.text(format!("最近一次保存配置失败：{err}")).text_size(12.0).text_color(pal().danger);
            }
            ui.separator();
            ui.row().w_fill().justify_between().items_center().gap(12).children(|ui| {
                ui.column().gap(2).w_fill().children(|ui| {
                    ui.text(format!("RSTempoHub · Rust + CPUI 重制版 v{APP_VERSION}"))
                        .text_size(13.5)
                        .font_semibold()
                        .text_color(pal().text_soft);
                    ui.text("基于原版 TempoHub v1.3.5 协议分析独立重写 · 本地直连、无需登录")
                        .text_size(11.5)
                        .text_color(pal().muted);
                });
                pill(ui, "本地运行 · 无云端依赖", pal().success);
            });
        });
    }
}
