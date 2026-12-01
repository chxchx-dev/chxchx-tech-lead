//! Where a project keeps its ChxStudio configuration. The file used to be `.ai/chxchx-tech.toml`;
//! a project that still has it keeps working (read and written in place) until it is renamed, so
//! upgrading never leaves a project without its configuration.

use std::path::{Path, PathBuf};

pub const NAME: &str = ".ai/chxstudio.toml";
pub const LEGACY_NAME: &str = ".ai/chxchx-tech.toml";

/// The configuration file of `root`: the new name, or the old one when only that exists.
pub fn path(root: impl AsRef<Path>) -> PathBuf {
    let root = root.as_ref();
    let current = root.join(NAME);
    let legacy = root.join(LEGACY_NAME);
    if !current.exists() && legacy.exists() {
        legacy
    } else {
        current
    }
}

/// The same file, relative to the project (for plans that write files by relative path).
pub fn relative(root: impl AsRef<Path>) -> &'static str {
    if path(root.as_ref()).ends_with("chxchx-tech.toml") {
        LEGACY_NAME
    } else {
        NAME
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_project_with_only_the_old_file_keeps_using_it() {
        let dir =
            std::env::temp_dir().join(format!("chxstudio-config-path-{}", std::process::id()));
        std::fs::create_dir_all(dir.join(".ai")).unwrap();
        assert_eq!(path(&dir), dir.join(NAME), "nothing yet: the new name");
        std::fs::write(dir.join(LEGACY_NAME), "version=2\n").unwrap();
        assert_eq!(path(&dir), dir.join(LEGACY_NAME));
        std::fs::write(dir.join(NAME), "version=2\n").unwrap();
        assert_eq!(
            path(&dir),
            dir.join(NAME),
            "the new file wins once it exists"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
