//! เข้ารหัสข้อมูลลับ (token) ด้วย Windows DPAPI: ถอดรหัสได้เฉพาะบัญชี Windows เดียวกันบนเครื่องนี้
use crate::error::{Error, Result};

#[cfg(windows)]
mod imp {
    use super::*;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
    };

    // entropy เพิ่มเติม: โปรแกรมอื่นที่ใช้ DPAPI ของ user เดียวกันจะถอดไม่ได้ถ้าไม่รู้ค่านี้
    const ENTROPY: &[u8] = b"StarMC-Launcher-accounts-v1";

    fn blob(data: &[u8]) -> CRYPT_INTEGER_BLOB {
        CRYPT_INTEGER_BLOB {
            cbData: data.len() as u32,
            pbData: data.as_ptr() as *mut u8,
        }
    }

    unsafe fn take(out: CRYPT_INTEGER_BLOB) -> Vec<u8> {
        let v = unsafe { std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec() };
        unsafe { LocalFree(out.pbData as _) };
        v
    }

    pub fn protect(data: &[u8]) -> Result<Vec<u8>> {
        let input = blob(data);
        let entropy = blob(ENTROPY);
        let mut out = CRYPT_INTEGER_BLOB { cbData: 0, pbData: null_mut() };
        let ok = unsafe {
            CryptProtectData(&input, null(), &entropy, null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out)
        };
        if ok == 0 {
            return Err(Error::msg("เข้ารหัสข้อมูลบัญชีไม่สำเร็จ"));
        }
        Ok(unsafe { take(out) })
    }

    pub fn unprotect(data: &[u8]) -> Result<Vec<u8>> {
        let input = blob(data);
        let entropy = blob(ENTROPY);
        let mut out = CRYPT_INTEGER_BLOB { cbData: 0, pbData: null_mut() };
        let ok = unsafe {
            CryptUnprotectData(&input, null_mut(), &entropy, null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out)
        };
        if ok == 0 {
            return Err(Error::msg("ถอดรหัสข้อมูลบัญชีไม่สำเร็จ (ไฟล์อาจมาจากเครื่องหรือบัญชี Windows อื่น)"));
        }
        Ok(unsafe { take(out) })
    }
}

#[cfg(windows)]
pub use imp::{protect, unprotect};

#[cfg(not(windows))]
pub fn protect(_: &[u8]) -> Result<Vec<u8>> {
    Err(Error::msg("รองรับเฉพาะ Windows"))
}
#[cfg(not(windows))]
pub fn unprotect(_: &[u8]) -> Result<Vec<u8>> {
    Err(Error::msg("รองรับเฉพาะ Windows"))
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn roundtrip() {
        let secret = "refresh-token-ทดสอบ".repeat(200);
        let enc = super::protect(secret.as_bytes()).unwrap();
        assert_ne!(enc, secret.as_bytes());
        assert_eq!(super::unprotect(&enc).unwrap(), secret.as_bytes());
    }
}
