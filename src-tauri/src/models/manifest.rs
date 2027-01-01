use serde::{Deserialize, Serialize};

/// Thunderstore mod manifest (manifest.json inside ZIP)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    pub name: String,
    pub version_number: String,
    pub description: String,
    pub dependencies: Vec<String>,
    #[serde(default)]
    pub website_url: String,
    #[serde(default)]
    pub author: Option<String>,
}

impl Manifest {
    /// Thunderstore accepts manifests that Windows programs saved as UTF-16 or with a UTF-8 mark.
    pub fn from_slice(bytes: &[u8]) -> serde_json::Result<Self> {
        let utf16 = |unit: fn([u8; 2]) -> u16| {
            String::from_utf16_lossy(&bytes[2..].chunks_exact(2).map(|pair| unit([pair[0], pair[1]])).collect::<Vec<_>>())
        };
        match bytes {
            [0xFF, 0xFE, ..] => serde_json::from_str(&utf16(u16::from_le_bytes)),
            [0xFE, 0xFF, ..] => serde_json::from_str(&utf16(u16::from_be_bytes)),
            _ => serde_json::from_slice(bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_windows_programs_save() {
        let text = r#"{"name":"Mod","version_number":"1.0.0","description":"Bär","dependencies":[]}"#;
        let units = || std::iter::once(0xFEFF).chain(text.encode_utf16());
        for bytes in [
            text.as_bytes().to_vec(),
            ["\u{feff}", text].concat().into_bytes(),
            units().flat_map(u16::to_le_bytes).collect(),
            units().flat_map(u16::to_be_bytes).collect(),
        ] {
            assert_eq!(Manifest::from_slice(&bytes).unwrap().description, "Bär");
        }
        assert!(Manifest::from_slice(&[0xFF, 0xFE, 1]).is_err());
    }
}
