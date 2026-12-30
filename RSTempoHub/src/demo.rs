//! 演示模式：在内存中模拟一台 Halo Space（PID 57416），用与真实设备相同的指令索引应答，
//! 便于在没有实体设备时验证界面与完整交互流程。

use std::collections::BTreeMap;

use crate::protocol::*;

pub const DEMO_PID: u16 = 57416;
pub const DEMO_ANC_TYPE: u8 = 16;
pub const DEMO_NAME_LIMIT: usize = 24;

#[derive(Debug, Clone, Copy)]
struct DemoGroup {
    r: u8,
    g: u8,
    b: u8,
    brightness: u8,
    speed: u8,
}

pub struct DemoDevice {
    name: String,
    mac: [u8; 6],
    version: [u8; 3],
    battery: u8,
    anc_type: u8,
    anc_rr: u8,
    anc_db: i8,
    eq_index: u8,
    scene_type: u8,
    scene_rr: u8,
    volume_max: u8,
    volume_cur: u8,
    bass_raw: u8,
    light_array: u8,
    light_current: u8,
    light_groups: BTreeMap<u8, DemoGroup>,
}

impl DemoDevice {
    pub fn new() -> DemoDevice {
        let mut light_groups = BTreeMap::new();
        let presets: [(u8, u8, u8, u8, u8, u8); 7] = [
            (1, 255, 102, 196, 80, 5),
            (2, 108, 140, 255, 70, 5),
            (3, 96, 165, 250, 80, 6),
            (4, 147, 197, 253, 75, 5),
            (5, 167, 139, 250, 80, 4),
            (6, 124, 108, 255, 85, 5),
            (7, 56, 189, 248, 80, 5),
        ];
        for (idx, r, g, b, brightness, speed) in presets {
            light_groups.insert(
                idx,
                DemoGroup {
                    r,
                    g,
                    b,
                    brightness,
                    speed,
                },
            );
        }
        DemoDevice {
            name: "Edifier Halo Space".into(),
            mac: [0x2D, 0x99, 0x10, 0x20, 0x30, 0x40],
            version: [1, 3, 5],
            battery: 85,
            anc_type: DEMO_ANC_TYPE,
            anc_rr: 1,
            anc_db: 0,
            eq_index: 0,
            scene_type: 1,
            scene_rr: 0,
            volume_max: 30,
            volume_cur: 16,
            bass_raw: 9,
            light_array: 3,
            light_current: 6,
            light_groups,
        }
    }

    fn d8_payload(&self) -> Vec<u8> {
        let mut d = vec![0u8; 32];
        d[1] = 1; // 电量显示
        d[2] = 1; // 支持查询蓝牙名称
        d[3] = 1; // 名称长度限制类型 -> 24 字符
        d[4] = 1; // 支持查询 MAC
        d[5] = 1; // 支持查询版本
        d[13] = 7; // EQ 类型 0x07
        d[17] = (1 << 6) | (1 << 1); // 游戏模式 + 提示音开关
        d[19] = (1 << 7) | (1 << 1); // 氛围灯 + 音量
        d[21] = (1 << 4) | (1 << 2); // 智能灯光 + 降噪
        d[22] = 1 << 1; // 灯效
        d[25] = 1 << 1; // 低音调节
        d
    }

    fn anc_reply(&self) -> Vec<u8> {
        vec![self.anc_type, self.anc_rr, self.anc_db as u8]
    }

    fn light_query_reply(&self) -> Vec<u8> {
        let mut p = vec![self.light_array, self.light_current];
        for (idx, g) in &self.light_groups {
            p.extend_from_slice(&[*idx, g.r, g.g, g.b, g.brightness, g.speed]);
        }
        p
    }

    fn light_set_reply(&self, idx: u8) -> Vec<u8> {
        let g = self.light_groups.get(&idx).copied().unwrap_or(DemoGroup {
            r: 0,
            g: 0,
            b: 0,
            brightness: 0,
            speed: 0,
        });
        vec![
            self.light_array,
            idx,
            g.r,
            g.g,
            g.b,
            g.brightness,
            g.speed,
        ]
    }

    /// 处理一条上位机指令，返回若干条 `(index, payload)` 应答。
    pub fn handle(&mut self, index: u16, payload: &[u8]) -> Vec<(u16, Vec<u8>)> {
        let mut out = Vec::new();
        match index {
            CM_DEVICE_FUNCTION => out.push((index, self.d8_payload())),
            CM_NAME_QUERY => out.push((index, self.name.as_bytes().to_vec())),
            CM_NAME_SET => {
                let s = String::from_utf8_lossy(payload).trim().to_string();
                if !s.is_empty() {
                    let cut: String = s.chars().take(DEMO_NAME_LIMIT).collect();
                    self.name = cut;
                    out.push((index, vec![1]));
                } else {
                    out.push((index, vec![0]));
                }
            }
            CM_MAC_QUERY => out.push((index, self.mac.to_vec())),
            CM_VERSION_QUERY => out.push((index, self.version.to_vec())),
            CM_ANC_QUERY => out.push((index, self.anc_reply())),
            CM_ANC_SET => {
                if payload.len() >= 2 {
                    self.anc_type = payload[0];
                    self.anc_rr = payload[1];
                    if payload.len() >= 3 {
                        self.anc_db = payload[2] as i8;
                    }
                }
                out.push((index, self.anc_reply()));
            }
            CM_EQ_QUERY => out.push((index, vec![self.eq_index])),
            CM_EQ_SET => {
                if let Some(&i) = payload.first() {
                    let valid = crate::catalog::eq_options(7).iter().any(|o| o.index == i);
                    if valid {
                        self.eq_index = i;
                        out.push((index, vec![1]));
                    } else {
                        out.push((index, vec![0]));
                    }
                } else {
                    out.push((index, vec![0]));
                }
            }
            CM_SCENE_QUERY => out.push((index, vec![self.scene_rr, self.scene_type])),
            CM_SCENE_SET => {
                if payload.len() >= 2 {
                    self.scene_rr = payload[0];
                    self.scene_type = payload[1];
                }
                out.push((index, vec![self.scene_rr]));
            }
            CM_BATTERY_QUERY => out.push((index, vec![self.battery])),
            CM_VOLUME_QUERY => out.push((index, vec![self.volume_max, self.volume_cur])),
            CM_VOLUME_SET => {
                if let Some(&v) = payload.first() {
                    self.volume_cur = v.min(self.volume_max);
                }
                out.push((index, vec![self.volume_cur]));
            }
            CM_BASS_QUERY => out.push((index, vec![0, self.bass_raw])),
            CM_BASS_SET => {
                if let Some(&v) = payload.first() {
                    self.bass_raw = v.min(12);
                }
                out.push((index, vec![0, self.bass_raw]));
            }
            CM_MOOD_LIGHT_QUERY => out.push((index, self.light_query_reply())),
            CM_MOOD_LIGHT_SET => {
                if payload.len() >= 7 {
                    let array = payload[0];
                    let idx = payload[1];
                    let g = DemoGroup {
                        r: payload[2],
                        g: payload[3],
                        b: payload[4],
                        brightness: payload[5].min(100),
                        speed: payload[6].min(10),
                    };
                    self.light_array = array;
                    self.light_current = idx;
                    self.light_groups.insert(idx, g);
                    out.push((index, self.light_set_reply(idx)));
                }
            }
            CM_MOOD_LIGHT_RESET => {
                if payload.len() >= 2 {
                    self.light_array = payload[0];
                    self.light_current = payload[1];
                }
                out.push((index, self.light_set_reply(self.light_current)));
            }
            _ => {}
        }
        out
    }
}
