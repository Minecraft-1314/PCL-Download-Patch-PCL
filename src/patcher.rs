
use crate::meta::CliImage;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointState {
    Pending,
    Done,
    DoneLegacy,
    NotApplicable,
    Changed,
}

impl PointState {
    pub fn is_done(self) -> bool {
        matches!(self, PointState::Done | PointState::DoneLegacy)
    }
}

#[derive(Clone)]
pub struct PointResult {
    pub name: &'static str,
    pub state: PointState,
    pub code_off: usize,
    pub positions: Vec<usize>,
    pub code_len: usize,
}

pub struct ScanResult {
    pub points: Vec<PointResult>,
    pub v1_set: bool,
    /// 2.99.2.0 及以后：下载限制由 PCL.ModSecret::get_HasDeveloperKey() 统一门控，
    /// 旧 UI 补丁点不再需要，只需让门控方法恒返回 true。
    pub gate_mode: bool,
}

pub struct Pattern {
    pub b: Vec<u8>,
    pub m: Vec<u8>,
}

fn pat(spec: &str) -> Pattern {
    let mut b = Vec::new();
    let mut m = Vec::new();
    for piece in spec.split_whitespace() {
        if piece == "??" {
            b.push(0);
            m.push(0);
        } else {
            b.push(u8::from_str_radix(piece, 16).expect("bad pattern byte"));
            m.push(1);
        }
    }
    Pattern { b, m }
}

fn matches_at(data: &[u8], p: &Pattern) -> bool {
    if data.len() < p.b.len() {
        return false;
    }
    (0..p.b.len()).all(|i| p.m[i] == 0 || data[i] == p.b[i])
}

fn find_all(code: &[u8], p: &Pattern) -> Vec<usize> {
    let mut out = Vec::new();
    if code.len() < p.b.len() {
        return out;
    }
    for i in 0..=code.len() - p.b.len() {
        if matches_at(&code[i..], p) {
            out.push(i);
        }
    }
    out
}

const NS: &str = "PCL";

struct Located {
    code_off: usize,
    code: Vec<u8>,
}

fn locate_method<'a>(
    img: &'a CliImage,
    ty: &str,
    method: &str,
) -> Option<Located> {
    let (_, rva) = img.find_method(NS, ty, method)?;
    let (code_off, code) = img.method_il(rva)?;
    Some(Located { code_off, code })
}

fn p1_orig() -> Pattern {
    pat("72 ?? ?? ?? 70 7e ?? ?? ?? 04 2c 07 7e ?? ?? ?? 04 2b 16 7e ?? ?? ?? 04 fe 06 ?? ?? ?? 06 73 ?? ?? ?? 0a 25 80 ?? ?? ?? 04 14 18 73 ?? ?? ?? 0a")
}

fn p1_legacy() -> Pattern {
    pat("7e ?? ?? ?? 04 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00")
}

fn p1_embedded() -> Pattern {
    pat("7e ?? ?? ?? 04 2b 29 ?? ?? ?? 2c 07 7e ?? ?? ?? 04 2b 16 7e ?? ?? ?? 04 fe 06 ?? ?? ?? 06 73 ?? ?? ?? 0a 25 80 ?? ?? ?? 04 14 18 73 ?? ?? ?? 0a")
}

fn p2_orig() -> Pattern {
    pat("02 28 ?? ?? ?? 06 02 16 7d ?? ?? ?? 04 02 28 ?? ?? ?? 06 02 6f ?? ?? ?? 06 18 6f ?? ?? ?? 0a 02 6f ?? ?? ?? 06 18 6f ?? ?? ?? 0a 02 18 7d ?? ?? ?? 04 02 6f ?? ?? ?? 06 17 6f ?? ?? ?? 06 2a")
}

fn p2_new() -> Pattern {
    pat("02 28 ?? ?? ?? 06 02 16 7d ?? ?? ?? 04 02 28 ?? ?? ?? 06 02 6f ?? ?? ?? 06 16 6f ?? ?? ?? 0a 02 6f ?? ?? ?? 06 16 6f ?? ?? ?? 0a 02 16 7d ?? ?? ?? 04 02 6f ?? ?? ?? 06 17 6f ?? ?? ?? 06 2a")
}

