use pcl_download_patch::record::{
    backup_version_change, clear_record, read_record, record_path, record_status, sha256_hex,
    write_record, PatchRecord,
};
use std::fs;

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
        sha256_hex(b"The quick brown fox jumps over the lazy dog"),
        "d7a8fbb307d7809469ca9abcb0082e4f8d5651e46d3cdb762d02d0bf37c9e592"
    );
    // 跨多个 64 字节块（1000000 个 'a'）
    let long = vec![b'a'; 1_000_000];
    assert_eq!(
        sha256_hex(&long),
        "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
    );
}

#[test]
fn record_roundtrip_and_status() {
    let dir = std::env::temp_dir().join(format!("pclpatch-rec-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let exe = dir.join("Plain Craft Launcher 2.exe");
    let patched = b"patched bytes";
    let original = b"original bytes";
    let rec = PatchRecord {
        tool_version: "0.3.0".to_string(),
        mode: "gate".to_string(),
        file_version: "2.99.2.0".to_string(),
        original_sha256: sha256_hex(original),
        patched_sha256: sha256_hex(patched),
        patched_at: 1_798_000_000,
    };
    write_record(&exe, &rec).unwrap();
    assert_eq!(
        record_path(&exe),
        dir.join("Plain Craft Launcher 2.exe.patch.json")
    );
    assert_eq!(read_record(&exe), Some(rec.clone()));

    // 文件未变 → 一致
    let (got, matches) = record_status(&exe, patched).unwrap();
    assert!(matches);
    assert_eq!(got.patched_sha256, rec.patched_sha256);

    // 模拟 PCL 更新为另一个文件 → 哈希不一致
    let (_, matches) = record_status(&exe, original).unwrap();
    assert!(!matches);

    clear_record(&exe).unwrap();
    assert_eq!(read_record(&exe), None);
    assert_eq!(record_status(&exe, patched), None);
    // 重复删除不报错
    clear_record(&exe).unwrap();
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn record_parse_is_tolerant_and_validates_hash() {
    let dir = std::env::temp_dir().join(format!("pclpatch-rec2-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let exe = dir.join("pcl.exe");
    let path = record_path(&exe);

    // 未知字段被忽略、CRLF 与大小写 hex 均可
    let text = "comment=hello\r\ntool_version=0.3.0\r\npatched_sha256=ABCDEF0123456789ABCDEF0123456789ABCDEF0123456789ABCDEF0123456789\r\n";
    fs::write(&path, text).unwrap();
    let rec = read_record(&exe).expect("record should parse");
    assert_eq!(rec.tool_version, "0.3.0");
    assert_eq!(rec.mode, "");
    assert_eq!(
        rec.patched_sha256,
        "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789"
    );

    // 缺少或非法的 patched_sha256 → 视为无记录
    fs::write(&path, "tool_version=0.3.0\n").unwrap();
    assert!(read_record(&exe).is_none());
    fs::write(&path, "patched_sha256=xyz\n").unwrap();
    assert!(read_record(&exe).is_none());

    // 文件不是 UTF-8 时有损解码仍不会 panic
    fs::write(&path, [0xFF, 0xFE, b'=', 0x00]).unwrap();
    assert!(read_record(&exe).is_none());

    fs::remove_dir_all(&dir).ok();
}

#[test]
fn backup_version_change_is_none_without_backup() {
    let dir = std::env::temp_dir().join(format!("pclpatch-rec3-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let exe = dir.join("pcl.exe");
    assert_eq!(backup_version_change(&exe, b"MZ"), None);
    fs::remove_dir_all(&dir).ok();
}
