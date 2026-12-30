//! 产品目录、能力位解析与各配置页的选项表（均提取自原版 Python 资源）。

pub fn product_name(pid: u16) -> Option<&'static str> {
    match pid {
        41059 => Some("Halo Soundbar"),
        57416 => Some("Halo Space"),
        57417 => Some("Halo Space Dongle"),
        41076 => Some("M30 Plus"),
        41090 => Some("QS30"),
        41057 => Some("M30SW"),
        41075 => Some("Halo Soundbar Max"),
        41104 => Some("Halo 2.0 SE"),
        57431 => Some("Evo Space"),
        41217 => Some("QR30"),
        41287 => Some("Halo PixelBar AI"),
        41318 => Some("M30 II"),
        _ => None,
    }
}

/// D8 指令返回的功能位图（`D8Bean`）。
#[derive(Debug, Clone, Default)]
pub struct Caps {
    pub len: usize,
    pub show_battery: bool,
    pub query_name: bool,
    pub name_limit: u8,
    pub query_mac: bool,
    pub query_version: bool,
    pub time_off: u8,
    pub device_off: bool,
    pub eq: u8,
    pub tap: u8,
    pub led_settings: bool,
    pub beep_switch: bool,
    pub beep_volume: bool,
    pub game_mode: bool,
    pub device_reset: bool,
    pub volume: bool,
    pub ambient_light: bool,
    pub denoise_mode: bool,
    pub smart_light: bool,
    pub beep_setting: bool,
    pub light_effect: bool,
    pub bass_adjust: bool,
}

impl Caps {
    pub fn parse(p: &[u8]) -> Caps {
        let b = |i: usize| -> u8 { p.get(i).copied().unwrap_or(0) };
        let bit = |i: usize, n: u8| -> bool { (b(i) >> n) & 1 == 1 };
        let name_limit = match b(3) {
            1 => 24,
            2 => 30,
            3 => 29,
            4 => 35,
            _ => 0,
        };
        Caps {
            len: p.len(),
            show_battery: b(1) != 0,
            query_name: b(2) == 1,
            name_limit,
            query_mac: b(4) == 1,
            query_version: b(5) == 1,
            time_off: b(9),
            device_off: b(10) == 1,
            eq: b(13),
            tap: b(16),
            led_settings: bit(17, 0),
            beep_switch: bit(17, 1),
            beep_volume: bit(17, 4),
            game_mode: bit(17, 6),
            device_reset: bit(17, 5),
            volume: bit(19, 1),
            ambient_light: bit(19, 7),
            denoise_mode: bit(21, 2),
            smart_light: bit(21, 4),
            beep_setting: bit(21, 5),
            light_effect: bit(22, 1),
            bass_adjust: bit(25, 1),
        }
    }

    pub fn lighting(&self) -> bool {
        self.ambient_light || self.light_effect
    }
}

// ---------------- 降噪 ----------------

#[derive(Debug, Clone, Copy)]
pub struct AncOption {
    pub index: u8,
    pub label: &'static str,
    pub desc: &'static str,
    pub ambient: bool,
}

pub fn anc_options(anc_type: u8) -> &'static [AncOption] {
    const T16: &[AncOption] = &[
        AncOption { index: 0, label: "深度降噪", desc: "强效降噪，适合嘈杂环境", ambient: false },
        AncOption { index: 1, label: "舒适降噪", desc: "均衡降噪，久戴更舒适", ambient: false },
        AncOption { index: 2, label: "防风噪", desc: "降低风噪干扰", ambient: false },
        AncOption { index: 3, label: "环境声", desc: "保留周围声音", ambient: true },
        AncOption { index: 4, label: "降噪关", desc: "关闭主动降噪", ambient: false },
    ];
    const T27: &[AncOption] = &[
        AncOption { index: 0, label: "深度降噪", desc: "强效降噪，适合嘈杂环境", ambient: false },
        AncOption { index: 1, label: "舒适降噪", desc: "均衡降噪，久戴更舒适", ambient: false },
        AncOption { index: 2, label: "宽频降噪", desc: "覆盖更宽频段的噪音", ambient: false },
        AncOption { index: 3, label: "防风噪", desc: "降低风噪干扰", ambient: false },
        AncOption { index: 4, label: "环境声", desc: "保留周围声音", ambient: true },
        AncOption { index: 5, label: "降噪关", desc: "关闭主动降噪", ambient: false },
    ];
    match anc_type {
        16 => T16,
        27 => T27,
        _ => &[],
    }
}

