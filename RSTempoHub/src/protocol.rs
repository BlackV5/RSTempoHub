//! EDIFIER EC 私有 HID 协议：组帧、CRC、加密（A5 常量 / 按位取反 / XTEA）与回包解析。
//!
//! 依据对原版 `driver/common.py`、`driver/XteaCrypto.py`、`driver/edifier_driver.py`
//! 的反编译结果重写，未改动任何线上行为。

use crate::aes;

pub const VID_EDIFIER: u16 = 0x2D99;

// ---- 指令索引（CommandIndexType） ----
pub const CM_BEEP_LEVEL_QUERY: u16 = 0x05;
pub const CM_BEEP_LEVEL_SET: u16 = 0x06;
pub const CM_DEVICE_RESET: u16 = 0x07;
pub const CM_SCENE_QUERY: u16 = 0x08;
pub const CM_SCENE_SET: u16 = 0x09;
pub const CM_ERROR: u16 = 0x16;
pub const CM_CUSTOM_EQ_QUERY: u16 = 0x43;
pub const CM_VOLUME_QUERY: u16 = 0x66;
pub const CM_VOLUME_SET: u16 = 0x67;
pub const CM_MOOD_LIGHT_QUERY: u16 = 0x6A;
pub const CM_MOOD_LIGHT_SET: u16 = 0x6B;
pub const CM_MOOD_LIGHT_RESET: u16 = 0x72;
pub const CM_SMART_LIGHT_QUERY: u16 = 0x84;
pub const CM_SMART_LIGHT_SET: u16 = 0x85;
pub const CM_BEEP_STATUS_QUERY: u16 = 0x86;
pub const CM_BEEP_STATUS_SET: u16 = 0x87;
pub const CM_BASS_QUERY: u16 = 0xBE;
pub const CM_BASS_SET: u16 = 0xBF;
pub const CM_EQ_SET: u16 = 0xC4;
pub const CM_VERSION_QUERY: u16 = 0xC6;
pub const CM_MAC_QUERY: u16 = 0xC8;
pub const CM_NAME_QUERY: u16 = 0xC9;
pub const CM_NAME_SET: u16 = 0xCA;
pub const CM_ANC_QUERY: u16 = 0xCC;
pub const CM_ANC_SET: u16 = 0xC1;
pub const CM_BATTERY_QUERY: u16 = 0xD0;
pub const CM_SHUTDOWN_AUTO_SET: u16 = 0xD2;
pub const CM_SHUTDOWN_AUTO_QUERY: u16 = 0xD3;
pub const CM_EQ_QUERY: u16 = 0xD5;
pub const CM_DEVICE_FUNCTION: u16 = 0xD8;
pub const CM_BASE_INFO: u16 = 0x65;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Encryption {
    #[default]
    None,
    /// 16：负载全部替换为 0xA5
    ConstA5,
    /// 48：按位取反
    BitNot,
    /// 49：`[lenHi, lenLo] + payload` 补零到 8 字节倍数后 XTEA 加密
    Xtea,
}

impl Encryption {
    pub fn from_byte(v: u8) -> Encryption {
        match v {
            16 => Encryption::ConstA5,
            48 => Encryption::BitNot,
            49 => Encryption::Xtea,
            _ => Encryption::None,
        }
    }
}

// ---- XTEA ----

fn hex_nibble(b: u8) -> u8 {
    match b {
        b'0'..=b'9' => b - b'0',
        b'a'..=b'f' => b - b'a' + 10,
        b'A'..=b'F' => b - b'A' + 10,
        _ => 0,
    }
}

fn hex_bytes(s: &str) -> Option<Vec<u8>> {
    let b = s.as_bytes();
    if b.len() % 2 != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(b.len() / 2);
    for i in (0..b.len()).step_by(2) {
        out.push((hex_nibble(b[i]) << 4) | hex_nibble(b[i + 1]));
    }
    Some(out)
}

/// 由 VID/PID 派生 XTEA 密钥（4 个大端 u32）。
pub fn xtea_key(pid: u16, vid: u16) -> [u32; 4] {
    let plain = format!("4809{:04X}-1a48-11e9-ab14-d663bd873d93", pid).replace('-', "");
    let kstr = format!("0000{:04X}-0000-1000-8000-00805f9b34fb", vid).replace('-', "");
    let pv = hex_bytes(&plain).unwrap_or_default();
    let kv = hex_bytes(&kstr).unwrap_or_default();
    if pv.len() != 16 || kv.len() != 16 {
        return [0; 4];
    }
    let mut p = [0u8; 16];
    let mut k = [0u8; 16];
    p.copy_from_slice(&pv);
    k.copy_from_slice(&kv);
    let iv: [u8; 16] = [
        0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd, 0xee,
        0xff,
    ];
    let c = aes::encrypt_cbc_block(&k, &iv, &p);
    [
        u32::from_be_bytes([c[0], c[1], c[2], c[3]]),
        u32::from_be_bytes([c[4], c[5], c[6], c[7]]),
        u32::from_be_bytes([c[8], c[9], c[10], c[11]]),
        u32::from_be_bytes([c[12], c[13], c[14], c[15]]),
    ]
}

