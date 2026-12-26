//! Keeps passwords unreadable for everyone but this user of this computer, with what the system offers for it.
//!
//! The same rules as the App: Windows encrypts for the signed-in user, Linux only when there is a
//! keyring, and macOS is never asked, because its question after every new version of the program would stop the program.

use base64::prelude::*;

/// What encrypts and decrypts a password. Nothing comes back when it is not possible.
#[derive(Clone, Copy)]
pub struct Keys {
    pub seal: fn(&str) -> Option<String>,
    pub open: fn(&str) -> Option<String>,
}

impl Keys {
    /// For made-up data.
    pub const NONE: Self = Self { seal: |text| Some(text.to_owned()), open: |text| Some(text.to_owned()) };

    pub fn of_system() -> Self {
        Self { seal: |text| Some(BASE64_STANDARD.encode(system::seal(text.as_bytes())?)), open: |text| String::from_utf8(system::open(&BASE64_STANDARD.decode(text).ok()?)?).ok() }
    }
}

#[cfg(windows)]
mod system {
    //! The key belongs to the Windows account, and Windows keeps it.

    use windows::{
        Win32::{
            Foundation::{HLOCAL, LocalFree},
            Security::Cryptography::{CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData},
        },
        core::PCWSTR,
    };

    fn blob(data: &[u8]) -> CRYPT_INTEGER_BLOB {
        CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr().cast_mut() }
    }

    /// Copies what Windows made, and gives the memory back.
    fn take(result: CRYPT_INTEGER_BLOB) -> Vec<u8> {
        // SAFETY: Windows says how long its answer is, and that it has to be freed like this.
        unsafe {
            let data = std::slice::from_raw_parts(result.pbData, result.cbData as usize).to_vec();
            LocalFree(Some(HLOCAL(result.pbData.cast())));
            data
        }
    }

    pub fn seal(text: &[u8]) -> Option<Vec<u8>> {
        let mut result = CRYPT_INTEGER_BLOB::default();
        // SAFETY: both blobs live until the call returns, and the input is only read.
        unsafe { CryptProtectData(&blob(text), PCWSTR::null(), None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut result) }.ok()?;
        Some(take(result))
    }

    pub fn open(sealed: &[u8]) -> Option<Vec<u8>> {
        let mut result = CRYPT_INTEGER_BLOB::default();
        // SAFETY: as above.
        unsafe { CryptUnprotectData(&blob(sealed), None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut result) }.ok()?;
        Some(take(result))
    }
}

#[cfg(target_os = "linux")]
mod system {
    //! One random key lies in the keyring of the desktop (GNOME Keyring, KWallet), like Chromium does it for the App.
    //! Without a keyring there is no key, and then no password is kept.

    use std::{collections::HashMap, sync::OnceLock};

    use ring::rand::{SecureRandom, SystemRandom};
    use secret_service::{EncryptionType, blocking::SecretService};

    use super::chest::{self, KEY_LENGTH};

    fn read_key() -> Result<Vec<u8>, secret_service::Error> {
        let service = SecretService::connect(EncryptionType::Dh)?;
        let keyring = service.get_default_collection()?;
        keyring.unlock()?;
        let label = HashMap::from([("application", "RiceCallRust")]);
        if let Some(item) = keyring.search_items(label.clone())?.first() {
            return item.get_secret();
        }
        let mut key = vec![0; KEY_LENGTH];
        SystemRandom::new().fill(&mut key).map_err(|_| secret_service::Error::Unavailable)?;
        keyring.create_item("RiceCallRust", label, &key, true, "application/octet-stream")?;
        Ok(key)
    }

    fn key() -> Option<&'static [u8]> {
        static KEY: OnceLock<Option<Vec<u8>>> = OnceLock::new();
        KEY.get_or_init(|| read_key().inspect_err(|error| eprintln!("passwords are not kept: {error}")).ok()).as_deref()
    }

    pub fn seal(text: &[u8]) -> Option<Vec<u8>> {
        chest::seal(key()?, text)
    }

    pub fn open(sealed: &[u8]) -> Option<Vec<u8>> {
        chest::open(key()?, sealed)
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
mod system {
    pub fn seal(_: &[u8]) -> Option<Vec<u8>> {
        None
    }

    pub fn open(_: &[u8]) -> Option<Vec<u8>> {
        None
    }
}

/// Encrypts with a key that lies elsewhere.
#[cfg(any(test, target_os = "linux"))]
mod chest {
    use ring::{
        aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey},
        rand::{SecureRandom, SystemRandom},
    };

    pub const KEY_LENGTH: usize = 32;

    fn lock(key: &[u8]) -> Option<LessSafeKey> {
        Some(LessSafeKey::new(UnboundKey::new(&AES_256_GCM, key).ok()?))
    }

    /// The random number that belongs to each text comes first.
    pub fn seal(key: &[u8], text: &[u8]) -> Option<Vec<u8>> {
        let mut nonce = [0; NONCE_LEN];
        SystemRandom::new().fill(&mut nonce).ok()?;
        let mut text = text.to_vec();
        lock(key)?.seal_in_place_append_tag(Nonce::assume_unique_for_key(nonce), Aad::empty(), &mut text).ok()?;
        Some([&nonce[..], &text].concat())
    }

    pub fn open(key: &[u8], sealed: &[u8]) -> Option<Vec<u8>> {
        let (nonce, text) = sealed.split_at_checked(NONCE_LEN)?;
        let mut text = text.to_vec();
        let length = lock(key)?.open_in_place(Nonce::try_assume_unique_for_key(nonce).ok()?, Aad::empty(), &mut text).ok()?.len();
        text.truncate(length);
        Some(text)
    }
}

#[cfg(test)]
mod tests {
    use super::{chest::KEY_LENGTH, *};

    #[test]
    fn only_the_same_key_opens() {
        let (one, two) = ([1; KEY_LENGTH], [2; KEY_LENGTH]);
        let sealed = chest::seal(&one, b"secret-1").unwrap();
        assert!(!sealed.windows(6).any(|part| part == b"secret"));
        assert_ne!(chest::seal(&one, b"secret-1").unwrap(), sealed, "the same password never looks the same");
        assert_eq!(chest::open(&one, &sealed).as_deref(), Some(&b"secret-1"[..]));
        assert_eq!(chest::open(&two, &sealed), None);
        assert_eq!(chest::open(&one, &sealed[..5]), None);
        let mut broken = sealed.clone();
        *broken.last_mut().unwrap() ^= 1;
        assert_eq!(chest::open(&one, &broken), None);
    }

    /// macOS would ask the user, so nothing is kept there. On Windows this uses the real encryption.
    #[test]
    #[cfg(any(windows, target_os = "macos"))]
    fn what_this_system_keeps() {
        let keys = Keys::of_system();
        let sealed = (keys.seal)("secret-1");
        assert_eq!(sealed.is_some(), cfg!(windows));
        if let Some(sealed) = sealed {
            assert!(!sealed.contains("secret-1"));
            assert_eq!((keys.open)(&sealed).as_deref(), Some("secret-1"));
        }
        assert_eq!((keys.open)("bm90aGluZw=="), None);
    }
}
