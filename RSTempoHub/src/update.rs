//! 在线更新：检查 GitHub 最新 Release、通过镜像源下载、校验并自动替换当前程序。
//!
//! 网络请求使用 Windows 自带的 WinHTTP（不引入额外依赖），校验使用内置 SHA-256 实现。

use std::ffi::c_void;
use std::fs;
use std::path::{Path, PathBuf};
use std::ptr;

use windows_sys::Win32::Foundation::GetLastError;
use windows_sys::Win32::Networking::WinHttp::*;

/// GitHub 仓库（用于检查更新）
pub const REPO: &str = "BlackV5/RSTempoHub";
pub const API_LATEST: &str = "https://api.github.com/repos/BlackV5/RSTempoHub/releases/latest";

/// 内置下载源：(id, 界面显示名称)
pub const MIRRORS: &[(&str, &str)] = &[
    ("direct", "GitHub 直连"),
    ("ghfast", "ghfast.top 镜像"),
    ("gh-proxy", "gh-proxy.org 镜像"),
    ("ghproxy", "ghproxy.net 镜像"),
    ("custom", "自定义镜像源"),
];

/// 根据下载源设置把原始 GitHub 地址转换为实际下载地址。
///
/// 自定义源支持两种写法：包含 `{url}` 占位符（会替换为原始地址），或直接写前缀（如 `https://mirror.example/`）。
pub fn mirror_url(mirror_id: &str, custom: &str, original: &str) -> String {
    let custom = custom.trim();
    match mirror_id {
        "ghfast" => format!("https://ghfast.top/{original}"),
        "gh-proxy" => format!("https://gh-proxy.org/{original}"),
        "ghproxy" => format!("https://ghproxy.net/{original}"),
        "custom" if !custom.is_empty() => {
            if custom.contains("{url}") {
                custom.replace("{url}", original)
            } else if custom.ends_with('/') {
                format!("{custom}{original}")
            } else {
                format!("{custom}/{original}")
            }
        }
        _ => original.to_string(),
    }
}

/// 最新 Release 信息。
#[derive(Debug, Clone)]
pub struct ReleaseInfo {
    /// 标签名，例如 `V0.0.2`
    pub tag: String,
    /// 去掉前缀 v/V 的版本号，例如 `0.0.2`
    pub version: String,
    /// 更新说明（Release 正文）
    pub notes: String,
    pub html_url: String,
    /// 安装包资产文件名，例如 `RSTempoHub_V0.0.2.exe`
    pub exe_name: String,
    pub exe_url: String,
    /// 校验文件地址（`*.sha256`），可能不存在
    pub sha_url: Option<String>,
}

/// 规范化版本号：去掉开头的 v / V。
pub fn normalize_version(s: &str) -> String {
    s.trim().trim_start_matches(['v', 'V']).to_string()
}

fn version_parts(v: &str) -> Vec<u64> {
    let core = normalize_version(v);
    let core = core.split(['-', '+']).next().unwrap_or("");
    core.split('.')
        .map(|p| p.trim().parse::<u64>().unwrap_or(0))
        .collect()
}

/// 判断 `latest` 是否比 `current` 更新（逐段比较数字，缺少的段按 0 处理）。
pub fn is_newer(latest: &str, current: &str) -> bool {
    let a = version_parts(latest);
    let b = version_parts(current);
    let n = a.len().max(b.len());
    for i in 0..n {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        if x != y {
            return x > y;
        }
    }
    false
}

/// 拉取 GitHub 最新 Release 信息。
pub fn fetch_latest() -> Result<ReleaseInfo, String> {
    let body = http_get(API_LATEST, 2 * 1024 * 1024)?;
    let text = String::from_utf8_lossy(&body);
    let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("解析更新信息失败：{e}"))?;
    if let Some(msg) = v.get("message").and_then(|m| m.as_str()) {
        // GitHub API 限流或仓库无 Release 时会返回 message
        if v.get("tag_name").is_none() {
            return Err(format!("GitHub 返回：{msg}"));
        }
    }
    let tag = v
        .get("tag_name")
        .and_then(|t| t.as_str())
        .ok_or_else(|| "未找到版本标签".to_string())?
        .to_string();
    let version = normalize_version(&tag);
    let notes = v.get("body").and_then(|b| b.as_str()).unwrap_or("").to_string();
    let html_url = v.get("html_url").and_then(|h| h.as_str()).unwrap_or("").to_string();

    let assets = v
        .get("assets")
        .and_then(|a| a.as_array())
        .ok_or_else(|| "未找到发布资产".to_string())?;
    let mut exe_name = String::new();
    let mut exe_url = String::new();
    let mut sha_url: Option<String> = None;
    for a in assets {
        let name = a.get("name").and_then(|n| n.as_str()).unwrap_or("");
        let url = a.get("browser_download_url").and_then(|u| u.as_str()).unwrap_or("");
        if name.starts_with("RSTempoHub") && name.to_ascii_lowercase().ends_with(".exe") && exe_url.is_empty() {
            exe_name = name.to_string();
            exe_url = url.to_string();
        } else if name.to_ascii_lowercase().ends_with(".sha256") && sha_url.is_none() {
            sha_url = Some(url.to_string());
        }
    }
    if exe_url.is_empty() {
        return Err("该版本没有可下载的安装包".into());
    }
    Ok(ReleaseInfo { tag, version, notes, html_url, exe_name, exe_url, sha_url })
}

