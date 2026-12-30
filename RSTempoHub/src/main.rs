#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod aes;
mod catalog;
mod demo;
mod hid;
mod light_cfg;
mod protocol;
mod settings;
mod ui;
mod worker;

use cpui::Options;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let startup = args.iter().any(|a| a == "--startup");
    let demo = args.iter().any(|a| a == "--demo");

    // 先读取已保存的外观模式，让窗口创建时就使用正确的主题，避免启动时闪一下。
    let settings = settings::AppSettings::load();
    let mode = settings.theme;
    ui::set_active_theme(mode);

    let options = Options::new("RSTempoHub · EDIFIER 控制中心")
        .size(1120.0, 740.0)
        .min_size(980.0, 660.0)
        .centered()
        .themes(ui::build_theme(settings::UiTheme::Light), ui::build_theme(settings::UiTheme::Dark))
        .appearance(mode.appearance());

    if let Err(e) = cpui::run(options, ui::RSTempoHubApp::new(startup, demo)) {
        eprintln!("RSTempoHub 启动失败: {e}");
    }
}
