//! 构建脚本：把 `assets/icon.ico` 作为 Windows 资源（RT_GROUP_ICON / RT_ICON）嵌入可执行文件。
//!
//! 这里不依赖 `rc.exe` / `windres`，而是直接用纯 Rust 生成包含 `.rsrc` 节的 COFF 目标文件，
//! 再通过 `cargo:rustc-link-arg` 交给链接器，这样 GNU 与 MSVC 工具链都能嵌入 exe 图标。

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=Cargo.lock");
    println!("cargo:rerun-if-env-changed=RUSTC");
    emit_versions();
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let ico = fs::read("assets/icon.ico").expect("读取 assets/icon.ico 失败");
    let (rsrc, relocs) = build_rsrc(&ico);
    let obj = build_coff(&rsrc, &relocs);
    let obj_path = out_dir.join("icon_res.o");
    fs::write(&obj_path, obj).expect("写入图标资源目标文件失败");
    println!("cargo:rustc-link-arg={}", obj_path.display());
}

/// 把构建时使用的 Rust 工具链版本与 CPUI 版本写入编译环境变量，
/// 供「关于」页与「复制版本信息」展示（与 README 的版本记录保持一致）。
fn emit_versions() {
    // Rust：从 `rustc --version` 取版本号，例如 "rustc 1.99.1 (hash date)" -> "1.99.1"
    let rustc = env::var("RUSTC").unwrap_or_else(|_| "rustc".to_string());
    let mut rust_ver = String::from("unknown");
    if let Ok(out) = Command::new(&rustc).arg("--version").output() {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            let mut parts = text.split_whitespace();
            let _ = parts.next();
            if let Some(v) = parts.next() {
                rust_ver = v.to_string();
            }
        }
    }
    println!("cargo:rustc-env=RUST_VERSION={rust_ver}");

    // CPUI：从 Cargo.lock 读取实际锁定的 cpui 版本，避免与 Cargo.toml 手写值不一致
    let mut cpui_ver = String::from("0.5.0");
    if let Ok(lock) = fs::read_to_string("Cargo.lock") {
        let mut lines = lock.lines();
        while let Some(line) = lines.next() {
            if line.trim() == "name = \"cpui\"" {
                for l in lines.by_ref().take(3) {
                    let t = l.trim();
                    if let Some(rest) = t.strip_prefix("version = \"") {
                        if let Some(v) = rest.strip_suffix('"') {
                            cpui_ver = v.to_string();
                        }
                        break;
                    }
                }
                break;
            }
        }
    }
    println!("cargo:rustc-env=CPUI_VERSION={cpui_ver}");
}

fn align4(v: usize) -> usize {
    (v + 3) & !3
}

