//! One question to Windows' registry, read only.

use std::path::PathBuf;

use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW,
};
use windows::core::{PCWSTR, w};

/// Where Steam says it is installed, whether or not it is still there.
pub fn steam_folder() -> Option<PathBuf> {
    text(
        HKEY_CURRENT_USER,
        w!(r"Software\Valve\Steam"),
        w!("SteamPath"),
    )
    .or_else(|| {
        let key = w!(r"SOFTWARE\WOW6432Node\Valve\Steam");
        text(HKEY_LOCAL_MACHINE, key, w!("InstallPath"))
    })
    .map(|folder| PathBuf::from(folder.replace('/', "\\")))
    .filter(|folder| folder.is_absolute())
}

fn text(root: HKEY, key: PCWSTR, value: PCWSTR) -> Option<String> {
    let mut buffer = [0u16; 1024];
    let mut size = size_of_val(&buffer) as u32;
    // SAFETY: `size` is the buffer's real size, in bytes.
    unsafe {
        RegGetValueW(
            root,
            key,
            value,
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut size),
        )
    }
    .ok()
    .ok()?;
    let end = buffer.iter().position(|unit| *unit == 0)?;
    Some(String::from_utf16_lossy(&buffer[..end])).filter(|text| !text.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_text_and_accepts_an_absence() {
        let windows = w!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion");
        let root = text(HKEY_LOCAL_MACHINE, windows, w!("SystemRoot")).unwrap();
        assert!(PathBuf::from(root).is_dir());
        assert_eq!(text(HKEY_LOCAL_MACHINE, windows, w!("Playprint")), None);
    }
}
