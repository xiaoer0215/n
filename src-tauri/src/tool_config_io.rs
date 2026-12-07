use std::{io::Write, path::{Path, PathBuf}};
use sha2::{Digest, Sha256};

pub struct Change {
    pub path: PathBuf,
    pub original: Option<String>,
    pub next: String,
}

pub fn read(path: &Path) -> Result<Option<String>, String> {
    match std::fs::symlink_metadata(path) {
        Ok(meta) if !meta.is_file() || meta.file_type().is_symlink() => return Err("配置必须是普通文件，不能直接覆盖链接或目录".into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("检查配置文件失败: {e}")),
        _ => {}
    }
    std::fs::read_to_string(path).map(Some).map_err(|e| format!("读取配置失败: {e}"))
}

pub fn revision(files: &[(PathBuf, Option<String>)]) -> String {
    let mut hash = Sha256::new();
    for (path, content) in files {
        hash.update(path.to_string_lossy().as_bytes());
        hash.update([0, u8::from(content.is_some())]);
        hash.update(content.as_deref().unwrap_or_default().as_bytes());
        hash.update([0]);
    }
    format!("{:x}", hash.finalize())
}

fn replace(path: &Path, content: &str) -> Result<(), String> {
    let parent = path.parent().ok_or("配置路径无父目录")?;
    std::fs::create_dir_all(parent).map_err(|e| format!("创建配置目录失败: {e}"))?;
    let mut staged = tempfile::NamedTempFile::new_in(parent).map_err(|e| e.to_string())?;
    staged.write_all(content.as_bytes()).map_err(|e| e.to_string())?;
    staged.as_file().sync_all().map_err(|e| e.to_string())?;
    staged.persist(path).map_err(|e| format!("替换配置失败: {}", e.error))?;
    Ok(())
}

pub fn commit(changes: &[Change]) -> Result<(), String> {
    // Parse/prepare every file before entering this function. Never overwrite a concurrent edit.
    for change in changes {
        if read(&change.path)? != change.original {
            return Err("配置已被其他程序修改，请重新加载后再保存".into());
        }
        if let Some(original) = &change.original {
            let mut backup = change.path.as_os_str().to_os_string();
            backup.push(".ai-helper-before-sync.bak");
            let mut options = std::fs::OpenOptions::new();
            options.create_new(true).write(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            match options.open(backup) {
                Ok(mut file) => { file.write_all(original.as_bytes()).map_err(|e| e.to_string())?; file.sync_all().map_err(|e| e.to_string())?; }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(format!("备份失败，未修改配置: {e}")),
            }
        }
    }
    for (index, change) in changes.iter().enumerate() {
        let result = read(&change.path).and_then(|current| {
            if current != change.original { return Err("配置已被其他程序修改，请重新加载".into()); }
            replace(&change.path, &change.next)
        });
        if let Err(error) = result {
            let mut failed = Vec::new();
            for previous in changes[..index].iter().rev() {
                // Do not roll back somebody else's newer write.
                let result = read(&previous.path).and_then(|current| {
                    if current.as_deref() != Some(&previous.next) { return Err("回滚时发现外部修改".into()); }
                    match &previous.original {
                        Some(content) => replace(&previous.path, content),
                        None => std::fs::remove_file(&previous.path).map_err(|e| e.to_string()),
                    }
                });
                if result.is_err() { failed.push(previous.path.display().to_string()); }
            }
            return if failed.is_empty() { Err(error) } else { Err(format!("{error}; 部分回滚失败，请从 .bak 恢复: {}", failed.join(", "))) };
        }
    }
    Ok(())
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn second_file_failure_rolls_back_first_file() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/tool-fixtures");
        std::fs::create_dir_all(&root).unwrap();
        let dir = tempfile::tempdir_in(root).unwrap();
        let first = dir.path().join("models.json");
        let second = dir.path().join("settings.json");
        std::fs::write(&first, "first-original").unwrap();
        std::fs::write(&second, "second-original").unwrap();
        let mut permissions = std::fs::metadata(&second).unwrap().permissions();
        permissions.set_readonly(true);
        std::fs::set_permissions(&second, permissions).unwrap();
        let result = commit(&[
            Change { path: first.clone(), original: Some("first-original".into()), next: "first-next".into() },
            Change { path: second.clone(), original: Some("second-original".into()), next: "second-next".into() },
        ]);
        let mut permissions = std::fs::metadata(&second).unwrap().permissions();
        permissions.set_readonly(false);
        std::fs::set_permissions(&second, permissions).unwrap();
        assert!(result.is_err());
        assert_eq!(std::fs::read_to_string(first).unwrap(), "first-original");
        assert_eq!(std::fs::read_to_string(second).unwrap(), "second-original");
    }
}