/// 解析 ICO 并生成 PE 资源节内容（资源目录树 + 图标数据 + 图标组），
/// 同时返回资源数据条目中 `OffsetToData` 字段相对节起点的偏移，供链接器重定位为 RVA。
fn build_rsrc(ico: &[u8]) -> (Vec<u8>, Vec<usize>) {
    assert!(ico.len() >= 6, "ICO 文件过短");
    let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    assert!(count > 0, "ICO 中没有图标");

    struct Img {
        w: u8,
        h: u8,
        size: u32,
        data: Vec<u8>,
    }
    let mut images = Vec::with_capacity(count);
    for i in 0..count {
        let base = 6 + i * 16;
        let e = &ico[base..base + 16];
        let w = e[0];
        let h = e[1];
        let size = u32::from_le_bytes([e[8], e[9], e[10], e[11]]) as usize;
        let off = u32::from_le_bytes([e[12], e[13], e[14], e[15]]) as usize;
        assert!(off + size <= ico.len(), "ICO 数据越界");
        images.push(Img { w, h, size: size as u32, data: ico[off..off + size].to_vec() });
    }

    // GRPICONDIR：每个图标条目 14 字节
    let mut grp = Vec::with_capacity(6 + images.len() * 14);
    grp.extend_from_slice(&0u16.to_le_bytes()); // reserved
    grp.extend_from_slice(&1u16.to_le_bytes()); // type = icon
    grp.extend_from_slice(&(images.len() as u16).to_le_bytes());
    for (i, img) in images.iter().enumerate() {
        grp.push(img.w);
        grp.push(img.h);
        grp.push(0); // color count
        grp.push(0); // reserved
        grp.extend_from_slice(&1u16.to_le_bytes()); // planes
        grp.extend_from_slice(&32u16.to_le_bytes()); // bit count
        grp.extend_from_slice(&img.size.to_le_bytes());
        grp.extend_from_slice(&((i as u16) + 1).to_le_bytes()); // icon id
    }

    let n = images.len();
    // 各目录 / 数据块相对资源节起点的偏移
    let root_off = 0usize;
    let type_icon_dir_off = root_off + 16 + 2 * 8; // 根目录有 2 个 ID 条目：RT_ICON(3)、RT_GROUP_ICON(14)
    let type_icon_name_dirs_off = type_icon_dir_off + 16 + n * 8;
    let type_grp_dir_off = type_icon_name_dirs_off + n * (16 + 8);
    let type_grp_name_dir_off = type_grp_dir_off + 16 + 8;
    let data_entries_off = align4(type_grp_name_dir_off + 16 + 8);
    let data_blobs_off = align4(data_entries_off + (n + 1) * 16);

    let mut icon_blob_offs = Vec::with_capacity(n);
    let mut blob = data_blobs_off;
    for img in &images {
        icon_blob_offs.push(blob);
        blob = align4(blob + img.data.len());
    }
    let grp_blob_off = blob;
    let total = grp_blob_off + grp.len();
    let mut buf = vec![0u8; total];
    let mut relocs = Vec::with_capacity(n + 1);

    let put_u16 = |buf: &mut [u8], off: usize, v: u16| buf[off..off + 2].copy_from_slice(&v.to_le_bytes());
    let put_u32 = |buf: &mut [u8], off: usize, v: u32| buf[off..off + 4].copy_from_slice(&v.to_le_bytes());

    // 写一个 IMAGE_RESOURCE_DIRECTORY：entries 为 (id, 目标偏移, 是否子目录)
    let write_dir = |buf: &mut [u8], off: usize, entries: &[(u32, u32, bool)]| {
        put_u16(buf, off + 12, 0); // NumberOfNamedEntries
        put_u16(buf, off + 14, entries.len() as u16); // NumberOfIdEntries
        for (i, (id, target, is_dir)) in entries.iter().enumerate() {
            let e = off + 16 + i * 8;
            put_u32(buf, e, *id);
            let val = if *is_dir { *target | 0x8000_0000 } else { *target };
            put_u32(buf, e + 4, val);
        }
    };

    // 根目录：类型 3 → 图标类型目录；类型 14 → 图标组目录
    write_dir(
        &mut buf,
        root_off,
        &[(3, type_icon_dir_off as u32, true), (14, type_grp_dir_off as u32, true)],
    );

    // 类型 3 目录：每个图标一个名称目录（ID 1..=n）
    let icon_name_entries: Vec<(u32, u32, bool)> = (0..n)
        .map(|i| ((i as u32) + 1, (type_icon_name_dirs_off + i * 24) as u32, true))
        .collect();
    write_dir(&mut buf, type_icon_dir_off, &icon_name_entries);

    // 每个图标的语言目录：0x0409 → 数据条目
    for i in 0..n {
        let lang_dir = type_icon_name_dirs_off + i * 24;
        let data_entry = data_entries_off + i * 16;
        write_dir(&mut buf, lang_dir, &[(0x0409, data_entry as u32, false)]);
        // IMAGE_RESOURCE_DATA_ENTRY
        put_u32(&mut buf, data_entry, icon_blob_offs[i] as u32);
        relocs.push(data_entry);
        put_u32(&mut buf, data_entry + 4, images[i].size);
        put_u32(&mut buf, data_entry + 8, 0);
        put_u32(&mut buf, data_entry + 12, 0);
        buf[icon_blob_offs[i]..icon_blob_offs[i] + images[i].data.len()].copy_from_slice(&images[i].data);
    }

    // 类型 14 目录：图标组 ID 1 → 语言目录
    write_dir(&mut buf, type_grp_dir_off, &[(1, type_grp_name_dir_off as u32, true)]);
    let grp_entry = data_entries_off + n * 16;
    write_dir(&mut buf, type_grp_name_dir_off, &[(0x0409, grp_entry as u32, false)]);
    put_u32(&mut buf, grp_entry, grp_blob_off as u32);
    relocs.push(grp_entry);
    put_u32(&mut buf, grp_entry + 4, grp.len() as u32);
    put_u32(&mut buf, grp_entry + 8, 0);
    put_u32(&mut buf, grp_entry + 12, 0);
    buf[grp_blob_off..grp_blob_off + grp.len()].copy_from_slice(&grp);

    (buf, relocs)
}

