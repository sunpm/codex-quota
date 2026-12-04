// Worktree resolution and macOS project path policy adapted from nanvon/cc-bar (MIT).
// Copyright (c) 2026 nanvon. See Resources/ThirdPartyNotices/cc-bar-LICENSE.txt.
#[cfg(not(target_os = "macos"))]
use std::fs::metadata;
#[cfg(target_os = "macos")]
use std::fs::symlink_metadata as metadata;
use std::{fs, path::Path};

pub(crate) fn main_project_path(path: &str) -> Option<String> {
    let path = Path::new(path);
    if !path.is_absolute() {
        return None;
    }
    #[cfg(target_os = "macos")]
    let home = std::env::home_dir()?;
    #[cfg(target_os = "macos")]
    let resolve = |path: &Path| project_path(path, &home);
    #[cfg(not(target_os = "macos"))]
    let resolve = |path: &Path| fs::canonicalize(path).ok();

    let project = resolve(path)?;
    if !project.is_dir() {
        return None;
    }
    for directory in project.ancestors() {
        #[cfg(target_os = "macos")]
        if directory == home {
            break;
        }
        #[cfg(not(target_os = "macos"))]
        fs::read_dir(directory).ok()?;
        let dot_git = directory.join(".git");
        let Ok(marker) = metadata(&dot_git) else {
            continue;
        };
        let git = if marker.is_dir() {
            #[cfg(not(target_os = "macos"))]
            let dot_git = resolve(&dot_git)?;
            dot_git
        } else {
            let marker = read_small_text(&dot_git, marker)?;
            let relative = marker.strip_prefix("gitdir:")?.trim();
            if relative.is_empty() {
                return None;
            }
            resolve(&directory.join(relative))?
        };
        check_head(&git)?;
        let common_file = git.join("commondir");
        if let Ok(info) = metadata(&common_file) {
            let common_path = read_small_text(&common_file, info)?;
            if common_path.is_empty() {
                return None;
            }
            let common = resolve(&git.join(common_path))?;
            if common.file_name()? != ".git" || !metadata(common.join("objects")).ok()?.is_dir() {
                return None;
            }
            check_head(&common)?;
            return Some(display_path(common.parent()?));
        }
        return metadata(git.join("objects"))
            .ok()?
            .is_dir()
            .then(|| display_path(directory));
    }
    None
}

fn check_head(git: &Path) -> Option<()> {
    let head = git.join("HEAD");
    #[cfg(target_os = "macos")]
    if !metadata(head).ok()?.is_file() {
        return None;
    }
    #[cfg(not(target_os = "macos"))]
    fs::File::open(head).ok()?;
    Some(())
}

#[cfg(target_os = "macos")]
fn project_path(path: &Path, home: &Path) -> Option<std::path::PathBuf> {
    use std::path::Component;

    const PROTECTED: [&str; 6] = [
        "Desktop",
        "Documents",
        "Downloads",
        "Music",
        "Pictures",
        "Movies",
    ];
    // canonicalize 会访问目标目录。先逐段判断路径，遇到符号链接就沿用已有归类。
    let mut current = home.to_path_buf();
    for part in path.strip_prefix(home).ok()?.components() {
        match part {
            Component::ParentDir if current != home => {
                current.pop();
            }
            Component::Normal(name) => {
                if current == home && PROTECTED.iter().any(|dir| name.eq_ignore_ascii_case(dir)) {
                    return None;
                }
                current.push(name);
                if metadata(&current).ok()?.is_symlink() {
                    return None;
                }
            }
            _ => return None,
        }
    }
    (current != home).then_some(current)
}

fn read_small_text(path: &Path, metadata: fs::Metadata) -> Option<String> {
    if !metadata.is_file() || metadata.len() > 4096 {
        return None;
    }
    Some(fs::read_to_string(path).ok()?.trim().to_owned())
}

fn display_path(path: &Path) -> String {
    let text = path.to_string_lossy();
    #[cfg(windows)]
    {
        if let Some(unc) = text.strip_prefix(r"\\?\UNC\") {
            return format!(r"\\{unc}");
        }
        if let Some(drive) = text.strip_prefix(r"\\?\") {
            return drive.into();
        }
    }
    text.into_owned()
}
