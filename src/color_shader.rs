use std::path::{Path, PathBuf};

/// mpv needs a file path for user shaders. Keep this instance's file alive until
/// the player no longer uses it, then remove only that file.
pub struct ColorShader(PathBuf);

impl ColorShader {
    pub fn create() -> Result<Self, String> {
        use std::io::Write;
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos();
        let path =
            std::env::temp_dir().join(format!("compact-hdtv-{}-{nonce}.glsl", std::process::id()));
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|e| e.to_string())?;
        let shader = Self(path);
        file.write_all(include_bytes!("../resources/hdtv-sdr.glsl"))
            .map_err(|e| e.to_string())?;
        Ok(shader)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for ColorShader {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}
