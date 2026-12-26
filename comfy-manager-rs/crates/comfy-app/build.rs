use std::env;
use std::fs;
use std::path::PathBuf;

const RT_ICON: u16 = 3;
const RT_GROUP_ICON: u16 = 14;
const LANG_EN_US: u16 = 0x0409;
const ICON_MEMORY_FLAGS: u16 = 0x1010;
const GROUP_MEMORY_FLAGS: u16 = 0x1030;

struct IconImage<'a> {
    width: u8,
    height: u8,
    color_count: u8,
    reserved: u8,
    planes: u16,
    bit_count: u16,
    data: &'a [u8],
}

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("manifest dir"));
    let Ok(ico) = fs::read(manifest_dir.join("assets/icon.ico")) else {
        return;
    };
    let Some(res) = build_icon_res(&ico) else {
        return;
    };
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("out dir"));
    let res_path = out_dir.join("app-icon.res");
    if fs::write(&res_path, res).is_ok() {
        println!("cargo:rustc-link-arg={}", res_path.display());
    }
}

fn parse_ico(bytes: &[u8]) -> Option<Vec<IconImage<'_>>> {
    if bytes.len() < 6 {
        return None;
    }
    let reserved = u16::from_le_bytes([bytes[0], bytes[1]]);
    let kind = u16::from_le_bytes([bytes[2], bytes[3]]);
    let count = u16::from_le_bytes([bytes[4], bytes[5]]) as usize;
    if reserved != 0 || kind != 1 || count == 0 {
        return None;
    }
    let mut images = Vec::with_capacity(count);
    for index in 0..count {
        let entry = 6 + index * 16;
        if entry + 16 > bytes.len() {
            return None;
        }
        let e = &bytes[entry..entry + 16];
        let size = u32::from_le_bytes([e[8], e[9], e[10], e[11]]) as usize;
        let offset = u32::from_le_bytes([e[12], e[13], e[14], e[15]]) as usize;
        if offset + size > bytes.len() {
            return None;
        }
        images.push(IconImage {
            width: e[0],
            height: e[1],
            color_count: e[2],
            reserved: e[3],
            planes: u16::from_le_bytes([e[4], e[5]]),
            bit_count: u16::from_le_bytes([e[6], e[7]]),
            data: &bytes[offset..offset + size],
        });
    }
    Some(images)
}

fn push_resource_entry(
    out: &mut Vec<u8>,
    type_id: u16,
    name_id: u16,
    memory_flags: u16,
    data: &[u8],
) {
    let mut header = Vec::new();
    header.extend_from_slice(&0xFFFFu16.to_le_bytes());
    header.extend_from_slice(&type_id.to_le_bytes());
    header.extend_from_slice(&0xFFFFu16.to_le_bytes());
    header.extend_from_slice(&name_id.to_le_bytes());
    header.extend_from_slice(&0u32.to_le_bytes());
    header.extend_from_slice(&memory_flags.to_le_bytes());
    header.extend_from_slice(&LANG_EN_US.to_le_bytes());
    header.extend_from_slice(&0u32.to_le_bytes());
    header.extend_from_slice(&0u32.to_le_bytes());
    while !header.len().is_multiple_of(4) {
        header.push(0);
    }
    let header_size = 8 + header.len() as u32;
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&header_size.to_le_bytes());
    out.extend_from_slice(&header);
    out.extend_from_slice(data);
    while !out.len().is_multiple_of(4) {
        out.push(0);
    }
}

fn push_null_entry(out: &mut Vec<u8>) {
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&32u32.to_le_bytes());
    out.extend_from_slice(&0xFFFFu16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0xFFFFu16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
}

fn build_icon_res(ico: &[u8]) -> Option<Vec<u8>> {
    let images = parse_ico(ico)?;
    let mut res = Vec::new();
    push_null_entry(&mut res);
    for (index, image) in images.iter().enumerate() {
        push_resource_entry(
            &mut res,
            RT_ICON,
            (index + 1) as u16,
            ICON_MEMORY_FLAGS,
            image.data,
        );
    }
    let mut group = Vec::new();
    group.extend_from_slice(&0u16.to_le_bytes());
    group.extend_from_slice(&1u16.to_le_bytes());
    group.extend_from_slice(&(images.len() as u16).to_le_bytes());
    for (index, image) in images.iter().enumerate() {
        group.push(image.width);
        group.push(image.height);
        group.push(image.color_count);
        group.push(image.reserved);
        let planes = if image.planes == 0 { 1 } else { image.planes };
        group.extend_from_slice(&planes.to_le_bytes());
        group.extend_from_slice(&image.bit_count.to_le_bytes());
        group.extend_from_slice(&(image.data.len() as u32).to_le_bytes());
        group.extend_from_slice(&((index + 1) as u16).to_le_bytes());
    }
    push_resource_entry(&mut res, RT_GROUP_ICON, 1, GROUP_MEMORY_FLAGS, &group);
    Some(res)
}