/// 通过指定镜像源下载安装包到临时目录，并尽量使用 `.sha256` 校验。
pub fn download_release(
    info: &ReleaseInfo,
    mirror_id: &str,
    custom_mirror: &str,
    mut progress: impl FnMut(u64, Option<u64>),
) -> Result<PathBuf, String> {
    let url = mirror_url(mirror_id, custom_mirror, &info.exe_url);
    let data = http_get_with(url.as_str(), 128 * 1024 * 1024, &mut progress)?;
    if data.len() < 1024 * 1024 || &data[..2] != b"MZ" {
        return Err("下载的文件不是有效的 Windows 程序".into());
    }
    if let Some(sha_url) = &info.sha_url {
        let sha_target = mirror_url(mirror_id, custom_mirror, sha_url);
        if let Ok(sha_body) = http_get(&sha_target, 4096) {
            if let Some(expected) = parse_sha256(&String::from_utf8_lossy(&sha_body)) {
                let actual = sha256_hex(&data);
                if !actual.eq_ignore_ascii_case(&expected) {
                    return Err("文件校验失败：SHA-256 与发布信息不一致".into());
                }
            }
        }
    }
    let dir = update_temp_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("创建临时目录失败：{e}"))?;
    let dest = dir.join("RSTempoHub_update.exe");
    fs::write(&dest, &data).map_err(|e| format!("写入临时文件失败：{e}"))?;
    Ok(dest)
}

fn update_temp_dir() -> PathBuf {
    std::env::temp_dir().join("RSTempoHub_update")
}

fn parse_sha256(text: &str) -> Option<String> {
    let token = text.split_whitespace().next()?;
    if token.len() == 64 && token.chars().all(|c| c.is_ascii_hexdigit()) {
        Some(token.to_string())
    } else {
        None
    }
}

/// 用下载好的新程序替换当前 exe 并重启。
///
/// 做法：把正在运行的旧 exe 改名为 `RSTempoHub.old.exe`，把新 exe 复制到原路径，
/// 启动新程序后由调用方退出当前进程；新程序启动时会清理旧的 `.old.exe`。
pub fn apply_and_restart(new_exe: &Path) -> Result<(), String> {
    let current = std::env::current_exe().map_err(|e| format!("无法定位当前程序：{e}"))?;
    let current = current.canonicalize().unwrap_or(current);
    let old = current.with_file_name("RSTempoHub.old.exe");
    let _ = fs::remove_file(&old);
    fs::rename(&current, &old)
        .map_err(|e| format!("无法替换当前程序（请确认程序所在目录可写）：{e}"))?;
    if let Err(e) = fs::copy(new_exe, &current) {
        let _ = fs::rename(&old, &current);
        return Err(format!("写入新版本失败：{e}"));
    }
    let _ = fs::remove_file(new_exe);
    if let Err(e) = std::process::Command::new(&current).spawn() {
        let _ = fs::remove_file(&current);
        let _ = fs::rename(&old, &current);
        return Err(format!("启动新版本失败：{e}"));
    }
    Ok(())
}

/// 启动时清理上一次更新遗留的 `RSTempoHub.old.exe` 与临时文件。
pub fn cleanup_old_version() {
    if let Ok(cur) = std::env::current_exe() {
        if let Some(dir) = cur.parent() {
            let old = dir.join("RSTempoHub.old.exe");
            if old.exists() {
                let _ = fs::remove_file(old);
            }
        }
    }
    let _ = fs::remove_dir_all(update_temp_dir());
}