fn p3_orig() -> Pattern {
    pat("28 ?? ?? ?? 06 2d 04 17 0a 2b 02 19 0a 06")
}
fn p3_new() -> Pattern {
    pat("28 ?? ?? ?? 06 2d 04 18 0a 2b 02 19 0a 06")
}

fn p4_orig() -> Pattern {
    pat("18 0a 02 6f ?? ?? ?? 06 6f ?? ?? ?? 0a 06 2e")
}
fn p4_new() -> Pattern {
    pat("16 0a 02 6f ?? ?? ?? 06 6f ?? ?? ?? 0a 06 2e")
}

fn p5_orig() -> Pattern {
    pat("02 6f ?? ?? ?? 06 03 18 26 26 18 6f ?? ?? ?? 0a 2a")
}
fn p5_new() -> Pattern {
    pat("02 6f ?? ?? ?? 06 03 18 26 26 16 6f ?? ?? ?? 0a 2a")
}

fn p6_orig() -> Pattern {
    pat("72 ?? ?? ?? 70 6f ?? ?? ?? 0a 02 6f ?? ?? ?? 06 18 6f ?? ?? ?? 0a 2b ??")
}
fn p6_new() -> Pattern {
    pat("72 ?? ?? ?? 70 6f ?? ?? ?? 0a 02 6f ?? ?? ?? 06 16 6f ?? ?? ?? 0a 2b ??")
}

fn p1_ldstr_token(img: &CliImage) -> Option<u32> {
    img.find_us_token(|s| s == "关闭下载")
}

fn p1_dl_field_token(img: &CliImage) -> Option<u32> {
    img.find_field_token(NS, "ModDownload", "DlClientListLoader")
}

/// 2.99.2.0+ 下载限制门控点名称。
const GATE_POINT: &str = "DeveloperKeyGate";

struct GateLocated {
    rid: u32,
    code_off: usize,
    code: Vec<u8>,
}

fn gate_il(img: &CliImage, rid: u32, rva: u32) -> Option<GateLocated> {
    let (code_off, code) = img.method_il(rva)?;
    Some(GateLocated {
        rid,
        code_off,
        code,
    })
}

/// 定位门控方法（PCL.ModSecret::get_HasDeveloperKey）。
/// 依次按“类型名+方法名”“任意类型的同名方法”“LoaderInit 调用点启发式”查找，
/// 尽可能降低后续版本重命名类型/改动布局带来的失配。
fn locate_gate(img: &CliImage) -> Option<GateLocated> {
    if let Some((rid, rva)) = img.find_method(NS, "ModSecret", "get_HasDeveloperKey") {
        if let Some(g) = gate_il(img, rid, rva) {
            return Some(g);
        }
    }
    if let Some((rid, rva)) = img.find_method_any(NS, "get_HasDeveloperKey") {
        if let Some(g) = gate_il(img, rid, rva) {
            return Some(g);
        }
    }
    gate_from_loader_init(img)
}

/// 启发式兜底：在 PageDownloadInstall.LoaderInit 中、限制文案之前
/// 查找 `call <MethodDef>` 后紧跟条件分支的候选，优先取 get_ 开头的属性 getter。
fn gate_from_loader_init(img: &CliImage) -> Option<GateLocated> {
    let loader = locate_method(img, "PageDownloadInstall", "LoaderInit")?;
    let code = &loader.code;
    let str_tok = p1_ldstr_token(img)?;
    let str_pat = pat(&format!(
        "72 {:02x} {:02x} {:02x} 70",
        str_tok & 0xFF,
        (str_tok >> 8) & 0xFF,
        (str_tok >> 16) & 0xFF
    ));
    let str_pos = *find_all(code, &str_pat).first()?;
    let mut candidates: Vec<u32> = Vec::new();
    let mut i = 0usize;
    while i + 6 <= str_pos {
        if code[i] == 0x28 {
            let tok = u32::from_le_bytes([code[i + 1], code[i + 2], code[i + 3], code[i + 4]]);
            if (tok >> 24) == 0x06 {
                let rid = tok & 0x00FF_FFFF;
                if rid > 0 {
                    let next = code[i + 5];
                    let cond_branch =
                        (0x2C..=0x37).contains(&next) || (0x39..=0x45).contains(&next);
                    if cond_branch {
                        candidates.push(rid);
                    }
                }
            }
        }
        i += 1;
    }
    let mut pick: Option<u32> = None;
    for &rid in &candidates {
        if img.method_row(rid).map(|m| m.name.as_str()) == Some("get_HasDeveloperKey") {
            pick = Some(rid);
            break;
        }
    }
    if pick.is_none() {
        for &rid in &candidates {
            if let Some(m) = img.method_row(rid) {
                if m.name.starts_with("get_") {
                    pick = Some(rid);
                    break;
                }
            }
        }
    }
    let rid = pick?;
    let rva = img.method_row(rid)?.rva;
    gate_il(img, rid, rva)
}

