//! Seals words with a key that is made of a master password. On the disk there is only what is
//! sealed, and the key lives in a page of memory that is never written to the swap.

use std::ptr::{self, NonNull};

use anyhow::{Context, Result, anyhow, ensure};
use argon2::{Algorithm, Argon2, Block, Params, Version};
use base64::{Engine, engine::general_purpose::STANDARD};
use chacha20poly1305::{
    XChaCha20Poly1305, XNonce,
    aead::{Aead, KeyInit, Payload},
};
use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, Zeroizing};

const KEY: usize = 32;
const SALT: usize = 16;
const NONCE: usize = 24;
/// In KiB. Every guess of a thief costs as much.
const MEMORY: u32 = if cfg!(test) { 64 } else { 256 * 1024 };
const PASSES: u32 = 3;
/// A file that was tampered with may not take all the memory.
const MOST: u32 = 1024 * 1024;
/// What is sealed for the check of a password can not pass for a note, and the other way round.
const CHECK: &[u8] = b"chili-shell vault check 1";
const WORDS: &[u8] = b"chili-shell vault words 1";

/// How the key is made of the password, and something to know the right one by.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Vault {
    salt: String,
    memory: u32,
    passes: u32,
    check: String,
}

/// The key, in a page of its own that is wiped when it is dropped.
pub struct Key(NonNull<[u8; KEY]>);

// Nobody else has the pointer.
unsafe impl Send for Key {}

impl Key {
    fn new() -> Result<Self> {
        let size = page();
        let at = unsafe {
            libc::mmap(ptr::null_mut(), size, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_PRIVATE | libc::MAP_ANONYMOUS, -1, 0)
        };
        ensure!(at != libc::MAP_FAILED, "no memory for the key: {}", std::io::Error::last_os_error());
        let key = Self(NonNull::new(at.cast()).context("no memory for the key")?);
        // It stays out of the swap, and out of what is left of a program that fell.
        let locked = unsafe { libc::mlock(at, size) == 0 && libc::madvise(at, size, libc::MADV_DONTDUMP) == 0 };
        ensure!(locked, "the memory of the key can not be locked: {}", std::io::Error::last_os_error());
        Ok(key)
    }

    fn bytes(&self) -> &[u8; KEY] {
        unsafe { self.0.as_ref() }
    }

    fn cipher(&self) -> XChaCha20Poly1305 {
        XChaCha20Poly1305::new(self.bytes().into())
    }

    fn close(&self, words: &[u8], kind: &[u8]) -> Result<String> {
        let mut nonce = [0; NONCE];
        random(&mut nonce)?;
        let sealed = self
            .cipher()
            .encrypt(&XNonce::from(nonce), Payload { msg: words, aad: kind })
            .map_err(|_| anyhow!("it can not be sealed"))?;
        Ok(STANDARD.encode([&nonce[..], &sealed].concat()))
    }

    fn open(&self, sealed: &str, kind: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
        let sealed = STANDARD.decode(sealed).context("what is sealed is damaged")?;
        let (nonce, sealed) = sealed.split_first_chunk::<NONCE>().context("what is sealed is damaged")?;
        self.cipher()
            .decrypt(&XNonce::from(*nonce), Payload { msg: sealed, aad: kind })
            .map(Zeroizing::new)
            .map_err(|_| anyhow!("another key, or what is sealed is damaged"))
    }

    pub fn seal(&self, words: &str) -> Result<String> {
        self.close(words.as_bytes(), WORDS)
    }

    pub fn unseal(&self, sealed: &str) -> Result<Zeroizing<String>> {
        let words = self.open(sealed, WORDS)?;
        Ok(Zeroizing::new(std::str::from_utf8(&words).context("these are not words")?.to_owned()))
    }
}

impl Drop for Key {
    fn drop(&mut self) {
        unsafe {
            self.0.as_mut().zeroize();
            // Unmapping unlocks it too.
            libc::munmap(self.0.as_ptr().cast(), page());
        }
    }
}

fn page() -> usize {
    usize::try_from(unsafe { libc::sysconf(libc::_SC_PAGESIZE) }).unwrap_or(4096)
}

fn random(bytes: &mut [u8]) -> Result<()> {
    getrandom::fill(bytes).map_err(|error| anyhow!("no random numbers: {error}"))
}

impl Vault {
    /// Another vault, with another key even for the same password. It takes a while.
    pub fn new(password: &str) -> Result<(Self, Key)> {
        let mut salt = [0; SALT];
        random(&mut salt)?;
        let mut vault = Self { salt: STANDARD.encode(salt), memory: MEMORY, passes: PASSES, check: String::new() };
        let key = vault.derive(password)?;
        vault.check = key.close(CHECK, CHECK)?;
        Ok((vault, key))
    }

    /// The key, or nothing if the password is wrong. It takes a while.
    pub fn unlock(&self, password: &str) -> Result<Option<Key>> {
        let key = self.derive(password)?;
        Ok(key.open(&self.check, CHECK).is_ok().then_some(key))
    }

    fn derive(&self, password: &str) -> Result<Key> {
        ensure!(self.memory <= MOST && self.passes <= 64, "the vault asks for too much");
        let salt = STANDARD.decode(&self.salt).context("the salt is damaged")?;
        let params = Params::new(self.memory, self.passes, 1, Some(KEY)).map_err(|e| anyhow!("{e}"))?;
        let mut key = Key::new()?;
        // The key can be told from what is left here, so it is wiped as well.
        let mut blocks = Zeroizing::new(vec![Block::default(); params.block_count()]);
        Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
            .hash_password_into_with_memory(password.as_bytes(), &salt, unsafe { key.0.as_mut() }, &mut blocks[..])
            .map_err(|e| anyhow!("{e}"))?;
        Ok(key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_right_password_opens() {
        let (vault, key) = Vault::new("correct horse").unwrap();
        let sealed = key.seal("bank\nпароль").unwrap();
        drop(key);
        assert!(vault.unlock("correct hors").unwrap().is_none());
        let key = vault.unlock("correct horse").unwrap().unwrap();
        assert_eq!(key.unseal(&sealed).unwrap().as_str(), "bank\nпароль");
        let (_, other) = Vault::new("correct horse").unwrap();
        assert!(other.unseal(&sealed).is_err());
    }

    #[test]
    fn what_was_changed_does_not_open() {
        let (vault, key) = Vault::new("a").unwrap();
        let sealed = key.seal("words").unwrap();
        assert_ne!(sealed, key.seal("words").unwrap());
        let mut bytes = STANDARD.decode(&sealed).unwrap();
        *bytes.last_mut().unwrap() ^= 1;
        assert!(key.unseal(&STANDARD.encode(bytes)).is_err());
        assert!(key.unseal("").is_err());
        assert!(key.unseal(&vault.check).is_err());
        assert!(Vault { memory: u32::MAX, ..vault }.unlock("a").is_err());
    }

    #[test]
    fn a_vault_survives_the_disk() {
        let (vault, key) = Vault::new("пароль").unwrap();
        let text = serde_json::to_string(&(&vault, key.seal("x").unwrap())).unwrap();
        let (read, sealed): (Vault, String) = serde_json::from_str(&text).unwrap();
        assert_eq!(read, vault);
        assert_eq!(read.unlock("пароль").unwrap().unwrap().unseal(&sealed).unwrap().as_str(), "x");
    }
}
