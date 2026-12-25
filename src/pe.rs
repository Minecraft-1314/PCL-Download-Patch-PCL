//! 最小 PE 版本资源读取：只取 VS_FIXEDFILEINFO 中的文件版本号。
//! 用于显示真实文件版本，以及判断 `.bak` 备份是否与当前 PCL 属于同一版本。

fn u16_at(data: &[u8], off: usize) -> Option<u16> {
    data.get(off..off + 2)
        .map(|s| u16::from_le_bytes([s[0], s[1]]))
}

fn u32_at(data: &[u8], off: usize) -> Option<u32> {
    data.get(off..off + 4)
        .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn rva_to_off(data: &[u8], sec_base: usize, nsec: usize, rva: u32) -> Option<usize> {
    for i in 0..nsec {
        let s = sec_base + i * 40;
        let vsize = u32_at(data, s + 8)?;
        let va = u32_at(data, s + 12)?;
        let raw_size = u32_at(data, s + 16)?;
        let raw_off = u32_at(data, s + 20)?;
        let span = vsize.max(raw_size);
        if rva >= va && rva < va.checked_add(span)? {
            return Some((raw_off as usize).checked_add((rva - va) as usize)?);
        }
    }
    None
}

fn find_id_entry(data: &[u8], dir_off: usize, id: u32) -> Option<usize> {
    let named = u16_at(data, dir_off + 12)? as usize;
    let ids = u16_at(data, dir_off + 14)? as usize;
    let base = dir_off + 16;
    for i in named..named.checked_add(ids)? {
        let e = base.checked_add(i.checked_mul(8)?)?;
        if u32_at(data, e)? == id {
            return Some(e);
        }
    }
    None
}

/// 返回文件版本 (major, minor, build, revision)；解析失败返回 None。
pub fn file_version(data: &[u8]) -> Option<(u16, u16, u16, u16)> {
    if data.len() < 0x40 || &data[..2] != b"MZ" {
        return None;
    }
    let pe = u32_at(data, 0x3c)? as usize;
    if data.get(pe..pe + 4)? != b"PE\0\0" {
        return None;
    }
    let coff = pe + 4;
    let nsec = u16_at(data, coff + 2)? as usize;
    let opt_size = u16_at(data, coff + 16)? as usize;
    let opt = coff + 20;
    let magic = u16_at(data, opt)?;
    let dd = match magic {
        0x10b => opt + 96,
        0x20b => opt + 112,
        _ => return None,
    };
    let res_rva = u32_at(data, dd + 16)?;
    if res_rva == 0 {
        return None;
    }
    let sec_base = opt + opt_size;
    let res_off = rva_to_off(data, sec_base, nsec, res_rva)?;

    // 资源树：类型(16=RT_VERSION) → 名称 → 语言 → IMAGE_RESOURCE_DATA_ENTRY
    let type_entry = find_id_entry(data, res_off, 16)?;
    let mut target = u32_at(data, type_entry + 4)?;
    loop {
        if target & 0x8000_0000 == 0 {
            break;
        }
        let dir = res_off.checked_add((target & 0x7fff_ffff) as usize)?;
        let named = u16_at(data, dir + 12)? as usize;
        let ids = u16_at(data, dir + 14)? as usize;
        if named.checked_add(ids)? == 0 {
            return None;
        }
        // 取第一个子项（名称/语言 ID 不限）
        target = u32_at(data, dir + 16 + 4)?;
    }
    let entry = res_off.checked_add(target as usize)?;
    let rva = u32_at(data, entry)?;
    let size = u32_at(data, entry + 4)? as usize;
    let ver_off = rva_to_off(data, sec_base, nsec, rva)?;
    let end = ver_off.checked_add(size)?;
    if end > data.len() || size < 16 {
        return None;
    }
    // VS_VERSION_INFO 的 szKey 之后是 4 字节对齐的 VS_FIXEDFILEINFO
    let mut p = ver_off;
    while p + 16 <= end {
        if u32_at(data, p)? == 0xFEEF04BD {
            let ms = u32_at(data, p + 8)?;
            let ls = u32_at(data, p + 12)?;
            return Some((
                (ms >> 16) as u16,
                (ms & 0xffff) as u16,
                (ls >> 16) as u16,
                (ls & 0xffff) as u16,
            ));
        }
        p += 4;
    }
    None
}

pub fn version_string(data: &[u8]) -> Option<String> {
    file_version(data).map(|(a, b, c, d)| format!("{}.{}.{}.{}", a, b, c, d))
}