// ---------------- 音效 EQ ----------------

#[derive(Debug, Clone, Copy)]
pub struct EqOption {
    pub index: u8,
    pub label: &'static str,
}

pub fn eq_options(eq_type: u8) -> &'static [EqOption] {
    const T01: &[EqOption] = &[
        EqOption { index: 0, label: "经典" },
        EqOption { index: 1, label: "流行" },
        EqOption { index: 2, label: "古典" },
        EqOption { index: 3, label: "摇滚" },
    ];
    const T07: &[EqOption] = &[
        EqOption { index: 0, label: "纯正" },
        EqOption { index: 1, label: "动感" },
        EqOption { index: 2, label: "发烧友" },
    ];
    const T0C: &[EqOption] = &[
        EqOption { index: 0, label: "音乐" },
        EqOption { index: 1, label: "游戏" },
        EqOption { index: 2, label: "电影" },
        EqOption { index: 3, label: "DIY" },
    ];
    const T0E: &[EqOption] = &[
        EqOption { index: 0, label: "音乐" },
        EqOption { index: 1, label: "游戏" },
        EqOption { index: 2, label: "电影" },
    ];
    const T1B: &[EqOption] = &[
        EqOption { index: 0, label: "经典" },
        EqOption { index: 1, label: "古典" },
        EqOption { index: 2, label: "电影" },
        EqOption { index: 3, label: "摇滚" },
        EqOption { index: 4, label: "发烧友" },
    ];
    const T1D: &[EqOption] = &[
        EqOption { index: 0, label: "经典" },
        EqOption { index: 1, label: "低音增强" },
        EqOption { index: 2, label: "清晰人声" },
        EqOption { index: 3, label: "高音增强" },
    ];
    const T2A: &[EqOption] = &[
        EqOption { index: 0, label: "经典" },
        EqOption { index: 1, label: "重低音" },
        EqOption { index: 2, label: "摇滚" },
        EqOption { index: 3, label: "发烧友" },
    ];
    const T30: &[EqOption] = &[
        EqOption { index: 0, label: "音乐" },
        EqOption { index: 1, label: "游戏" },
        EqOption { index: 2, label: "电影" },
        EqOption { index: 3, label: "户外" },
        EqOption { index: 4, label: "DIY" },
    ];
    const T41: &[EqOption] = &[
        EqOption { index: 0, label: "音乐" },
        EqOption { index: 1, label: "游戏" },
        EqOption { index: 2, label: "电影" },
        EqOption { index: 3, label: "宽广声场" },
    ];
    const T43: &[EqOption] = &[
        EqOption { index: 0, label: "经典" },
        EqOption { index: 1, label: "动态" },
        EqOption { index: 2, label: "人声" },
        EqOption { index: 3, label: "自定义" },
    ];
    const T5F: &[EqOption] = &[
        EqOption { index: 0, label: "音乐" },
        EqOption { index: 1, label: "游戏" },
        EqOption { index: 2, label: "电影" },
        EqOption { index: 3, label: "宽广声场" },
    ];
    const T5D: &[EqOption] = &[
        EqOption { index: 0, label: "EDIFIER" },
        EqOption { index: 1, label: "低音增强" },
        EqOption { index: 2, label: "清晰人声" },
        EqOption { index: 3, label: "高音增强" },
        EqOption { index: 4, label: "HiFi原音" },
        EqOption { index: 5, label: "发烧友" },
    ];
    match eq_type {
        1 => T01,
        7 => T07,
        12 => T0C,
        14 => T0E,
        27 => T1B,
        29 => T1D,
        42 => T2A,
        48 => T30,
        65 => T41,
        67 => T43,
        95 => T5F,
        93 => T5D,
        _ => &[],
    }
}

/// 实际使用的 EQ 类型：Halo Space 系列强制使用 0x07。
pub fn effective_eq_type(pid: u16, d8_eq: u8) -> u8 {
    if pid == 57416 || pid == 57417 {
        7
    } else {
        d8_eq
    }
}

