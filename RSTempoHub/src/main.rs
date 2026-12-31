#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod aes;
mod catalog;
mod demo;
mod hid;
mod light_cfg;
mod protocol;
mod settings;
mod tray;
mod ui;
mod update;
mod worker;

use cpui::{Bitmap, Options};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let startup = args.iter().any(|a| a == "--startup");
    let demo = args.iter().any(|a| a == "--demo");

    // 清理上一次自动更新遗留的旧程序与临时文件
    update::cleanup_old_version();

    // 先读取已保存的外观模式，让窗口创建时就使用正确的主题，避免启动时闪一下。
    let settings = settings::AppSettings::load();
    let mode = settings.theme;
    ui::set_active_theme(mode);

    let mut options = Options::new(tray::MAIN_WINDOW_TITLE)
        .size(1120.0, 740.0)
        .min_size(980.0, 660.0)
        .centered()
        .themes(ui::build_theme(settings::UiTheme::Light), ui::build_theme(settings::UiTheme::Dark))
        .appearance(mode.appearance());
    // 白底黑色耳机图标（与 exe 图标资源一致）
    if let Ok(icon) = Bitmap::from_png(include_bytes!("../assets/icon.png")) {
        options = options.icon(icon);
    }

    if let Err(e) = cpui::run(options, ui::RSTempoHubApp::new(startup, demo)) {
        eprintln!("RSTempoHub 启动失败: {e}");
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn window_icon_png_loads() {
        let icon = cpui::Bitmap::from_png(include_bytes!("../assets/icon.png"));
        assert!(icon.is_ok(), "window icon png should load: {:?}", icon.err());
        let bmp = icon.unwrap();
        let (w, h) = bmp.size();
        println!("icon size: {w}x{h}");
    }
}