fn xtea_encrypt_pair(key: &[u32; 4], v0: &mut u32, v1: &mut u32) {
    const DELTA: u32 = 0x9E37_79B9;
    let mut sum: u32 = 0;
    for _ in 0..32 {
        *v0 = v0.wrapping_add(
            (((*v1 << 4) ^ (*v1 >> 5)).wrapping_add(*v1))
                ^ sum.wrapping_add(key[(sum & 3) as usize]),
        );
        sum = sum.wrapping_add(DELTA);
        *v1 = v1.wrapping_add(
            (((*v0 << 4) ^ (*v0 >> 5)).wrapping_add(*v0))
                ^ sum.wrapping_add(key[((sum >> 11) & 3) as usize]),
        );
    }
}

fn xtea_decrypt_pair(key: &[u32; 4], v0: &mut u32, v1: &mut u32) {
    const DELTA: u32 = 0x9E37_79B9;
    let mut sum: u32 = DELTA.wrapping_mul(32);
    for _ in 0..32 {
        *v1 = v1.wrapping_sub(
            (((*v0 << 4) ^ (*v0 >> 5)).wrapping_add(*v0))
                ^ sum.wrapping_add(key[((sum >> 11) & 3) as usize]),
        );
        sum = sum.wrapping_sub(DELTA);
        *v0 = v0.wrapping_sub(
            (((*v1 << 4) ^ (*v1 >> 5)).wrapping_add(*v1))
                ^ sum.wrapping_add(key[(sum & 3) as usize]),
        );
    }
}

/// 加密负载（不含帧头）。`index == 0x65` 时原版不加密，由调用方处理。
pub fn encrypt_payload(payload: &[u8], enc: Encryption, pid: u16) -> Vec<u8> {
    match enc {
        Encryption::None => payload.to_vec(),
        Encryption::ConstA5 => vec![0xA5; payload.len()],
        Encryption::BitNot => payload.iter().map(|b| !b).collect(),
        Encryption::Xtea => {
            let key = xtea_key(pid, VID_EDIFIER);
            let mut buf = Vec::with_capacity(payload.len() + 10);
            buf.push((payload.len() >> 8) as u8);
            buf.push((payload.len() & 0xFF) as u8);
            buf.extend_from_slice(payload);
            // 原版：bl = 8 - len % 8; if bl > 0: 补 bl 个 0（len 恰为 8 倍数时也补 8 个）
            let mut pad = 8 - (buf.len() % 8);
            if pad == 0 {
                pad = 8;
            }
            buf.extend(std::iter::repeat(0u8).take(pad));
            for chunk in buf.chunks_exact_mut(8) {
                let mut v0 = u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
                let mut v1 = u32::from_be_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
                xtea_encrypt_pair(&key, &mut v0, &mut v1);
                chunk[0..4].copy_from_slice(&v0.to_be_bytes());
                chunk[4..8].copy_from_slice(&v1.to_be_bytes());
            }
            buf
        }
    }
}

/// 解密负载（不含帧头）。
pub fn decrypt_payload(payload: &[u8], enc: Encryption, pid: u16) -> Vec<u8> {
    match enc {
        Encryption::None => payload.to_vec(),
        Encryption::ConstA5 => vec![0xA5; payload.len()],
        Encryption::BitNot => payload.iter().map(|b| !b).collect(),
        Encryption::Xtea => {
            if payload.is_empty() || payload.len() % 8 != 0 {
                return payload.to_vec();
            }
            let key = xtea_key(pid, VID_EDIFIER);
            let mut out = Vec::with_capacity(payload.len());
            for chunk in payload.chunks_exact(8) {
                let mut v0 = u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
                let mut v1 = u32::from_be_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
                xtea_decrypt_pair(&key, &mut v0, &mut v1);
                out.extend_from_slice(&v0.to_be_bytes());
                out.extend_from_slice(&v1.to_be_bytes());
            }
            if out.len() >= 2 {
                let size = ((out[0] as usize) << 8) | out[1] as usize;
                if 2 + size <= out.len() {
                    return out[2..2 + size].to_vec();
                }
            }
            payload.to_vec()
        }
    }
}

/// 构造 64 字节发送帧：`[0x2E, 0xAA, devType, index, lenHi, lenLo, payload..., crc]`，crc 为
/// `buf[1..]` 字节和取低 8 位。
pub fn build_frame(index: u16, payload: &[u8], enc: Encryption, pid: u16) -> [u8; 64] {
    let dev_type: u8 = if index >= 256 { 0xED } else { 0xEC };
    let low = (index & 0xFF) as u8;
    let enc_payload = if index == CM_BASE_INFO {
        payload.to_vec()
    } else {
        encrypt_payload(payload, enc, pid)
    };
    let mut buf = Vec::with_capacity(64);
    buf.extend_from_slice(&[
        0x2E,
        0xAA,
        dev_type,
        low,
        (enc_payload.len() >> 8) as u8,
        (enc_payload.len() & 0xFF) as u8,
    ]);
    buf.extend_from_slice(&enc_payload);
    let crc = buf[1..].iter().fold(0u32, |a, b| a.wrapping_add(*b as u32)) as u8;
    buf.push(crc);
    let mut out = [0u8; 64];
    let n = buf.len().min(64);
    out[..n].copy_from_slice(&buf[..n]);
    out
}

