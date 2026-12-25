//! Raspberry X's icon is fixed: the RX mark baked into the exe and installers from
//! `src-tauri/icons` (made by `tools/make_icons.py`).
//!
//! An earlier version let users choose an icon style and pointed their Raspberry X
//! shortcuts at generated `.ico` files in the data folder. `restore_shortcuts`
//! points those shortcuts back at the exe's own icon and removes the files.

use crate::error::{AppError, AppResult};
use std::path::Path;

pub fn encode_png(rgba: &[u8], w: u32, h: u32) -> Option<Vec<u8>> {
    let mut buf = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut buf, w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_compression(png::Compression::High);
        let mut writer = enc.write_header().ok()?;
        writer.write_image_data(rgba).ok()?;
    }
    Some(buf)
}

/// Undo the old per-user icon choice, once. Does nothing if it never ran.
pub fn restore_shortcuts(data_dir: &Path) -> AppResult<()> {
    let dir = data_dir.join("icons");
    if !dir.is_dir() {
        return Ok(());
    }
    let exe = std::env::current_exe()?;
    shortcuts::restore_all(&exe, &dir)?;
    std::fs::remove_dir_all(&dir)?;
    Ok(())
}

/// The program's file name while the app was called LAMA LAUNCHER.
const OLD_EXE: &str = "LAMA LAUNCHER.exe";

/// Game and profile shortcuts made under the old name start a program that is
/// gone once the new version is installed: point them at this one.
pub fn repair_old_shortcuts() -> AppResult<()> {
    shortcuts::repair_desktop(&std::env::current_exe()?)
}

/// Make a desktop shortcut that runs Raspberry X with `args` (launch a game or
/// start a profile). Never replaces a shortcut that isn't Raspberry X's.
/// Returns the shortcut's path.
pub fn desktop_shortcut(name: &str, args: &str, icon: Option<&Path>, description: &str) -> AppResult<std::path::PathBuf> {
    let exe = std::env::current_exe()?;
    let icon = icon.filter(|p| p.is_file()).unwrap_or(&exe);
    shortcuts::create_desktop(&safe_file_name(name), &exe, args, icon, description)
}

/// A file name Windows accepts, made from a game or profile name.
pub fn safe_file_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { ' ' } else { c })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let cleaned: String = cleaned.trim_matches(|c| c == '.' || c == ' ').chars().take(80).collect();
    let reserved = ["CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "LPT1", "LPT2", "LPT3"];
    if cleaned.is_empty() || reserved.iter().any(|r| r.eq_ignore_ascii_case(&cleaned)) {
        "Raspberry X shortcut".into()
    } else {
        cleaned
    }
}

