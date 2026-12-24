//! The program's own copies of the pictures used in scenes.

use std::fs;
use std::io::{Error, ErrorKind, Result};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// Copies a picture under a new name, which is returned.
pub fn keep(folder: &Path, original: &Path) -> Result<String> {
    let ending = original.extension().and_then(|ending| ending.to_str()).ok_or(Error::from(ErrorKind::InvalidInput))?;
    let time = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    let name = format!("{time:x}.{}", ending.to_lowercase());
    fs::create_dir_all(folder)?;
    fs::copy(original, folder.join(&name))?;
    Ok(name)
}

pub fn clean(folder: &Path, used: &[String]) {
    let Ok(files) = fs::read_dir(folder) else { return };
    for file in files.flatten() {
        if !used.iter().any(|name| file.file_name() == name.as_str()) {
            let _ = fs::remove_file(file.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_copies_until_they_are_unused() {
        let folder = std::env::temp_dir().join(format!("scene-pictures-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let original = folder.join("original.PNG");
        fs::write(&original, b"picture").unwrap();
        let copies = folder.join("copies");
        let first = keep(&copies, &original).unwrap();
        let second = keep(&copies, &original).unwrap();
        assert!(first.ends_with(".png") && first != second);
        clean(&copies, std::slice::from_ref(&second));
        assert!(!copies.join(&first).exists() && copies.join(&second).exists());
        fs::remove_dir_all(folder).unwrap();
    }
}
