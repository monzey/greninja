use std::path::Path;
pub fn collect_fonts(path: &Path, result: &mut Vec<Vec<u8>>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(path)? {
        let path = entry?.path();
        if path.is_dir() {
            collect_fonts(&path, result)?;
        } else if path.extension().is_some_and(|s| s == "ttf") {
            result.push(std::fs::read(path)?);
        }
    }
    Ok(())
}