fn scan_gate(img: &CliImage) -> Option<PointResult> {
    let g = locate_gate(img)?;
    let done = g.code.len() >= 2 && g.code[0] == 0x17 && g.code[1] == 0x2a;
    Some(PointResult {
        name: GATE_POINT,
        state: if done {
            PointState::Done
        } else {
            PointState::Pending
        },
        code_off: g.code_off,
        positions: vec![0],
        code_len: g.code.len(),
    })
}

fn p2_install_token(img: &CliImage) -> Option<u32> {
    let (rid, _) = img.find_method(NS, "PageDownloadLeft", "get_ItemInstall")?;
    Some(img.method_token(rid))
}

fn p2_mod_token(img: &CliImage) -> Option<u32> {
    let (rid, _) = img.find_method(NS, "PageDownloadLeft", "get_ItemMod")?;
    Some(img.method_token(rid))
}

fn scan_point(
    img: &CliImage,
    name: &'static str,
    ty: &str,
    method: &str,
    orig: &Pattern,
    new: &Pattern,
) -> PointResult {
    let miss = PointResult {
        name,
        state: PointState::NotApplicable,
        code_off: 0,
        positions: Vec::new(),
        code_len: 0,
    };
    let located = match locate_method(img, ty, method) {
        Some(l) => l,
        None => return miss,
    };
    let o = find_all(&located.code, orig);
    let n = find_all(&located.code, new);
    let (state, positions) = if !o.is_empty() {
        (PointState::Pending, o)
    } else if !n.is_empty() {
        (PointState::Done, n)
    } else {
        (PointState::NotApplicable, Vec::new())
    };
    PointResult {
        name,
        state,
        code_off: located.code_off,
        positions,
        code_len: located.code.len(),
    }
}