/// 生成只含 `.rsrc` 节的 COFF 目标文件（x86_64）。
///
/// 资源目录中每个数据条目的 `OffsetToData` 必须是相对映像基址的 RVA，
/// 因此为这些字段添加 `IMAGE_REL_AMD64_ADDR32NB` 重定位，指向 `.rsrc` 节符号，
/// 由链接器在放置资源节后填入正确的 RVA（否则图标资源不可用）。
fn build_coff(rsrc: &[u8], relocs: &[usize]) -> Vec<u8> {
    let raw_off = 60usize;
    let raw_size = rsrc.len();
    let reloc_off = raw_off + align4(raw_size);
    let reloc_size = relocs.len() * 10;
    let sym_off = reloc_off + align4(reloc_size);
    let n_syms = 1usize;

    let mut obj = Vec::with_capacity(sym_off + n_syms * 18 + 4);
    // IMAGE_FILE_HEADER (20 字节)
    obj.extend_from_slice(&0x8664u16.to_le_bytes()); // Machine = AMD64
    obj.extend_from_slice(&1u16.to_le_bytes()); // NumberOfSections
    obj.extend_from_slice(&0u32.to_le_bytes()); // TimeDateStamp
    obj.extend_from_slice(&(sym_off as u32).to_le_bytes()); // PointerToSymbolTable
    obj.extend_from_slice(&(n_syms as u32).to_le_bytes()); // NumberOfSymbols
    obj.extend_from_slice(&0u16.to_le_bytes()); // SizeOfOptionalHeader
    obj.extend_from_slice(&0u16.to_le_bytes()); // Characteristics

    // IMAGE_SECTION_HEADER (40 字节)
    let mut name = [0u8; 8];
    name[..5].copy_from_slice(b".rsrc");
    obj.extend_from_slice(&name);
    obj.extend_from_slice(&(rsrc.len() as u32).to_le_bytes()); // VirtualSize
    obj.extend_from_slice(&0u32.to_le_bytes()); // VirtualAddress
    obj.extend_from_slice(&(raw_size as u32).to_le_bytes()); // SizeOfRawData
    obj.extend_from_slice(&(raw_off as u32).to_le_bytes()); // PointerToRawData
    obj.extend_from_slice(&(reloc_off as u32).to_le_bytes()); // PointerToRelocations
    obj.extend_from_slice(&0u32.to_le_bytes()); // PointerToLinenumbers
    obj.extend_from_slice(&(relocs.len() as u16).to_le_bytes()); // NumberOfRelocations
    obj.extend_from_slice(&0u16.to_le_bytes()); // NumberOfLinenumbers
    // INITIALIZED_DATA | MEM_READ | ALIGN_4BYTES
    obj.extend_from_slice(&0x4030_0040u32.to_le_bytes());

    // 资源节数据
    obj.extend_from_slice(rsrc);
    while obj.len() < reloc_off {
        obj.push(0);
    }
    // 重定位表：ADDR32NB 指向符号 0（.rsrc 节符号）
    for off in relocs {
        obj.extend_from_slice(&(*off as u32).to_le_bytes()); // VirtualAddress
        obj.extend_from_slice(&0u32.to_le_bytes()); // SymbolTableIndex
        obj.extend_from_slice(&3u16.to_le_bytes()); // IMAGE_REL_AMD64_ADDR32NB
    }
    while obj.len() < sym_off {
        obj.push(0);
    }
    // 符号表：节符号 ".rsrc"
    let mut sym_name = [0u8; 8];
    sym_name[..5].copy_from_slice(b".rsrc");
    obj.extend_from_slice(&sym_name);
    obj.extend_from_slice(&0u32.to_le_bytes()); // Value
    obj.extend_from_slice(&1i16.to_le_bytes()); // SectionNumber
    obj.extend_from_slice(&0u16.to_le_bytes()); // Type
    obj.push(3); // StorageClass = IMAGE_SYM_CLASS_STATIC
    obj.push(0); // NumberOfAuxSymbols
    // 字符串表（长度字段 4 字节）
    obj.extend_from_slice(&4u32.to_le_bytes());
    obj
}
