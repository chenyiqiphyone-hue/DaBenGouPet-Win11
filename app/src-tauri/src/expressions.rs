use std::io::Read;

fn safe_name(action: &str) -> bool {
    !action.is_empty() && !action.contains("..") && !action.contains('/') && !action.contains('\\')
}

fn read_expression(dir: &std::path::Path, action: &str) -> Option<Vec<u8>> {
    if !safe_name(action) { return None; }
    let folder = if matches!(action, "kiss" | "jump") { dir.to_path_buf() } else { dir.join("素材库") };
    let stem = action.strip_suffix(".gif").unwrap_or(action);
    const MAX: u64 = 5 * 1024 * 1024;
    for ext in ["gif", "png", "jpg", "jpeg"] {
        let path = folder.join(format!("{stem}.{ext}"));
        let Ok(meta) = path.symlink_metadata() else { continue };
        if !meta.is_file() || meta.len() > MAX { return None; }
        let mut bytes = Vec::new();
        std::fs::File::open(path).ok()?.take(MAX + 1).read_to_end(&mut bytes).ok()?;
        return (bytes.len() <= MAX as usize).then_some(bytes);
    }
    None
}

#[tauri::command]
pub async fn custom_expression(action: String) -> tauri::ipc::Response {
    let bytes = std::env::current_exe().ok()
        .and_then(|exe| read_expression(&exe.parent()?.join("我的表情"), &action))
        .unwrap_or_default();
    tauri::ipc::Response::new(bytes)
}