pub fn scan(img: &CliImage) -> ScanResult {
    let mut points = Vec::new();

    let p1 = {
        let miss = PointResult {
            name: "LoaderInit",
            state: PointState::NotApplicable,
            code_off: 0,
            positions: Vec::new(),
            code_len: 0,
            };
        match locate_method(img, "PageDownloadInstall", "LoaderInit") {
            None => miss,
            Some(l) => {
                let o = find_all(&l.code, &p1_orig());
                let n = find_all(&l.code, &p1_embedded());
                let legacy = find_all(&l.code, &p1_legacy());
                let state = if !o.is_empty() {
                    PointState::Pending
                } else if !n.is_empty() {
                    PointState::Done
                } else if !legacy.is_empty() {
                    PointState::DoneLegacy
                } else {
                    PointState::Changed
                };
                let positions = if !o.is_empty() {
                    o
                } else if !n.is_empty() {
                    n
                } else {
                    legacy
                };
                PointResult {
                    name: "LoaderInit",
                    state,
                    code_off: l.code_off,
                    positions,
                    code_len: l.code.len(),
                            }
            }
        }
    };
    points.push(p1);

    let p2 = scan_point(
        img,
        "PageDownloadLeftCtor",
        "PageDownloadLeft",
        ".ctor",
        &p2_orig(),
        &p2_new(),
    );
    let v1_set = matches!(
        p2.state,
        PointState::Pending | PointState::Done
    );
    points.push(p2);

    let others: [(&'static str, &str, &str, Pattern, Pattern); 4] = [
        ("LaunchButtons", "PageLaunchLeft", "RefreshButtonsUI", p3_orig(), p3_new()),
        ("ModDisabledDownload", "PageInstanceModDisabled", "BtnDownload_Loaded", p4_orig(), p4_new()),
        ("ResourceSearchButton", "PageResource", "set_PageType", p5_orig(), p5_new()),
        ("EmptyListDownload", "PageSelectRight", "McInstanceListUI", p6_orig(), p6_new()),
    ];
    for (name, ty, method, orig, new) in others {
        let mut r = scan_point(img, name, ty, method, &orig, &new);
        if !v1_set {
            r.state = PointState::NotApplicable;
        }
        points.push(r);
    }

    points.push(scan_p7(img));

    let gate = scan_gate(img);
    let gate_mode = gate.is_some();
    if gate_mode {
        // 2.99.2.0+ 官方界面由设置驱动，旧 UI 补丁点不再需要；
        // LoaderInit / ModpackInstallButton 仅保留用于识别并清理旧补丁留下的痕迹。
        for p in &mut points {
            if p.name != "LoaderInit" && p.name != "ModpackInstallButton" {
                p.state = PointState::NotApplicable;
                p.positions.clear();
            }
        }
    }
    if let Some(g) = gate {
        points.push(g);
    }
    let v1_set = v1_set && !gate_mode;

    ScanResult {
        points,
        v1_set,
        gate_mode,
    }
}

fn scan_p7(img: &CliImage) -> PointResult {
    let miss = PointResult {
        name: "ModpackInstallButton",
        state: PointState::NotApplicable,
        code_off: 0,
        positions: Vec::new(),
        code_len: 0,
    };
    let located = match locate_method(img, "PageSelectLeft", "McFolderListUI") {
        Some(l) => l,
        None => return miss,
    };
    let code = &located.code;
    let tip_tok = match img
        .find_us_token(|s| s == "在当前选择的 Minecraft 文件夹下安装整合包")
    {
        Some(t) => t,
        None => return miss,
    };
    let tip_pat = pat(&format!(
        "72 {:02x} {:02x} {:02x} 70",
        tip_tok & 0xFF,
        (tip_tok >> 8) & 0xFF,
        (tip_tok >> 16) & 0xFF
    ));
    if find_all(code, &tip_pat).len() != 1 {
        return miss;
    }
    let orig = pat("7e ?? ?? ?? 04 6f ?? ?? ?? 06 6f ?? ?? ?? 0a 73 ?? ?? ?? 0a 25 23 00 00 00 00 00 00 24 40 6f ?? ?? ?? 0a 25 16 6f ?? ?? ?? 0a 6f ?? ?? ?? 0a 26");
    let done = pat("7e ?? ?? ?? 04 6f ?? ?? ?? 06 6f ?? ?? ?? 0a 07 6f ?? ?? ?? 0a 26 2b 03 ?? ?? ?? 2b 03 ?? ?? ?? 2b 03 ?? ?? ?? 00 00 00 00 00 00 00 00 00 00 00");
    let o = find_all(code, &orig);
    let n = find_all(code, &done);
    if !n.is_empty() {
        return PointResult {
            name: "ModpackInstallButton",
            state: PointState::Done,
            code_off: located.code_off,
            positions: n,
            code_len: code.len(),
        };
    }
    if o.is_empty() {
        return PointResult {
            name: "ModpackInstallButton",
            state: PointState::NotApplicable,
            code_off: located.code_off,
            positions: Vec::new(),
            code_len: code.len(),
        };
    }
    // 语义判定：按钮是否已经加入 PanList（2.99.2.0 官方已保留该按钮，不再需要借用 spacer 槽位）。
    // 官方在提示文案与 spacer 块之间存在 `callvirt UIElementCollection::Add`。
    let tip_pos = find_all(code, &tip_pat)[0];
    let added = match img.find_memberref_token("UIElementCollection", "Add") {
        Some(tok) => {
            let tb = tok.to_le_bytes();
            let add_pat = pat(&format!(
                "6f {:02x} {:02x} {:02x} {:02x}",
                tb[0], tb[1], tb[2], tb[3]
            ));
            o.iter().any(|&sp| {
                sp > tip_pos && !find_all(&code[tip_pos..sp], &add_pat).is_empty()
            })
        }
        None => false,
    };
    PointResult {
        name: "ModpackInstallButton",
        state: if added {
            PointState::NotApplicable
        } else {
            PointState::Pending
        },
        code_off: located.code_off,
        positions: if added { Vec::new() } else { o },
        code_len: code.len(),
    }
}

fn point<'a>(scan: &'a ScanResult, name: &str) -> &'a PointResult {
    scan.points.iter().find(|p| p.name == name).expect("point")
}

