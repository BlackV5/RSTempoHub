//! 设置持久化（`%APPDATA%\RSTempoHub\settings.json`）与开机自启动（HKCU Run 键）。

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::ptr;

use serde::{Deserialize, Serialize};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::Registry::*;

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN_VALUE: &str = "RSTempoHub";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AncSetting {
    pub anc_type: u8,
    /// 0 起的选项下标
    pub index: u8,
    #[serde(default)]
    pub db: Option<i8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EqSetting {
    pub eq_type: u8,
    pub index: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SceneSetting {
    pub scene_type: u8,
    pub index: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LightSetting {
    pub array_type: u8,
    pub effect: u8,
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub brightness: u8,
    pub speed: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BassSetting {
    /// -6..=6
    pub level: i8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VolumeSetting {
    pub volume: u8,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DeviceProfile {
    /// 本应用内的备注名（不写入设备）
    #[serde(default)]
    pub display_name: Option<String>,
    /// 最近一次读取到的设备蓝牙名称
    #[serde(default)]
    pub bt_name: Option<String>,
    #[serde(default)]
    pub pid: Option<u16>,
    #[serde(default)]
    pub anc: Option<AncSetting>,
    #[serde(default)]
    pub eq: Option<EqSetting>,
    #[serde(default)]
    pub scene: Option<SceneSetting>,
    #[serde(default)]
    pub light: Option<LightSetting>,
    #[serde(default)]
    pub bass: Option<BassSetting>,
    #[serde(default)]
    pub volume: Option<VolumeSetting>,
}

impl DeviceProfile {
    /// 已保存的调节项数量（用于提示文案）。
    pub fn saved_count(&self) -> usize {
        [
            self.anc.is_some(),
            self.eq.is_some(),
            self.scene.is_some(),
            self.light.is_some(),
            self.bass.is_some(),
            self.volume.is_some(),
        ]
        .iter()
        .filter(|x| **x)
        .count()
    }
}

fn default_true() -> bool {
    true
}

/// 界面外观：明亮 / 黑暗模式（保存在 settings.json 的 `theme` 字段）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UiTheme {
    Dark,
    #[default]
    Light,
}

fn default_mirror() -> String {
    "direct".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    /// 界面外观模式（默认明亮；只有用户主动切换过才会沿用保存的值）
    #[serde(default)]
    pub theme: UiTheme,
    /// 用户是否主动选择过外观模式；未选择过时始终使用默认的明亮模式
    #[serde(default)]
    pub theme_chosen: bool,
    /// 点击窗口关闭按钮时隐藏到系统托盘、进入后台继续运行（false 表示直接退出）
    #[serde(default = "default_true")]
    pub close_to_minimize: bool,
    /// 连接设备后自动重新应用上次保存的调节项
    #[serde(default = "default_true")]
    pub auto_apply: bool,
    #[serde(default)]
    pub profiles: BTreeMap<String, DeviceProfile>,
    /// 灯光页保存的自定义颜色（0xRRGGBB），显示在预设颜色下方
    #[serde(default)]
    pub custom_colors: Vec<u32>,
    /// 更新下载源：direct / ghfast / gh-proxy / ghproxy / custom
    #[serde(default = "default_mirror")]
    pub update_mirror: String,
    /// 自定义更新镜像源地址（可包含 {url} 占位符）
    #[serde(default)]
    pub custom_mirror: String,
    /// 极简控制页：把音量、降噪、音效、场景与灯光集中到同一页直接控制（false 为分页标准布局）
    #[serde(default)]
    pub compact_control: bool,
    /// 极简控制页各模块的排列顺序（模块 id 列表，如 ["volume", "anc", "sound", ...]）
    #[serde(default)]
    pub compact_order: Vec<String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        AppSettings {
            theme: UiTheme::Light,
            theme_chosen: false,
            close_to_minimize: true,
            auto_apply: true,
            profiles: BTreeMap::new(),
            custom_colors: Vec::new(),
            update_mirror: default_mirror(),
            custom_mirror: String::new(),
            compact_control: false,
            compact_order: Vec::new(),
        }
    }
}

pub fn settings_dir() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        if !appdata.is_empty() {
            return PathBuf::from(appdata).join("RSTempoHub");
        }
    }
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn settings_path() -> PathBuf {
    settings_dir().join("settings.json")
}

impl AppSettings {
    pub fn load() -> AppSettings {
        let path = settings_path();
        match std::fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str::<AppSettings>(&text).map(|mut s| {
                // 旧版本设置里可能保存着默认的 dark，但用户从未主动选择过外观：仍使用默认明亮模式
                if !s.theme_chosen {
                    s.theme = UiTheme::Light;
                }
                s
            }).unwrap_or_else(|e| {
                eprintln!("[settings] 解析 {} 失败: {e}，使用默认设置", path.display());
                AppSettings::default()
            }),
            Err(_) => AppSettings::default(),
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let dir = settings_dir();
        std::fs::create_dir_all(&dir).map_err(|e| format!("创建配置目录失败: {e}"))?;
        let path = settings_path();
        let text = serde_json::to_string_pretty(self).map_err(|e| format!("序列化设置失败: {e}"))?;
        let tmp = dir.join("settings.json.tmp");
        std::fs::write(&tmp, text.as_bytes()).map_err(|e| format!("写入配置失败: {e}"))?;
        std::fs::rename(&tmp, &path).map_err(|e| format!("保存配置失败: {e}"))?;
        Ok(())
    }
}

// ---------------- 开机自启动（注册表 HKCU\...\Run） ----------------

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// 写入 Run 键的命令行：`"<exe 路径>" --startup`
pub fn autostart_command() -> String {
    let exe = std::env::current_exe()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| "RSTempoHub.exe".to_string());
    format!("\"{exe}\" --startup")
}

fn open_run_key(sam: u32) -> Result<HKEY, u32> {
    unsafe {
        let mut hkey: HKEY = ptr::null_mut();
        let sub = wide(RUN_KEY);
        let status = RegOpenKeyExW(HKEY_CURRENT_USER, sub.as_ptr(), 0, sam, &mut hkey);
        if status == ERROR_SUCCESS {
            Ok(hkey)
        } else {
            Err(status)
        }
    }
}

/// 读取 Run 键中保存的自启动命令行；未设置时返回 `None`。
pub fn autostart_value() -> Option<String> {
    unsafe {
        let hkey = open_run_key(KEY_QUERY_VALUE).ok()?;
        let name = wide(RUN_VALUE);
        let mut ty: REG_VALUE_TYPE = 0;
        let mut buf = [0u16; 1024];
        let mut size = (buf.len() * 2) as u32;
        let status = RegQueryValueExW(
            hkey,
            name.as_ptr(),
            ptr::null(),
            &mut ty,
            buf.as_mut_ptr() as *mut u8,
            &mut size,
        );
        RegCloseKey(hkey);
        if status != ERROR_SUCCESS || ty != REG_SZ {
            return None;
        }
        let len = (size as usize / 2).min(buf.len());
        let mut s = String::from_utf16_lossy(&buf[..len]);
        while s.ends_with('\0') {
            s.pop();
        }
        Some(s)
    }
}

/// 当前是否已开启开机自启动。要求 Run 值指向当前 exe，避免移动目录后的陈旧项误报。
pub fn is_autostart_enabled() -> bool {
    match autostart_value() {
        Some(v) => v == autostart_command(),
        None => false,
    }
}

/// 开启 / 关闭开机自启动。开启时参数 `true` 会写入当前 exe 的 `--startup` 命令行。
pub fn set_autostart(enabled: bool) -> Result<(), String> {
    unsafe {
        if enabled {
            let hkey = open_run_key(KEY_SET_VALUE).map_err(|e| format!("打开注册表失败 (错误码 {e})"))?;
            let name = wide(RUN_VALUE);
            let cmd = autostart_command();
            let data = wide(&cmd);
            let bytes = (data.len() * 2) as u32;
            // 去掉末尾 NUL 的宽字符长度 + 结尾 NUL；wide() 已包含结尾 NUL。
            let status = RegSetValueExW(
                hkey,
                name.as_ptr(),
                0,
                REG_SZ,
                data.as_ptr() as *const u8,
                bytes,
            );
            RegCloseKey(hkey);
            if status != ERROR_SUCCESS {
                return Err(format!("写入注册表失败 (错误码 {status})"));
            }
            Ok(())
        } else {
            let hkey = open_run_key(KEY_SET_VALUE).map_err(|e| format!("打开注册表失败 (错误码 {e})"))?;
            let name = wide(RUN_VALUE);
            let status = RegDeleteValueW(hkey, name.as_ptr());
            RegCloseKey(hkey);
            if status == ERROR_SUCCESS || status == ERROR_FILE_NOT_FOUND {
                Ok(())
            } else {
                Err(format!("删除注册表值失败 (错误码 {status})"))
            }
        }
    }
}
