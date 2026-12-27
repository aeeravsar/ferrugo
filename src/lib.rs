mod emit;
mod runtime;
mod ullbc;

use crate::ullbc::CrateData;

pub fn transpile_json(json: &str) -> Result<String, String> {
    let data: CrateData = serde_json::from_str(json)
        .map_err(|e| format!("failed to parse Charon ULLBC JSON: {e}"))?;
    if data.has_errors {
        return Err("Charon reported errors while translating the crate".to_string());
    }
    emit::emit_crate(&data.translated)
}