// ---------------- WinHTTP 简易 GET ----------------

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn parse_url(url: &str) -> Result<(bool, String, u16, String), String> {
    let (secure, rest) = if let Some(r) = url.strip_prefix("https://") {
        (true, r)
    } else if let Some(r) = url.strip_prefix("http://") {
        (false, r)
    } else {
        return Err(format!("不支持的地址：{url}"));
    };
    let (authority, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    if authority.is_empty() {
        return Err("地址缺少主机名".into());
    }
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) if !h.is_empty() && !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()) => {
            let port = p.parse::<u16>().map_err(|_| "端口无效".to_string())?;
            (h.to_string(), port)
        }
        _ => (authority.to_string(), if secure { 443 } else { 80 }),
    };
    Ok((secure, host, port, path.to_string()))
}

/// 简易 HTTPS/HTTP GET，返回响应体（非 200 状态返回错误）。
pub fn http_get(url: &str, max_bytes: usize) -> Result<Vec<u8>, String> {
    http_get_with(url, max_bytes, &mut |_, _| {})
}

fn http_get_with(
    url: &str,
    max_bytes: usize,
    progress: &mut dyn FnMut(u64, Option<u64>),
) -> Result<Vec<u8>, String> {
    let (secure, host, port, path) = parse_url(url)?;
    unsafe {
        let agent = wide("RSTempoHub");
        let session = WinHttpOpen(
            agent.as_ptr(),
            WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
            ptr::null(),
            ptr::null(),
            0,
        );
        if session.is_null() {
            return Err(format!("初始化网络会话失败（错误码 {}）", GetLastError()));
        }
        WinHttpSetTimeouts(session, 10_000, 15_000, 30_000, 60_000);

        let host_w = wide(&host);
        let conn = WinHttpConnect(session, host_w.as_ptr(), port, 0);
        if conn.is_null() {
            WinHttpCloseHandle(session);
            return Err(format!("无法连接 {host}（错误码 {}）", GetLastError()));
        }

        let verb = wide("GET");
        let path_w = wide(&path);
        let flags: u32 = if secure { WINHTTP_FLAG_SECURE } else { 0 };
        let req = WinHttpOpenRequest(
            conn,
            verb.as_ptr(),
            path_w.as_ptr(),
            ptr::null(),
            ptr::null(),
            ptr::null(),
            flags,
        );
        if req.is_null() {
            let code = GetLastError();
            WinHttpCloseHandle(conn);
            WinHttpCloseHandle(session);
            return Err(format!("创建请求失败（错误码 {code}）"));
        }

        let headers = wide(
            "User-Agent: RSTempoHub\r\nAccept: */*\r\nAccept-Encoding: identity\r\nConnection: close\r\n",
        );
        WinHttpAddRequestHeaders(
            req,
            headers.as_ptr(),
            u32::MAX,
            WINHTTP_ADDREQ_FLAG_ADD | WINHTTP_ADDREQ_FLAG_REPLACE,
        );

        let send_ok = WinHttpSendRequest(req, ptr::null(), 0, ptr::null(), 0, 0, 0) != 0
            && WinHttpReceiveResponse(req, ptr::null_mut()) != 0;
        if !send_ok {
            let code = GetLastError();
            WinHttpCloseHandle(req);
            WinHttpCloseHandle(conn);
            WinHttpCloseHandle(session);
            return Err(format!("请求失败（错误码 {code}），请检查网络或更换下载源"));
        }

        let mut status: u32 = 0;
        let mut status_len: u32 = 4;
        WinHttpQueryHeaders(
            req,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            ptr::null(),
            &mut status as *mut u32 as *mut c_void,
            &mut status_len,
            ptr::null_mut(),
        );
        if status != 200 {
            WinHttpCloseHandle(req);
            WinHttpCloseHandle(conn);
            WinHttpCloseHandle(session);
            return Err(format!("服务器返回 HTTP {status}"));
        }

        let mut total: u64 = 0;
        let mut total_len: u32 = 8;
        if WinHttpQueryHeaders(
            req,
            WINHTTP_QUERY_CONTENT_LENGTH | WINHTTP_QUERY_FLAG_NUMBER64,
            ptr::null(),
            &mut total as *mut u64 as *mut c_void,
            &mut total_len,
            ptr::null_mut(),
        ) == 0
        {
            total = 0;
        }
        let total_opt = if total > 0 { Some(total) } else { None };

        let mut out: Vec<u8> = Vec::new();
        let mut buf = vec![0u8; 64 * 1024];
        let mut last_reported = 0u64;
        loop {
            let mut avail: u32 = 0;
            if WinHttpQueryDataAvailable(req, &mut avail) == 0 {
                let code = GetLastError();
                WinHttpCloseHandle(req);
                WinHttpCloseHandle(conn);
                WinHttpCloseHandle(session);
                return Err(format!("读取响应失败（错误码 {code}）"));
            }
            if avail == 0 {
                break;
            }
            let want = avail.min(buf.len() as u32);
            let mut got: u32 = 0;
            if WinHttpReadData(req, buf.as_mut_ptr() as *mut c_void, want, &mut got) == 0 {
                let code = GetLastError();
                WinHttpCloseHandle(req);
                WinHttpCloseHandle(conn);
                WinHttpCloseHandle(session);
                return Err(format!("读取数据失败（错误码 {code}）"));
            }
            if got == 0 {
                break;
            }
            out.extend_from_slice(&buf[..got as usize]);
            if out.len() > max_bytes {
                WinHttpCloseHandle(req);
                WinHttpCloseHandle(conn);
                WinHttpCloseHandle(session);
                return Err("下载内容过大，已中止".into());
            }
            let now_len = out.len() as u64;
            if now_len - last_reported >= 128 * 1024 {
                last_reported = now_len;
                progress(now_len, total_opt);
            }
        }
        progress(out.len() as u64, total_opt);

        WinHttpCloseHandle(req);
        WinHttpCloseHandle(conn);
        WinHttpCloseHandle(session);
        Ok(out)
    }
}

