//! Desktop integration on Linux — `velt --install` and `velt --uninstall`.
//!
//! A release ships one binary. Put on `PATH` (by hand, or by Ora), it runs from a shell and
//! nowhere else: no launcher entry, no icon. This writes the entry and the icons; `Ora`
//! runs it after an install (`post_install` in `velt.repo`).
//!
//! **The names are measured, not chosen.** A compositor matches a window to an entry by
//! the entry's file name: on Wayland GTK 3 announces `g_get_prgname()`, which for Velt is
//! the binary's name, and on X11 the window's class is `"velt", "Velt"` (read with `xprop`
//! on the release build). So the entry is `velt.desktop`, its `StartupWMClass` is `Velt`,
//! and the icon is named `velt` — any other name and the icon is lost with no error.
//!
//! The icons are the PNGs Tauri already bundles, embedded as they are: no resizing, so no
//! image library and nothing assumed about the machine. The two freedesktop cache helpers
//! are called only if they exist.

use std::path::{Path, PathBuf};

/// The window's app-id on Wayland, the `.desktop` file's basename and the icon's name.
pub const APP_ID: &str = "velt";
/// The window's X11 class.
pub const WM_CLASS: &str = "Velt";
/// The name the binary is installed under, and what `Exec=` runs.
pub const BIN_NAME: &str = "velt";

/// Each size the hicolor theme gets, with the PNG that is that size.
const ICONS: [(u32, &[u8]); 5] = [
    (512, include_bytes!("../icons/icon.png")),
    (256, include_bytes!("../icons/128x128@2x.png")),
    (128, include_bytes!("../icons/128x128.png")),
    (64, include_bytes!("../icons/64x64.png")),
    (32, include_bytes!("../icons/32x32.png")),
];

pub type Result<T> = std::result::Result<T, String>;

/// Where it all goes. A struct so the tests can put it under a temporary directory.
pub struct Layout {
    /// `~/.local/bin`, or `$XDG_BIN_HOME`.
    pub bin_dir: PathBuf,
    /// `~/.local/share`, or `$XDG_DATA_HOME`.
    pub data_dir: PathBuf,
    /// Whether to refresh the desktop's caches: never under a test's directory, where the
    /// helpers would leave files the uninstall does not own.
    pub refresh_caches: bool,
}

impl Layout {
    pub fn user() -> Result<Self> {
        Ok(Self {
            bin_dir: dirs::executable_dir()
                .ok_or("could not resolve the user executable directory (~/.local/bin)")?,
            data_dir: dirs::data_dir()
                .ok_or("could not resolve the user data directory (~/.local/share)")?,
            refresh_caches: true,
        })
    }

    pub fn binary(&self) -> PathBuf {
        self.bin_dir.join(BIN_NAME)
    }

    pub fn desktop_entry(&self) -> PathBuf {
        self.data_dir
            .join("applications")
            .join(format!("{APP_ID}.desktop"))
    }

    pub fn icon(&self, size: u32) -> PathBuf {
        self.data_dir
            .join("icons/hicolor")
            .join(format!("{size}x{size}"))
            .join("apps")
            .join(format!("{APP_ID}.png"))
    }
}

/// The entry, for a binary already in place.
pub fn entry_text(exec: &Path) -> String {
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Version=1.5\n\
         Name=Velt\n\
         GenericName=Text Editor\n\
         Comment=A modern, minimal code and text editor\n\
         Exec=\"{exec}\" %F\n\
         Icon={APP_ID}\n\
         Terminal=false\n\
         Categories=Utility;TextEditor;Development;\n\
         Keywords=editor;text;code;markdown;notes;\n\
         StartupNotify=true\n\
         StartupWMClass={WM_CLASS}\n",
        exec = exec.display()
    )
}

/// Write the entry and the icons; put the binary on `PATH` unless it already is there.
/// Idempotent.
pub fn install(layout: &Layout, source: &Path) -> Result<Vec<String>> {
    let mut lines = Vec::new();
    let target = layout.binary();
    create_dir(&layout.bin_dir)?;

    // Ora's link to this very binary is "already there": copying a file onto itself
    // would truncate it, and replacing the link would take the binary from Ora.
    if same_file(source, &target) {
        lines.push(format!("kept       {}", target.display()));
    } else {
        std::fs::copy(source, &target)
            .map_err(|e| format!("could not copy the binary to {}: {e}", target.display()))?;
        set_executable(&target)?;
        lines.push(format!("installed  {}", target.display()));
    }

    let entry = layout.desktop_entry();
    create_dir(entry.parent().expect("the entry has a parent"))?;
    std::fs::write(&entry, entry_text(&target))
        .map_err(|e| format!("could not write {}: {e}", entry.display()))?;
    lines.push(format!("installed  {}", entry.display()));

    for (size, png) in ICONS {
        let path = layout.icon(size);
        create_dir(path.parent().expect("the icon has a parent"))?;
        std::fs::write(&path, png)
            .map_err(|e| format!("could not write {}: {e}", path.display()))?;
    }
    lines.push(format!(
        "installed  {} icons under {}",
        ICONS.len(),
        layout.data_dir.join("icons/hicolor").display()
    ));

    if layout.refresh_caches {
        refresh_caches(&layout.data_dir, &mut lines);
    }
    Ok(lines)
}

