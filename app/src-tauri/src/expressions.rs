use std::io::Read;

fn read_expression(dir: &std::path::Path, action: &str) -> Option<Vec<u8>> {
    if !matches!(action, "kiss" | "jump") || dir.symlink_metadata().ok()?.file_type().is_symlink() {
        return None;
    }
    const MAX: u64 = 5 * 1024 * 1024;
    for ext in ["gif", "png", "jpg", "jpeg"] {
        let path = dir.join(format!("{action}.{ext}"));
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