// ---------------- SHA-256 ----------------

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// 计算数据的 SHA-256，返回 64 位小写十六进制字符串。
pub fn sha256_hex(data: &[u8]) -> String {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[i * 4], chunk[i * 4 + 1], chunk[i * 4 + 2], chunk[i * 4 + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut out = String::with_capacity(64);
    for v in h {
        out.push_str(&format!("{v:08x}"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_known_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
    }

    #[test]
    fn version_comparison() {
        assert!(is_newer("V0.0.2", "0.0.1"));
        assert!(is_newer("v1.0.0", "0.9.9"));
        assert!(is_newer("0.0.10", "0.0.9"));
        assert!(!is_newer("V0.0.1", "0.0.1"));
        assert!(!is_newer("v0.0.1", "0.0.2"));
        assert_eq!(normalize_version("V0.0.2"), "0.0.2");
    }

    #[test]
    fn mirror_urls() {
        let orig = "https://github.com/BlackV5/RSTempoHub/releases/download/V0.0.2/RSTempoHub_V0.0.2.exe";
        assert_eq!(mirror_url("direct", "", orig), orig);
        assert_eq!(mirror_url("ghfast", "", orig), format!("https://ghfast.top/{orig}"));
        assert_eq!(mirror_url("gh-proxy", "", orig), format!("https://gh-proxy.org/{orig}"));
        // 镜像源把 Release 中 exe 的原始下载链接整体作为前缀后的路径
        let exe = "https://github.com/BlackV5/RSTempoHub/releases/download/V0.0.5/RSTempoHub_V0.0.5.exe";
        assert_eq!(
            mirror_url("gh-proxy", "", exe),
            "https://gh-proxy.org/https://github.com/BlackV5/RSTempoHub/releases/download/V0.0.5/RSTempoHub_V0.0.5.exe"
        );
        assert_eq!(
            mirror_url("custom", "https://mirror.example/", orig),
            format!("https://mirror.example/{orig}")
        );
        assert_eq!(
            mirror_url("custom", "https://mirror.example/{url}", orig),
            format!("https://mirror.example/{orig}")
        );
        // 自定义源为空时回退为直连
        assert_eq!(mirror_url("custom", "  ", orig), orig);
    }

    #[test]
    fn parse_urls() {
        let (s, h, p, path) = parse_url("https://api.github.com/repos/a/b/releases/latest").unwrap();
        assert!(s);
        assert_eq!(h, "api.github.com");
        assert_eq!(p, 443);
        assert_eq!(path, "/repos/a/b/releases/latest");
        let (s, h, p, path) = parse_url("http://example.com:8080/x?y=1").unwrap();
        assert!(!s);
        assert_eq!(h, "example.com");
        assert_eq!(p, 8080);
        assert_eq!(path, "/x?y=1");
        assert!(parse_url("ftp://example.com/x").is_err());
    }
}