pub fn eq_desc(label: &str) -> &'static str {
    match label {
        "音乐" => "均衡自然，日常聆听",
        "游戏" => "强化定位与脚步声",
        "电影" => "增强低频与环绕氛围",
        "经典" => "均衡耐听，还原本色",
        "流行" => "突出人声与节奏感",
        "古典" => "宽广声场与细腻层次",
        "摇滚" => "强劲节奏与低频冲击",
        "纯正" => "不加修饰的原声表现",
        "动感" => "更有活力的低频与高频",
        "发烧友" => "高解析，保留更多细节",
        "DIY" | "自定义" => "使用设备端自定义均衡",
        "低音增强" => "强化低频量感",
        "清晰人声" => "提升人声清晰度",
        "高音增强" => "让高频更明亮通透",
        "重低音" => "厚重低频，氛围更强",
        "户外" => "提高响度与穿透力",
        "宽广声场" => "拓宽声场，增强包围感",
        "动态" => "更大的动态范围",
        "人声" => "突出人声细节",
        "EDIFIER" => "EDIFIER 原厂调音",
        "HiFi原音" => "忠实还原录音原声",
        _ => "",
    }
}

// ---------------- 场景模式 ----------------

#[derive(Debug, Clone, Copy)]
pub struct SceneOption {
    pub index: u8,
    pub label: &'static str,
    pub desc: &'static str,
}

pub fn scene_options(scene_type: u8) -> &'static [SceneOption] {
    const S1: &[SceneOption] = &[
        SceneOption { index: 0, label: "音乐模式", desc: "均衡调音，日常聆听" },
        SceneOption { index: 1, label: "游戏模式", desc: "强化定位与低频反馈" },
    ];
    const S4: &[SceneOption] = &[
        SceneOption { index: 0, label: "音乐模式", desc: "均衡调音，日常聆听" },
        SceneOption { index: 1, label: "空间音频", desc: "环绕声场，更沉浸" },
    ];
    const S6: &[SceneOption] = &[
        SceneOption { index: 0, label: "音乐模式", desc: "均衡调音，日常聆听" },
        SceneOption { index: 1, label: "游戏模式", desc: "强化定位与低频反馈" },
        SceneOption { index: 2, label: "空间音效", desc: "拓宽声场，增强包围感" },
    ];
    const S8: &[SceneOption] = &[
        SceneOption { index: 0, label: "音乐模式", desc: "均衡调音，日常聆听" },
        SceneOption { index: 1, label: "空间音效", desc: "拓宽声场，增强包围感" },
    ];
    const DEFAULT: &[SceneOption] = &[SceneOption {
        index: 0,
        label: "音乐模式",
        desc: "均衡调音，日常聆听",
    }];
    match scene_type {
        1 => S1,
        4 => S4,
        6 => S6,
        8 => S8,
        _ => DEFAULT,
    }
}

/// 设备异常反馈（0x16）错误码对应的提示文案。
pub fn error_text(code: u8) -> &'static str {
    match code {
        1 => "仅在双耳情况下可用",
        2 => "请将任意一只耳机放入充电盒",
        3 => "请在设备端插入 AUX 线",
        4 => "耳机在打开一拖二的情况下无法打开该功能（LDAC、LHDC、空间音频）",
        5 => "正在校准头部模型，请勿取放耳机",
        6 => "请在双耳佩戴时使用",
        7 => "当前 EQ 为最佳状态，无需调整",
        8 => "空间音频无法打开，请在设置中关闭 LDAC 和 LHDC 后再试",
        9 => "在空间音频的状态下，耳机从耳部摘下，3D 模型位置回正",
        10 => "请在设备端插入声卡线",
        12 => "Dongle 模式下不支持空间音频",
        13 => "空间音频未生效，请前往声音控制面板，选择对应设备打开属性 > 高级，将设备输出格式设置为“24 位整数 44.1kHz”或“24 位整数 48kHz”",
        14 => "当前功能暂时无法使用",
        16 => "低音箱已断开连接，请检查连接后重试",
        _ => "设备返回了未知错误",
    }
}
