//! 补丁记录与更新检测：记录上次打补丁后目标文件的 SHA-256，
//! 下次运行时可发现 PCL 已被官方更新/替换，并提示重新打补丁。

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// 完整 SHA-256（标准 FIPS 180-4 实现，无外部依赖）。
pub fn sha256_hex(data: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let digest = sha256(data);
    let mut s = String::with_capacity(64);
    for b in digest {
        s.push(HEX[(b >> 4) as usize] as char);
        s.push(HEX[(b & 0x0f) as usize] as char);
    }
    s
}

fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];

    // 填充：0x80 + 0x00.. 到 56 mod 64 + 64 位大端长度。
    let mut msg = Vec::with_capacity(data.len() + 72);
    msg.extend_from_slice(data);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&((data.len() as u64).wrapping_mul(8)).to_be_bytes());

    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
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

    let mut out = [0u8; 32];
    for (i, v) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&v.to_be_bytes());
    }
    out
}

/// 上次打补丁时记录的信息（纯文本 key=value，无 JSON 依赖）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatchRecord {
    pub tool_version: String,
    pub mode: String,
    pub file_version: String,
    pub original_sha256: String,
    pub patched_sha256: String,
    pub patched_at: u64,
}

pub fn record_path(exe: &Path) -> PathBuf {
    let mut s = exe.as_os_str().to_os_string();
    s.push(".patch.json");
    PathBuf::from(s)
}

fn serialize(rec: &PatchRecord) -> String {
    format!(
        "tool_version={}\nmode={}\nfile_version={}\noriginal_sha256={}\npatched_sha256={}\npatched_at={}\n",
        rec.tool_version,
        rec.mode,
        rec.file_version.replace('\n', " "),
        rec.original_sha256,
        rec.patched_sha256,
        rec.patched_at
    )
}

fn parse(text: &str) -> Option<PatchRecord> {
    let mut tool_version = String::new();
    let mut mode = String::new();
    let mut file_version = String::new();
    let mut original_sha256 = String::new();
    let mut patched_sha256 = String::new();
    let mut patched_at: u64 = 0;
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim();
        match key.trim() {
            "tool_version" => tool_version = value.to_string(),
            "mode" => mode = value.to_string(),
            "file_version" => file_version = value.to_string(),
            "original_sha256" => original_sha256 = value.to_ascii_lowercase(),
            "patched_sha256" => patched_sha256 = value.to_ascii_lowercase(),
            "patched_at" => patched_at = value.parse().unwrap_or(0),
            _ => {}
        }
    }
    if patched_sha256.len() != 64 || !patched_sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some(PatchRecord {
        tool_version,
        mode,
        file_version,
        original_sha256,
        patched_sha256,
        patched_at,
    })
}

/// 读取补丁记录；不存在或内容无效时返回 None。
pub fn read_record(exe: &Path) -> Option<PatchRecord> {
    let bytes = fs::read(record_path(exe)).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    parse(&text)
}

/// 原子写入补丁记录。
pub fn write_record(exe: &Path, rec: &PatchRecord) -> io::Result<()> {
    crate::write_atomic(&record_path(exe), serialize(rec).as_bytes())
}

/// 删除补丁记录（不存在视为成功）。
pub fn clear_record(exe: &Path) -> io::Result<()> {
    match fs::remove_file(record_path(exe)) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

/// 读取记录并与当前文件哈希比较；返回 (记录, 是否一致)。
/// 无记录或记录无效时返回 None。
pub fn record_status(exe: &Path, data: &[u8]) -> Option<(PatchRecord, bool)> {
    let rec = read_record(exe)?;
    let current = sha256_hex(data);
    let matches = rec.patched_sha256.eq_ignore_ascii_case(&current);
    Some((rec, matches))
}

/// 若 `.bak` 存在、是 PCL 且其 PE 文件版本与当前文件不同，返回 (备份版本, 当前版本)。
/// 用于在还没有补丁记录时（旧工具用户）发现 PCL 更新。
pub fn backup_version_change(exe: &Path, data: &[u8]) -> Option<(String, String)> {
    let bak = fs::read(crate::backup_path(exe)).ok()?;
    if !crate::identify(&bak).is_pcl {
        return None;
    }
    let current = crate::pe::version_string(data)?;
    let old = crate::pe::version_string(&bak)?;
    if old != current {
        Some((old, current))
    } else {
        None
    }
}