/// 构造一条未加密的设备上报报文（用于演示模式），格式 `[0xAA, code, index, lenHi, lenLo, payload..., crc]`。
pub fn build_report(index: u16, payload: &[u8]) -> Vec<u8> {
    let code: u8 = if index >= 256 { 0xED } else { 0xEC };
    let mut b = vec![
        0xAA,
        code,
        (index & 0xFF) as u8,
        (payload.len() >> 8) as u8,
        (payload.len() & 0xFF) as u8,
    ];
    b.extend_from_slice(payload);
    let crc = b[1..].iter().fold(0u32, |a, x| a.wrapping_add(*x as u32)) as u8;
    b.push(crc);
    b
}

#[derive(Debug, Clone)]
pub struct Report {
    pub index: u16,
    pub payload: Vec<u8>,
}

/// 解析设备回包（原版 `CmdReport`）。`raw` 为一次 HID 读取到的全部字节。
pub fn parse_report(raw: &[u8], enc: Encryption, pid: u16) -> Option<Report> {
    let mut data = raw;
    // 兼容带 0 号 Report ID 前缀的读取结果。
    if data.len() >= 2 && data[0] == 0 && (data[1] == 0xAA || data[1] == 0x2F || data[1] == 0x55) {
        data = &data[1..];
    }
    if data.len() < 5 {
        return None;
    }
    // 去掉 HID 输入报告可能附带的尾随 0 填充后，帧本身仍按长度字段读取。
    let (code, idx_lo, len, off) = if data[0] == 0x2F || data[0] == 0x55 {
        if data.len() < 6 {
            return None;
        }
        (
            data[2],
            data[3],
            ((data[4] as usize) << 8) | data[5] as usize,
            6usize,
        )
    } else {
        (
            data[1],
            data[2],
            ((data[3] as usize) << 8) | data[4] as usize,
            5usize,
        )
    };
    if code != 0xEC && code != 0xED {
        return None;
    }
    let index = ((code - 0xEC) as u16) * 256 + idx_lo as u16;
    let end = off.saturating_add(len);
    let payload_raw = if end <= data.len() {
        // 帧尾的 CRC 字节位于 payload 之后：CRC = sum(data[1..end]) & 0xFF
        let expect = data[1..end].iter().fold(0u32, |a, b| a.wrapping_add(*b as u32)) as u8;
        let crc = data.get(end).copied();
        if crc != Some(expect) {
            return None;
        }
        data[off..end].to_vec()
    } else if off < data.len() {
        data[off..].to_vec()
    } else {
        Vec::new()
    };
    let payload = if index == CM_BASE_INFO {
        payload_raw
    } else {
        decrypt_payload(&payload_raw, enc, pid)
    };
    Some(Report { index, payload })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_roundtrip_plain() {
        let f = build_frame(CM_ANC_QUERY, &[], Encryption::None, 0xE048);
        assert_eq!(&f[..6], &[0x2E, 0xAA, 0xEC, 0xCC, 0, 0]);
        let crc = f[1..6].iter().fold(0u32, |a, b| a + *b as u32) as u8;
        assert_eq!(f[6], crc);
        assert!(f[7..].iter().all(|&b| b == 0));
    }

    #[test]
    fn frame_with_payload() {
        let f = build_frame(CM_VOLUME_SET, &[16], Encryption::None, 0xE048);
        let crc = ((0xAAu16 + 0xEC + 0x67 + 1 + 16) & 0xFF) as u8;
        assert_eq!(&f[..8], &[0x2E, 0xAA, 0xEC, 0x67, 0, 1, 16, crc]);
        assert!(f[8..].iter().all(|&b| b == 0));
    }

    #[test]
    fn report_parse_plain() {
        let raw = build_report(CM_BATTERY_QUERY, &[87]);
        let r = parse_report(&raw, Encryption::None, 0xE048).unwrap();
        assert_eq!(r.index, CM_BATTERY_QUERY);
        assert_eq!(r.payload, vec![87]);
    }

    #[test]
    fn report_parse_rejects_bad_crc() {
        let mut raw = build_report(CM_BATTERY_QUERY, &[87]);
        let n = raw.len();
        raw[n - 1] ^= 0xFF;
        assert!(parse_report(&raw, Encryption::None, 0xE048).is_none());
    }

    #[test]
    fn xtea_roundtrip() {
        let key = xtea_key(0xE048, VID_EDIFIER);
        let payload = [1u8, 2, 3, 4, 5, 6, 7, 8, 9];
        let enc = encrypt_payload(&payload, Encryption::Xtea, 0xE048);
        assert_eq!(enc.len() % 8, 0);
        let dec = decrypt_payload(&enc, Encryption::Xtea, 0xE048);
        assert_eq!(&dec[..], &payload[..]);
        let _ = key;
    }
}