mod shortcuts {
    use super::{AppError, AppResult};
    use std::path::{Path, PathBuf};
    use windows::core::{Interface, HSTRING, PCWSTR};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER,
        COINIT_APARTMENTTHREADED, STGM_READ, STGM_READWRITE,
    };
    use windows::Win32::UI::Shell::{
        FOLDERID_Desktop, FOLDERID_Programs, FOLDERID_RoamingAppData, IShellLinkW, SHChangeNotify, SHGetKnownFolderPath,
        ShellLink, KF_FLAG_DEFAULT, SHCNE_ASSOCCHANGED, SHCNF_IDLIST,
    };

    fn known_folder(id: &windows::core::GUID) -> Option<PathBuf> {
        unsafe {
            let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
            let s = p.to_string().ok();
            CoTaskMemFree(Some(p.0 as *const _));
            s.map(PathBuf::from)
        }
    }

    fn lnk_files(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() && depth > 0 {
                lnk_files(&p, depth - 1, out);
            } else if p.extension().and_then(|x| x.to_str()).map(|x| x.eq_ignore_ascii_case("lnk")).unwrap_or(false) {
                out.push(p);
            }
        }
    }

    /// Point every shortcut of the current user that uses an icon from
    /// `icon_dir` back at `exe`'s own icon.
    pub fn restore_all(exe: &Path, icon_dir: &Path) -> AppResult<()> {
        let mut files = Vec::new();
        if let Some(d) = known_folder(&FOLDERID_Desktop) {
            lnk_files(&d, 0, &mut files);
        }
        if let Some(d) = known_folder(&FOLDERID_Programs) {
            lnk_files(&d, 1, &mut files);
        }
        if let Some(d) = known_folder(&FOLDERID_RoamingAppData) {
            lnk_files(&d.join(r"Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar"), 0, &mut files);
        }
        unsafe {
            let init = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let mut changed = false;
            for f in files {
                if let Ok(true) = restore_one(&f, exe, icon_dir) {
                    changed = true;
                }
            }
            if changed {
                SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
            }
            if init.is_ok() {
                CoUninitialize();
            }
        }
        Ok(())
    }

    unsafe fn target_of(lnk: &Path) -> Option<PathBuf> {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let file: IPersistFile = link.cast().ok()?;
        file.Load(&HSTRING::from(lnk.as_os_str()), STGM_READ).ok()?;
        let mut buf = [0u16; 1024];
        link.GetPath(&mut buf, std::ptr::null_mut(), 0).ok()?;
        Some(PathBuf::from(String::from_utf16_lossy(&buf[..buf.iter().position(|&c| c == 0).unwrap_or(buf.len())])))
    }

    pub fn create_desktop(name: &str, exe: &Path, args: &str, icon: &Path, description: &str) -> AppResult<PathBuf> {
        let desktop = known_folder(&FOLDERID_Desktop).ok_or_else(|| AppError::new(crate::tr!("The desktop folder could not be found.")))?;
        let err = |e: windows::core::Error| AppError::new(e.message());
        unsafe {
            let init = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let ours = |p: &Path| target_of(p).map(|t| crate::launch::process::same_path(&t, exe)).unwrap_or(false);
            let mut path = desktop.join(format!("{name}.lnk"));
            if path.exists() && !ours(&path) {
                path = desktop.join(format!("{name} (Raspberry X).lnk"));
                if path.exists() && !ours(&path) {
                    if init.is_ok() {
                        CoUninitialize();
                    }
                    return Err(AppError::new(crate::tr!("A shortcut named \"{name}\" already exists on the desktop.", name = name)));
                }
            }
            let res = (|| -> AppResult<()> {
                let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).map_err(err)?;
                link.SetPath(&HSTRING::from(exe.as_os_str())).map_err(err)?;
                link.SetArguments(&HSTRING::from(args)).map_err(err)?;
                if let Some(dir) = exe.parent() {
                    link.SetWorkingDirectory(&HSTRING::from(dir.as_os_str())).map_err(err)?;
                }
                link.SetIconLocation(&HSTRING::from(icon.as_os_str()), 0).map_err(err)?;
                link.SetDescription(&HSTRING::from(description)).map_err(err)?;
                let file: IPersistFile = link.cast().map_err(err)?;
                file.Save(&HSTRING::from(path.as_os_str()), true).map_err(err)?;
                Ok(())
            })();
            if init.is_ok() {
                CoUninitialize();
            }
            res.map(|_| path)
        }
    }

    pub fn repair_desktop(exe: &Path) -> AppResult<()> {
        let mut files = Vec::new();
        if let Some(d) = known_folder(&FOLDERID_Desktop) {
            lnk_files(&d, 0, &mut files);
        }
        unsafe {
            let init = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            for f in files {
                let _ = repair_one(&f, exe);
            }
            if init.is_ok() {
                CoUninitialize();
            }
        }
        Ok(())
    }

    /// Only shortcuts made by the old version (by program name and arguments)
    /// and only when that program no longer exists.
    pub(super) unsafe fn repair_one(lnk: &Path, exe: &Path) -> AppResult<bool> {
        let err = |e: windows::core::Error| AppError::new(e.message());
        let text = |b: &[u16]| String::from_utf16_lossy(&b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())]);
        let is_old = |p: &Path| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(super::OLD_EXE));
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).map_err(err)?;
        let file: IPersistFile = link.cast().map_err(err)?;
        file.Load(&HSTRING::from(lnk.as_os_str()), STGM_READWRITE).map_err(err)?;
        let mut buf = [0u16; 1024];
        link.GetPath(&mut buf, std::ptr::null_mut(), 0).map_err(err)?;
        let target = PathBuf::from(text(&buf));
        let mut args = [0u16; 1024];
        link.GetArguments(&mut args).map_err(err)?;
        let args = text(&args);
        let ours = [crate::ARG_PLAY, crate::ARG_PROFILE].iter().any(|a| args.starts_with(a));
        if !is_old(&target) || !ours || target.exists() {
            return Ok(false);
        }
        link.SetPath(&HSTRING::from(exe.as_os_str())).map_err(err)?;
        if let Some(dir) = exe.parent() {
            link.SetWorkingDirectory(&HSTRING::from(dir.as_os_str())).map_err(err)?;
        }
        let mut icon = [0u16; 1024];
        let mut index = 0i32;
        link.GetIconLocation(&mut icon, &mut index).map_err(err)?;
        if is_old(Path::new(&text(&icon))) {
            link.SetIconLocation(&HSTRING::from(exe.as_os_str()), 0).map_err(err)?;
        }
        file.Save(PCWSTR::null(), true).map_err(err)?;
        Ok(true)
    }

    #[cfg(test)]
    pub(super) unsafe fn write_test_link(lnk: &Path, target: &Path, args: &str) {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
        link.SetPath(&HSTRING::from(target.as_os_str())).unwrap();
        link.SetArguments(&HSTRING::from(args)).unwrap();
        link.SetIconLocation(&HSTRING::from(target.as_os_str()), 0).unwrap();
        let file: IPersistFile = link.cast().unwrap();
        file.Save(&HSTRING::from(lnk.as_os_str()), true).unwrap();
    }

    #[cfg(test)]
    pub(super) unsafe fn test_target(lnk: &Path) -> PathBuf {
        target_of(lnk).unwrap()
    }

    unsafe fn restore_one(lnk: &Path, exe: &Path, icon_dir: &Path) -> AppResult<bool> {
        let err = |e: windows::core::Error| AppError::new(e.message());
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).map_err(err)?;
        let file: IPersistFile = link.cast().map_err(err)?;
        file.Load(&HSTRING::from(lnk.as_os_str()), STGM_READ).map_err(err)?;
        let mut buf = [0u16; 1024];
        link.GetPath(&mut buf, std::ptr::null_mut(), 0).map_err(err)?;
        let target = PathBuf::from(String::from_utf16_lossy(&buf[..buf.iter().position(|&c| c == 0).unwrap_or(buf.len())]));
        let mut ibuf = [0u16; 1024];
        let mut index = 0i32;
        link.GetIconLocation(&mut ibuf, &mut index).map_err(err)?;
        let icon = PathBuf::from(String::from_utf16_lossy(&ibuf[..ibuf.iter().position(|&c| c == 0).unwrap_or(ibuf.len())]));
        if !crate::launch::process::same_path(&target, exe) || !crate::launch::process::is_inside(&icon, icon_dir) {
            return Ok(false);
        }
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).map_err(err)?;
        let file: IPersistFile = link.cast().map_err(err)?;
        file.Load(&HSTRING::from(lnk.as_os_str()), STGM_READWRITE).map_err(err)?;
        link.SetIconLocation(&HSTRING::from(exe.as_os_str()), 0).map_err(err)?;
        file.Save(PCWSTR::null(), true).map_err(err)?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn old_shortcuts_follow_the_rename() {
        use super::shortcuts::*;
        let dir = tempfile::tempdir().unwrap();
        let gone = dir.path().join("gone").join("LAMA LAUNCHER.exe");
        let kept = dir.path().join("LAMA LAUNCHER.exe");
        let new = dir.path().join("Raspberry X Launcher.exe");
        std::fs::write(&kept, b"x").unwrap();
        std::fs::write(&new, b"x").unwrap();
        let lnk = |n: &str| dir.path().join(n);
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
            write_test_link(&lnk("a.lnk"), &gone, "--play 3");
            write_test_link(&lnk("b.lnk"), &kept, "--play 3");
            write_test_link(&lnk("c.lnk"), &dir.path().join("Other.exe"), "--play 3");
            assert!(repair_one(&lnk("a.lnk"), &new).unwrap());
            // Windows may shorten the temp folder (RASPBE~1), but a shortcut can return the full name.
            let full = |p: &std::path::Path| std::fs::canonicalize(p).unwrap();
            assert_eq!(full(&test_target(&lnk("a.lnk"))), full(&new));
            assert!(!repair_one(&lnk("b.lnk"), &new).unwrap(), "the old version is still installed");
            assert!(!repair_one(&lnk("c.lnk"), &new).unwrap(), "not our shortcut");
        }
    }

    #[test]
    fn shortcut_names_are_safe() {
        assert_eq!(super::safe_file_name("Tom Clancy's: Rainbow Six\\Siege?"), "Tom Clancy's Rainbow Six Siege");
        assert_eq!(super::safe_file_name(" ..CON.. "), "Raspberry X shortcut");
        assert_eq!(super::safe_file_name("***"), "Raspberry X shortcut");
    }
}
