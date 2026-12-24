const ARCHIVE_EXTENSIONS: &[&str] = &[
    "zip", "tar", "gz", "tgz", "tar.gz", "bz2", "tbz2", "tar.bz2", "xz", "txz", "tar.xz", "7z",
    "rar", "zst", "zstd", "tar.zst", "tar.zstd", "lz", "lzma", "cab", "iso", "jar", "war",
];

const BINARY_EXTENSIONS: &[&str] = &[
    "exe", "msi", "bin", "deb", "rpm", "apk", "dmg", "pkg", "appimage", "elf", "dll", "so",
    "dylib", "class", "com", "wasm",
];

const COMPOUND_EXTENSIONS: &[&str] = &["tar.gz", "tar.xz", "tar.bz2", "tar.zst", "tar.zstd"];

pub fn classify_artifact(name: &str, prefix: &[u8]) -> (Option<String>, &'static str) {
    let ext = extract_extension(name);
    if let Some(extension) = ext.as_deref() {
        if let Some(kind) = type_from_extension(extension) {
            return (ext, kind);
        }
    }
    if let Some(kind) = sniff_artifact_type(prefix) {
        return (ext, kind);
    }
    (ext, "other")
}

fn extract_extension(name: &str) -> Option<String> {
    let lower = name.to_ascii_lowercase();
    for compound in COMPOUND_EXTENSIONS {
        if lower.ends_with(&format!(".{compound}")) {
            return Some((*compound).to_owned());
        }
    }
    let dot = lower.rfind('.')?;
    if dot == 0 {
        return None;
    }
    let extension = &lower[dot + 1..];
    if extension.is_empty() || extension.len() > 32 {
        return None;
    }
    if !extension
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'-' | b'_'))
    {
        return None;
    }
    Some(extension.to_owned())
}

fn type_from_extension(extension: &str) -> Option<&'static str> {
    if ARCHIVE_EXTENSIONS.contains(&extension) {
        Some("archive")
    } else if BINARY_EXTENSIONS.contains(&extension) {
        Some("binary")
    } else {
        None
    }
}

fn sniff_artifact_type(prefix: &[u8]) -> Option<&'static str> {
    if prefix.starts_with(b"\x7FELF")
        || prefix.starts_with(b"MZ")
        || prefix.starts_with(&[0xFE, 0xED, 0xFA, 0xCE])
        || prefix.starts_with(&[0xCE, 0xFA, 0xED, 0xFE])
        || prefix.starts_with(&[0xFE, 0xED, 0xFA, 0xCF])
        || prefix.starts_with(&[0xCF, 0xFA, 0xED, 0xFE])
        || prefix.starts_with(&[0xCA, 0xFE, 0xBA, 0xBE])
        || prefix.starts_with(&[0xBE, 0xBA, 0xFE, 0xCA])
        || prefix.starts_with(b"\0asm")
    {
        return Some("binary");
    }
    if prefix.starts_with(b"PK\x03\x04")
        || prefix.starts_with(b"PK\x05\x06")
        || prefix.starts_with(b"PK\x07\x08")
        || prefix.starts_with(&[0x1F, 0x8B])
        || prefix.starts_with(b"BZh")
        || prefix.starts_with(&[0xFD, 0x37, 0x7A, 0x58, 0x5A, 0x00])
        || prefix.starts_with(&[0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C])
        || prefix.starts_with(b"Rar!")
        || prefix.starts_with(&[0x28, 0xB5, 0x2F, 0xFD])
        || prefix.starts_with(&[0x04, 0x22, 0x4D, 0x18])
        || prefix.starts_with(b"!<arch>\n")
        || (prefix.len() >= 262 && &prefix[257..262] == b"ustar")
    {
        return Some("archive");
    }
    None
}