/// 门控模式下是否存在需要清理的旧补丁痕迹（LoaderInit 跳转块 / 整合包按钮误改块）。
pub fn needs_cleanup(scan: &ScanResult) -> bool {
    scan.gate_mode
        && scan.points.iter().any(|p| {
            matches!(p.name, "LoaderInit" | "ModpackInstallButton")
                && p.state == PointState::Done
        })
}

pub fn state_of(scan: &ScanResult) -> crate::PatchState {
    let mut pending = false;
    let mut done = false;
    for p in &scan.points {
        // 门控模式下 LoaderInit 交由门控接管，其旧补丁状态不参与判定。
        if scan.gate_mode && p.name == "LoaderInit" {
            continue;
        }
        match p.state {
            PointState::Pending => pending = true,
            PointState::Done | PointState::DoneLegacy => done = true,
            PointState::Changed => return crate::PatchState::Unknown,
            PointState::NotApplicable => {}
        }
    }
    if pending && done {
        crate::PatchState::Partial
    } else if pending {
        crate::PatchState::Restricted
    } else if done {
        crate::PatchState::Patched
    } else {
        crate::PatchState::Unknown
    }
}

/// 旧式（2.99.0.x / 部分 2.99.1.x）补丁点的应用逻辑。
fn apply_legacy(
    img: &mut CliImage,
    scan: &ScanResult,
    skip_loader_init: bool,
) -> Result<(), String> {
    {
        let p = point(scan, "LoaderInit");
        if p.state == PointState::Pending && !skip_loader_init {
            let dl = p1_dl_field_token(img).ok_or("未找到 DlClientListLoader 字段")?;
            for &pos in &p.positions {
                let start = p.code_off + pos;
                let orig: Vec<u8> = img.data[start..start + 48].to_vec();
                let mut blk = [0u8; 48];
                blk[0] = 0x7e;
                blk[1..4].copy_from_slice(&dl.to_le_bytes()[..3]);
                blk[4] = 0x04;
                blk[5] = 0x2b;
                blk[6] = 0x29;
                blk[7..48].copy_from_slice(&orig[7..48]);
                img.data[start..start + 48].copy_from_slice(&blk);
            }
        }
    }
    {
        let p = point(scan, "PageDownloadLeftCtor");
        if p.state == PointState::Pending {
            let tok = p2_install_token(img).ok_or("未找到 get_ItemInstall 方法")?;
            for &pos in &p.positions {
                let start = p.code_off + pos;
                img.data[start + 25] = 0x16;
                img.data[start + 37] = 0x16;
                img.data[start + 44] = 0x16;
                img.data[start + 52..start + 56].copy_from_slice(&tok.to_le_bytes());
            }
        }
    }
    static SITES: [(&str, usize, u8); 4] = [
        ("LaunchButtons", 7, 0x18),
        ("ModDisabledDownload", 0, 0x16),
        ("ResourceSearchButton", 10, 0x16),
        ("EmptyListDownload", 16, 0x16),
    ];
    for (name, off, val) in SITES {
        let p = point(scan, name);
        if p.state == PointState::Pending {
            for &pos in &p.positions {
                let start = p.code_off + pos;
                img.data[start + off] = val;
            }
        }
    }
    {
        let p = point(scan, "ModpackInstallButton");
        if p.state == PointState::Pending {
            let newobj_tok = img
                .find_memberref_token("FrameworkElement", ".ctor")
                .ok_or("未找到 FrameworkElement..ctor")?;
            let set_h = img
                .find_memberref_token("FrameworkElement", "set_Height")
                .ok_or("未找到 FrameworkElement.set_Height")?;
            let set_ihv = img
                .find_memberref_token("UIElement", "set_IsHitTestVisible")
                .ok_or("未找到 UIElement.set_IsHitTestVisible")?;
            for &pos in &p.positions {
                let start = p.code_off + pos;
                let c = &img.data[start..start + 48];
                let mut blk = [0u8; 48];
                blk[0..15].copy_from_slice(&c[0..15]);
                blk[15] = 0x07;
                blk[16..21].copy_from_slice(&c[42..47]);
                blk[21] = 0x26;
                blk[22] = 0x2b;
                blk[23] = 0x03;
                blk[24..27].copy_from_slice(&newobj_tok.to_le_bytes()[..3]);
                blk[27] = 0x2b;
                blk[28] = 0x03;
                blk[29..32].copy_from_slice(&set_h.to_le_bytes()[..3]);
                blk[32] = 0x2b;
                blk[33] = 0x03;
                blk[34..37].copy_from_slice(&set_ihv.to_le_bytes()[..3]);
                img.data[start..start + 48].copy_from_slice(&blk);
            }
        }
    }
    Ok(())
}

