//! 灯光灯效配置（从原版 product_support_ec_config.py 的 get_light_effect_by_device_index 提取）。
//! 索引对应 0x6A 查询返回的 light_array_index，条目 index 为灯效编号。

#[derive(Debug, Clone, Copy)]
pub struct LightOption {
    pub index: u8,
    pub name: &'static str,
    pub rgb: bool,
    pub rate: bool,
    pub bright: bool,
    pub rate_min: f32,
    pub rate_max: f32,
    pub bright_min: f32,
    pub bright_max: f32,
    pub bright_mag: f32,
    pub bright_step: f32,
}

/// 根据 0x6A 返回的灯效数组索引取灯效列表。
pub fn light_options(array_type: u8, pid: u16) -> &'static [LightOption] {
    if pid == 41287 {
        return LIGHT_HALO_PIXEL_BAR_AI;
    }
    match array_type {
        37 => LIGHT_EA_25,
        3 => LIGHT_EA_03,
        6 => LIGHT_EA_06,
        7 => LIGHT_EA_07,
        8 => LIGHT_EA_08,
        9 => LIGHT_EA_09,
        12 => LIGHT_EA_0C,
        13 => LIGHT_EA_0D,
        16 => LIGHT_EA_10,
        18 => LIGHT_EA_12,
        19 => LIGHT_EA_13,
        22 => LIGHT_EA_16,
        23 => LIGHT_EA_17,
        26 => LIGHT_EA_1A,
        30 => LIGHT_EA_1E,
        32 => LIGHT_EA_20,
        _ => &[],
    }
}
pub const LIGHT_HALO_PIXEL_BAR_AI: &[LightOption] = &[
    LightOption { index: 1, name: "氛围呼吸", rgb: true, rate: true, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 10.0, bright_max: 100.0, bright_mag: 1.0, bright_step: 10.0 },
    LightOption { index: 2, name: "幻彩潮汐", rgb: false, rate: true, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 10.0, bright_max: 100.0, bright_mag: 1.0, bright_step: 10.0 },
    LightOption { index: 3, name: "纯色静光", rgb: true, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 10.0, bright_max: 100.0, bright_mag: 1.0, bright_step: 10.0 },
    LightOption { index: 4, name: "炫彩涟漪", rgb: false, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 10.0, bright_max: 100.0, bright_mag: 1.0, bright_step: 10.0 },
    LightOption { index: 5, name: "流光逐影", rgb: false, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 10.0, bright_max: 100.0, bright_mag: 1.0, bright_step: 10.0 },
    LightOption { index: 6, name: "动态光影", rgb: false, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 10.0, bright_max: 100.0, bright_mag: 1.0, bright_step: 10.0 },
];
pub const LIGHT_EA_25: &[LightOption] = &[
    LightOption { index: 3, name: "流光溢彩", rgb: false, rate: true, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
];
pub const LIGHT_EA_03: &[LightOption] = &[
    LightOption { index: 1, name: "动感流星", rgb: true, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 2, name: "呼吸律动", rgb: true, rate: true, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 3, name: "流光溢彩", rgb: false, rate: true, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 4, name: "幻彩潮汐", rgb: false, rate: true, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 5, name: "情绪律动", rgb: true, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 6, name: "纯色静光", rgb: true, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 7, name: "扩展模式", rgb: false, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
];
pub const LIGHT_EA_06: &[LightOption] = &[
    LightOption { index: 1, name: "流光溢彩", rgb: false, rate: true, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 1.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 2, name: "音乐律动", rgb: false, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 1.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 3, name: "纯色静光", rgb: true, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 1.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 4, name: "幻彩潮汐", rgb: false, rate: true, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 1.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 5, name: "能量堆叠", rgb: true, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 1.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 6, name: "颜色渐变", rgb: false, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 1.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
];
pub const LIGHT_EA_07: &[LightOption] = &[
    LightOption { index: 1, name: "纯色静光", rgb: true, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 2, name: "深渊律动", rgb: true, rate: true, bright: false, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 3, name: "幻彩潮汐", rgb: false, rate: true, bright: false, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 4, name: "灯效关", rgb: false, rate: false, bright: false, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
];
pub const LIGHT_EA_08: &[LightOption] = &[
    LightOption { index: 1, name: "纯色静光", rgb: true, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 1.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 2, name: "幻彩潮汐", rgb: false, rate: true, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 1.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 3, name: "氛围呼吸", rgb: true, rate: true, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 1.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 4, name: "声光律动", rgb: true, rate: false, bright: false, rate_min: 1.0, rate_max: 10.0, bright_min: 1.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 5, name: "炫彩涟漪", rgb: false, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 1.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 6, name: "纯光回旋", rgb: true, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 1.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 7, name: "辉光渐展", rgb: true, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 1.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
];
pub const LIGHT_EA_09: &[LightOption] = &[
    LightOption { index: 1, name: "流光溢彩", rgb: false, rate: true, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 1.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 2, name: "幻彩律动", rgb: false, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 1.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 3, name: "纯色静光", rgb: true, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 1.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 4, name: "幻彩潮汐", rgb: false, rate: true, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 1.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 5, name: "能量堆叠", rgb: true, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 1.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 6, name: "颜色渐变", rgb: false, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 1.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
];
pub const LIGHT_EA_0C: &[LightOption] = &[
    LightOption { index: 1, name: "纯色静光", rgb: true, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 1.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 2, name: "幻彩潮汐", rgb: false, rate: true, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 1.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 3, name: "声光律动", rgb: false, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 1.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 4, name: "能量堆叠", rgb: true, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 1.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 5, name: "流光溢彩", rgb: false, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 1.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 6, name: "氛围呼吸", rgb: true, rate: true, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 1.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 7, name: "炫彩涟漪", rgb: false, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 1.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 8, name: "双星汇聚", rgb: false, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 1.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 9, name: "流光逐影", rgb: false, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 1.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 10, name: "动态光影", rgb: false, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 1.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
];
pub const LIGHT_EA_0D: &[LightOption] = &[
    LightOption { index: 1, name: "幻彩潮汐", rgb: false, rate: true, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 2, name: "纯色静光", rgb: true, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 3, name: "流光逐影", rgb: false, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 4, name: "扇叶回旋", rgb: true, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 5, name: "深渊律动", rgb: true, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 6, name: "能量堆叠", rgb: true, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 7, name: "双星汇聚", rgb: false, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 8, name: "磁场律动", rgb: true, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 9, name: "悬浮律动", rgb: true, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 10, name: "纯色呼吸", rgb: true, rate: true, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 11, name: "流光溢彩", rgb: false, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 12, name: "颜色渐变", rgb: false, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
];
pub const LIGHT_EA_10: &[LightOption] = &[
    LightOption { index: 1, name: "幻变流云", rgb: false, rate: true, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 2, name: "海妖之声 · 冷", rgb: true, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 3, name: "海妖之声 · 暖", rgb: true, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 4, name: "海妖之声 · 净", rgb: true, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 5, name: "巨人气息", rgb: true, rate: true, bright: false, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 6, name: "雅典纯光 · 冷", rgb: true, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 7, name: "雅典纯光 · 暖", rgb: true, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 8, name: "雅典纯光 · 净", rgb: true, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 9, name: "能量回收 · 红", rgb: true, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 10, name: "能量回收 · 蓝", rgb: true, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 11, name: "能量回收 · 绿", rgb: true, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 12, name: "浮光掠影", rgb: false, rate: true, bright: false, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 12, name: "无限轮回", rgb: true, rate: true, bright: false, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
];
pub const LIGHT_EA_12: &[LightOption] = &[
    LightOption { index: 1, name: "氛围呼吸", rgb: true, rate: true, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 1.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 2, name: "流光溢彩", rgb: false, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 1.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 3, name: "纯色静光", rgb: true, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 1.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 4, name: "颜色渐变", rgb: false, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 1.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 5, name: "情绪律动", rgb: true, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 1.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 6, name: "幻彩潮汐", rgb: false, rate: true, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 1.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 7, name: "动感流星", rgb: true, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 1.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
];
pub const LIGHT_EA_13: &[LightOption] = &[
    LightOption { index: 1, name: "氛围呼吸", rgb: true, rate: true, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 2, name: "幻彩潮汐", rgb: false, rate: true, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 3, name: "纯色静光", rgb: true, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 4, name: "炫彩涟漪", rgb: false, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 5, name: "流光逐影", rgb: false, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 6, name: "动态光影", rgb: false, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
];
pub const LIGHT_EA_20: &[LightOption] = &[
    LightOption { index: 1, name: "氛围呼吸", rgb: true, rate: true, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 10.0, bright_max: 100.0, bright_mag: 1.0, bright_step: 10.0 },
    LightOption { index: 2, name: "幻彩潮汐", rgb: false, rate: true, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 10.0, bright_max: 100.0, bright_mag: 1.0, bright_step: 10.0 },
    LightOption { index: 3, name: "纯色静光", rgb: true, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 10.0, bright_max: 100.0, bright_mag: 1.0, bright_step: 10.0 },
    LightOption { index: 4, name: "炫彩涟漪", rgb: false, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 10.0, bright_max: 100.0, bright_mag: 1.0, bright_step: 10.0 },
    LightOption { index: 5, name: "流光逐影", rgb: false, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 10.0, bright_max: 100.0, bright_mag: 1.0, bright_step: 10.0 },
    LightOption { index: 6, name: "动态光影", rgb: false, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 10.0, bright_max: 100.0, bright_mag: 1.0, bright_step: 10.0 },
];
pub const LIGHT_EA_16: &[LightOption] = &[
    LightOption { index: 1, name: "流光溢彩", rgb: false, rate: true, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 1.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 2, name: "海妖之声", rgb: true, rate: false, bright: false, rate_min: 1.0, rate_max: 10.0, bright_min: 1.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 3, name: "浮光掠影", rgb: false, rate: true, bright: false, rate_min: 1.0, rate_max: 10.0, bright_min: 1.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 4, name: "雅典纯光", rgb: true, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 1.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 5, name: "浪光摇曳", rgb: true, rate: false, bright: false, rate_min: 1.0, rate_max: 10.0, bright_min: 1.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 6, name: "巨人气息", rgb: true, rate: true, bright: false, rate_min: 1.0, rate_max: 10.0, bright_min: 1.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
];
pub const LIGHT_EA_17: &[LightOption] = &[
    LightOption { index: 1, name: "纯色静光", rgb: true, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 2, name: "雾面光影", rgb: false, rate: true, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 3, name: "纯色呼吸", rgb: true, rate: true, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 4, name: "声波同步", rgb: false, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 5, name: "星际巡航", rgb: false, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 6, name: "赛博幻影", rgb: false, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 7, name: "颜色渐变", rgb: false, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 8, name: "扇影流光", rgb: true, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 0.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
];
pub const LIGHT_EA_1A: &[LightOption] = &[
    LightOption { index: 1, name: "纯色静光", rgb: true, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 1.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 2, name: "幻彩潮汐", rgb: false, rate: true, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 1.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 3, name: "氛围呼吸", rgb: true, rate: true, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 1.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 4, name: "声光律动", rgb: true, rate: false, bright: false, rate_min: 1.0, rate_max: 10.0, bright_min: 1.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 5, name: "炫彩涟漪", rgb: false, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 1.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 6, name: "辉光渐展", rgb: true, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 1.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
    LightOption { index: 7, name: "双星汇聚", rgb: false, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 1.0, bright_max: 10.0, bright_mag: 10.0, bright_step: 1.0 },
];
pub const LIGHT_EA_1E: &[LightOption] = &[
    LightOption { index: 1, name: "蓝影浮光", rgb: true, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 10.0, bright_max: 100.0, bright_mag: 1.0, bright_step: 10.0 },
    LightOption { index: 2, name: "动态光影", rgb: false, rate: true, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 10.0, bright_max: 100.0, bright_mag: 1.0, bright_step: 10.0 },
    LightOption { index: 3, name: "彩浪横移", rgb: false, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 10.0, bright_max: 100.0, bright_mag: 1.0, bright_step: 10.0 },
    LightOption { index: 4, name: "氛围呼吸", rgb: true, rate: true, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 10.0, bright_max: 100.0, bright_mag: 1.0, bright_step: 10.0 },
    LightOption { index: 5, name: "单色流水", rgb: true, rate: true, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 10.0, bright_max: 100.0, bright_mag: 1.0, bright_step: 10.0 },
    LightOption { index: 6, name: "昼夜流光", rgb: false, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 10.0, bright_max: 100.0, bright_mag: 1.0, bright_step: 10.0 },
    LightOption { index: 7, name: "影移光随", rgb: true, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 10.0, bright_max: 100.0, bright_mag: 1.0, bright_step: 10.0 },
    LightOption { index: 8, name: "白碧升辉", rgb: true, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 10.0, bright_max: 100.0, bright_mag: 1.0, bright_step: 10.0 },
    LightOption { index: 9, name: "闪跃星灯", rgb: true, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 10.0, bright_max: 100.0, bright_mag: 1.0, bright_step: 10.0 },
    LightOption { index: 10, name: "纯色静光", rgb: true, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 10.0, bright_max: 100.0, bright_mag: 1.0, bright_step: 10.0 },
    LightOption { index: 11, name: "幻彩潮汐", rgb: false, rate: true, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 10.0, bright_max: 100.0, bright_mag: 1.0, bright_step: 10.0 },
    LightOption { index: 12, name: "情绪律动", rgb: true, rate: false, bright: false, rate_min: 1.0, rate_max: 10.0, bright_min: 10.0, bright_max: 100.0, bright_mag: 1.0, bright_step: 10.0 },
    LightOption { index: 13, name: "炫彩涟漪", rgb: false, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 10.0, bright_max: 100.0, bright_mag: 1.0, bright_step: 10.0 },
    LightOption { index: 14, name: "晶光频闪", rgb: true, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 10.0, bright_max: 100.0, bright_mag: 1.0, bright_step: 10.0 },
    LightOption { index: 15, name: "阔影轻移", rgb: true, rate: false, bright: true, rate_min: 1.0, rate_max: 10.0, bright_min: 10.0, bright_max: 100.0, bright_mag: 1.0, bright_step: 10.0 },
];