/// Remove what [`install`] wrote. Never the notes or the settings: that is another act.
pub fn uninstall(layout: &Layout) -> Result<Vec<String>> {
    let mut lines = Vec::new();
    for path in [layout.binary(), layout.desktop_entry()] {
        match std::fs::remove_file(&path) {
            Ok(()) => lines.push(format!("removed    {}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                lines.push(format!("absent     {}", path.display()))
            }
            Err(e) => return Err(format!("could not remove {}: {e}", path.display())),
        }
    }
    let mut removed = 0;
    for (size, _) in ICONS {
        match std::fs::remove_file(layout.icon(size)) {
            Ok(()) => removed += 1,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("could not remove an icon: {e}")),
        }
    }
    lines.push(format!("removed    {removed} icons"));
    if layout.refresh_caches {
        refresh_caches(&layout.data_dir, &mut lines);
    }
    Ok(lines)
}

/// The freedesktop caches, when the tools exist. None is required: an entry written
/// without them is found at the next session.
fn refresh_caches(data_dir: &Path, lines: &mut Vec<String>) {
    let jobs: [(&str, Vec<PathBuf>); 2] = [
        (
            "update-desktop-database",
            vec![data_dir.join("applications")],
        ),
        (
            "gtk-update-icon-cache",
            vec![
                PathBuf::from("--quiet"),
                PathBuf::from("--ignore-theme-index"),
                data_dir.join("icons/hicolor"),
            ],
        ),
    ];
    for (tool, args) in jobs {
        let ran = std::process::Command::new(tool)
            .args(&args)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
        if ran.is_ok_and(|s| s.success()) {
            lines.push(format!("refreshed  {tool}"));
        }
    }
}

fn create_dir(dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir).map_err(|e| format!("could not create {}: {e}", dir.display()))
}

/// Both paths are one file on disk (a link, a `..`): compared by device and inode.
fn same_file(a: &Path, b: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    match (std::fs::metadata(a), std::fs::metadata(b)) {
        (Ok(x), Ok(y)) => x.dev() == y.dev() && x.ino() == y.ino(),
        _ => false,
    }
}

fn set_executable(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
        .map_err(|e| format!("could not make {} executable: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("velt-install-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn layout(root: &Path) -> Layout {
        Layout {
            bin_dir: root.join("bin"),
            data_dir: root.join("share"),
            refresh_caches: false,
        }
    }

    #[test]
    fn the_names_are_the_ones_the_window_announces() {
        let l = layout(Path::new("/x"));
        assert_eq!(
            l.desktop_entry(),
            PathBuf::from("/x/share/applications/velt.desktop")
        );
        assert_eq!(
            l.icon(256),
            PathBuf::from("/x/share/icons/hicolor/256x256/apps/velt.png")
        );
        let entry = entry_text(Path::new("/home/me/.local/bin/velt"));
        assert!(entry.contains("Icon=velt\n"));
        assert!(entry.contains("StartupWMClass=Velt\n"));
        assert!(entry.contains("Exec=\"/home/me/.local/bin/velt\" %F\n"));
        assert!(entry.contains("Terminal=false\n"));
    }

    #[test]
    fn each_embedded_icon_is_the_size_it_is_filed_under() {
        for (size, png) in ICONS {
            assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n", "{size}: not a PNG");
            // The IHDR chunk: width then height, big-endian, at bytes 16..24.
            let w = u32::from_be_bytes(png[16..20].try_into().unwrap());
            let h = u32::from_be_bytes(png[20..24].try_into().unwrap());
            assert_eq!((w, h), (size, size), "filed as {size}x{size}");
        }
    }

    #[test]
    fn install_then_uninstall_leaves_nothing_and_keeps_a_link_to_itself() {
        let root = scratch("cycle");
        let l = layout(&root);
        let real = root.join("ora/velt");
        std::fs::create_dir_all(real.parent().unwrap()).unwrap();
        std::fs::write(&real, b"#!/bin/sh\n").unwrap();
        // What Ora leaves: ~/.local/bin/velt is a link to the real binary.
        std::fs::create_dir_all(&l.bin_dir).unwrap();
        std::os::unix::fs::symlink(&real, l.binary()).unwrap();

        let lines = install(&l, &real).unwrap();
        assert!(lines[0].starts_with("kept"), "{lines:?}");
        assert!(
            std::fs::symlink_metadata(l.binary())
                .unwrap()
                .file_type()
                .is_symlink(),
            "Ora's link is still a link"
        );
        assert!(l.desktop_entry().exists());
        for (size, _) in ICONS {
            assert!(l.icon(size).exists(), "{size}");
        }
        install(&l, &real).unwrap(); // twice: the same result

        uninstall(&l).unwrap();
        assert!(!l.desktop_entry().exists());
        assert!(ICONS.iter().all(|(s, _)| !l.icon(*s).exists()));
        let _ = std::fs::remove_dir_all(&root);
    }
}