pub fn apply(img: &mut CliImage, scan_result: &ScanResult) -> Result<(), String> {
    if !scan_result.gate_mode {
        return apply_legacy(img, scan_result, false);
    }
    // 1) 旧工具写入的 LoaderInit 数据跳转块在门控模式下已无意义，还原为官方原样
    let p1 = point(scan_result, "LoaderInit").clone();
    if p1.state == PointState::Done {
        restore_loader_init(img, &p1)?;
    }
    // 2) 旧工具在 2.99.2.0 误改的整合包按钮槽位必须还原（否则重复 Add 触发运行时异常）
    let p7 = point(scan_result, "ModpackInstallButton").clone();
    if p7.state == PointState::Done {
        restore_modpack_button(img, &p7)?;
    }
    // 3) 重新扫描（还原后状态变化），再写入门控并应用仍然需要的旧点（通常没有）
    let fresh = crate::patcher::scan(img);
    let gate = point(&fresh, GATE_POINT).clone();
    if gate.state == PointState::Pending {
        apply_gate(img, &gate)?;
    }
    apply_legacy(img, &fresh, true)?;
    Ok(())
}

fn apply_gate(img: &mut CliImage, p: &PointResult) -> Result<(), String> {
    if p.code_len < 2 || p.code_off + 2 > img.data.len() {
        return Err("门控方法长度不足，无法写入".into());
    }
    img.data[p.code_off] = 0x17; // ldc.i4.1
    img.data[p.code_off + 1] = 0x2a; // ret
    Ok(())
}

fn restore_loader_init(img: &mut CliImage, p: &PointResult) -> Result<(), String> {
    let ldstr = p1_ldstr_token(img).ok_or("未找到限制提示文案字符串")?;
    for &pos in &p.positions {
        let start = p.code_off + pos;
        let data_area_start = start + 7;
        let stsfld_at = data_area_start + 29;
        if stsfld_at >= img.data.len() || img.data[stsfld_at] != 0x80 {
            return Err("嵌入式数据区校验失败，已拒绝还原".into());
        }
        let a0 = img.data[stsfld_at + 1];
        let mut blk = [0u8; 48];
        blk[0] = 0x72;
        blk[1..4].copy_from_slice(&(ldstr & 0x00FF_FFFF).to_le_bytes()[..3]);
        blk[4] = 0x70;
        blk[5] = 0x7e;
        blk[6] = a0;
        blk[7..48].copy_from_slice(&img.data[data_area_start..data_area_start + 41]);
        img.data[start..start + 48].copy_from_slice(&blk);
    }
    Ok(())
}

fn restore_modpack_button(img: &mut CliImage, p: &PointResult) -> Result<(), String> {
    let newobj_tok = img
        .find_memberref_token("FrameworkElement", ".ctor")
        .ok_or("未找到 FrameworkElement..ctor")?;
    let set_h = img
        .find_memberref_token("FrameworkElement", "set_Height")
        .ok_or("未找到 FrameworkElement.set_Height")?;
    let set_ihv = img
        .find_memberref_token("UIElement", "set_IsHitTestVisible")
        .ok_or("未找到 UIElement.set_IsHitTestVisible")?;
    let add_tok = img
        .find_memberref_token("UIElementCollection", "Add")
        .ok_or("未找到 UIElementCollection.Add")?;
    for &pos in &p.positions {
        let start = p.code_off + pos;
        let mut blk = [0u8; 48];
        blk[0..15].copy_from_slice(&img.data[start..start + 15]);
        blk[15] = 0x73;
        blk[16..20].copy_from_slice(&newobj_tok.to_le_bytes());
        blk[20] = 0x25;
        blk[21..30].copy_from_slice(&[0x23, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x24, 0x40]);
        blk[30] = 0x6f;
        blk[31..35].copy_from_slice(&set_h.to_le_bytes());
        blk[35] = 0x25;
        blk[36] = 0x16;
        blk[37] = 0x6f;
        blk[38..42].copy_from_slice(&set_ihv.to_le_bytes());
        blk[42] = 0x6f;
        blk[43..47].copy_from_slice(&add_tok.to_le_bytes());
        blk[47] = 0x26;
        img.data[start..start + 48].copy_from_slice(&blk);
    }
    Ok(())
}

