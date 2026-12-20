use std::path::PathBuf;

use crate::models::PersistedData;

/// Store user data in `%APPDATA%\99x-launcher\99x-launcher-data.json` for seamless migration from Electron.
pub fn config_file_path() -> PathBuf {
    let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
    base.join("99x-launcher").join("99x-launcher-data.json")
}

pub fn load_persisted_data() -> PersistedData {
    let path = config_file_path();
    let Ok(raw) = std::fs::read_to_string(&path) else {
        return PersistedData::default();
    };
    serde_json::from_str::<PersistedData>(&raw).unwrap_or_default()
}

pub fn save_persisted_data(data: &PersistedData) {
    let path = config_file_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(data) {
        let _ = std::fs::write(path, json);
    }
}
