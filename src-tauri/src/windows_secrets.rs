//! User-scoped Windows DPAPI storage; ciphertext only is written to disk.
use sha2::{Digest, Sha256};
use std::{io::Read, path::PathBuf};
use windows_sys::Win32::{
    Foundation::LocalFree,
    Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
    },
};
fn path(account: &str) -> Result<PathBuf, String> {
    let base = directories::BaseDirs::new().ok_or("无法定位 Windows 密钥目录")?;
    Ok(base
        .data_local_dir()
        .join("ai.opengod.freevpn/secrets")
        .join(format!(
            "{}.dpapi",
            crate::upstream::hash(account.as_bytes())
        )))
}
fn transform(data: &[u8], account: &str, encrypt: bool) -> Result<Vec<u8>, String> {
    let input = CRYPT_INTEGER_BLOB {
        cbData: data.len() as u32,
        pbData: data.as_ptr().cast_mut(),
    };
    let entropy = CRYPT_INTEGER_BLOB {
        cbData: account.len() as u32,
        pbData: account.as_ptr().cast_mut(),
    };
    let mut output = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };
    let ok = unsafe {
        if encrypt {
            CryptProtectData(
                &input,
                std::ptr::null(),
                &entropy,
                std::ptr::null(),
                std::ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        } else {
            CryptUnprotectData(
                &input,
                std::ptr::null_mut(),
                &entropy,
                std::ptr::null(),
                std::ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        }
    };
    if ok == 0 {
        return Err("Windows 用户密钥保护失败".into());
    }
    let bytes =
        unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec() };
    unsafe {
        std::ptr::write_bytes(output.pbData, 0, output.cbData as usize);
        LocalFree(output.pbData.cast());
    }
    Ok(bytes)
}
pub(crate) fn exists(account: &str) -> bool {
    path(account).is_ok_and(|p| p.is_file())
}
pub(crate) fn get(account: &str) -> Result<String, String> {
    let file = std::fs::File::open(path(account)?).map_err(|_| "请先保存 AI 密钥")?;
    let mut bytes = vec![];
    file.take(32769)
        .read_to_end(&mut bytes)
        .map_err(|_| "无法读取 Windows 密钥")?;
    if bytes.len() > 32768 {
        return Err("Windows 密钥文件无效".into());
    }
    String::from_utf8(transform(&bytes, account, false)?).map_err(|_| "Windows 密钥数据无效".into())
}
pub(crate) fn set(account: &str, value: &str) -> Result<(), String> {
    if value.trim().is_empty() || value.len() > 8192 || value.chars().any(char::is_control) {
        return Err("AI 密钥无效".into());
    }
    let path = path(account)?;
    crate::engine::private_dir(path.parent().unwrap()).map_err(|_| "无法准备 Windows 密钥目录")?;
    crate::engine::private_write(&path, &transform(value.trim().as_bytes(), account, true)?)
        .map_err(|_| "无法保存 Windows 加密密钥".into())
}
pub(crate) fn delete(account: &str) -> Result<(), String> {
    match std::fs::remove_file(path(account)?) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err("无法删除 Windows 加密密钥".into()),
    }
}