pub fn restore(img: &mut CliImage, scan: &ScanResult) -> Result<(), String> {
    restore_with_backup(img, scan, None)
}

pub fn restore_with_backup(
    img: &mut CliImage,
    scan: &ScanResult,
    backup: Option<&CliImage>,
) -> Result<(), String> {
    {
        let p = point(scan, "LoaderInit");
        if p.state == PointState::Done {
            restore_loader_init(img, p)?;
        } else if p.state == PointState::DoneLegacy {
            return Err("该文件由 0.2.0 旧版工具打补丁，无法无损还原：请用 .bak 备份覆盖或重新安装官方原版".into());
        }
    }
    {
        let p = point(scan, "PageDownloadLeftCtor");
        if p.state == PointState::Done {
            let tok = p2_mod_token(img).ok_or("未找到 get_ItemMod 方法")?;
            for &pos in &p.positions {
                let start = p.code_off + pos;
                img.data[start + 25] = 0x18;
                img.data[start + 37] = 0x18;
                img.data[start + 44] = 0x18;
                img.data[start + 52..start + 56].copy_from_slice(&tok.to_le_bytes());
            }
        }
    }
    static SITES: [(&str, usize, u8); 4] = [
        ("LaunchButtons", 7, 0x17),
        ("ModDisabledDownload", 0, 0x18),
        ("ResourceSearchButton", 10, 0x18),
        ("EmptyListDownload", 16, 0x18),
    ];
    for (name, off, val) in SITES {
        let p = point(scan, name);
        if p.state == PointState::Done {
            for &pos in &p.positions {
                let start = p.code_off + pos;
                img.data[start + off] = val;
            }
        }
    }
    {
        let p = point(scan, "ModpackInstallButton");
        if p.state == PointState::Done {
            restore_modpack_button(img, p)?;
        }
    }
    if scan.gate_mode {
        let p = point(scan, GATE_POINT);
        if p.state == PointState::Done {
            restore_gate(img, p, backup)?;
        }
    }
    Ok(())
}

fn restore_gate(
    img: &mut CliImage,
    p: &PointResult,
    backup: Option<&CliImage>,
) -> Result<(), String> {
    let len = p.code_len;
    if len < 2 || p.code_off + len > img.data.len() {
        return Err("门控方法越界，无法还原".into());
    }
    let cur = img.data[p.code_off..p.code_off + len].to_vec();
    // 1) 优先用 .bak 备份中同一方法的原始字节整体还原（要求首 2 字节之外完全一致）
    if let Some(b) = backup {
        if let Some(bg) = locate_gate(b) {
            if bg.code.len() == len
                && cur.len() >= 2
                && cur[2..] == bg.code[2..]
                && !(bg.code[0] == 0x17 && bg.code[1] == 0x2a)
            {
                img.data[p.code_off..p.code_off + len].copy_from_slice(&bg.code);
                return Ok(());
            }
        }
    }
    // 2) 无备份时按 VB 静态缓存字段 token 重建首条 ldsfld 指令：
    //    原指令 7E <token 4字节>；补丁覆盖 7E t0 为 17 2A，其余字节 cur[2..] 仍在。
    let g = match locate_gate(img) {
        Some(g) => g,
        None => return Err("无法定位门控方法".into()),
    };
    let init_tok = img
        .type_of_method(g.rid)
        .and_then(|t| {
            (t.field_start..t.field_end).find_map(|rid| {
                let f = img.fields.get(rid.saturating_sub(1) as usize)?;
                let tok = 0x0400_0000u32 | rid;
                let tb = tok.to_le_bytes();
                if tb[1] == cur[2]
                    && tb[2] == cur[3]
                    && tb[3] == cur[4]
                    && f.name.ends_with("$Init")
                {
                    Some(tok)
                } else {
                    None
                }
            })
        });
    if let Some(tok) = init_tok {
        img.data[p.code_off] = 0x7e;
        img.data[p.code_off + 1] = tok as u8;
        return Ok(());
    }
    Err("无法还原门控方法：缺少可用备份且无法按元数据重建（请用 .bak 备份覆盖或重新安装官方原版）".into())
}

pub fn pat_for_test(spec: &str) -> Pattern {
    pat(spec)
}
