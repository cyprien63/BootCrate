//! Optional ChaCha20-Poly1305 encryption with Argon2id key derivation.
//!
//! Container layout (all integers little-endian):
//!
//! ```text
//! offset  size  field
//! 0       8     magic "BCRATE01"
//! 8       1     container version (1)
//! 9       1     flags (bit 0 = encrypted)
//! 10      1     kdf id (1 = Argon2id)
//! 11      1     cipher id (1 = ChaCha20-Poly1305)
//! 12      4     plaintext chunk size (default 1 MiB)
//! 16      16    Argon2 salt (zeros when unencrypted)
//! 32      12    base nonce (zeros when unencrypted)
//! 44      4     Argon2 memory cost (KiB)
//! 48      4     Argon2 iterations
//! 52      4     Argon2 parallelism
//! 56      8     reserved (zeros)
//! ```
//!
//! Payload is a zstd stream split into chunks. Each chunk is encrypted with
//! `nonce = base_nonce[0..4] || chunk_index_be[8]` and the fixed AAD
//! `b"BootCrate/v1"`. Chunk ciphertext length is `plaintext_len + 16` (Poly1305
//! tag); the final chunk may be shorter. This is a simple, well-understood
//! chunked AEAD format that can be streamed in constant memory.

use anyhow::{bail, Context, Result};
use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, Payload};
use chacha20poly1305::{ChaCha20Poly1305, Key, KeyInit, Nonce};
use rand::rngs::OsRng;
use rand::RngCore;
use std::io::{self, Read, Write};

pub const MAGIC: &[u8; 8] = b"BCRATE01";
pub const CONTAINER_VERSION: u8 = 1;
pub const HEADER_LEN: usize = 64;
pub const CHUNK_SIZE: usize = 1024 * 1024;
pub const TAG_LEN: usize = 16;
pub const SALT_LEN: usize = 16;
pub const NONCE_LEN: usize = 12;
const AAD: &[u8] = b"BootCrate/v1";
const KDF_ARGON2ID: u8 = 1;
const CIPHER_CHACHA20: u8 = 1;

#[derive(Clone, Copy, Debug)]
pub struct KdfParams {
    /// Memory cost in KiB.
    pub m_cost: u32,
    pub t_cost: u32,
    pub p_cost: u32,
}

impl Default for KdfParams {
    fn default() -> Self {
        // 64 MiB / 3 iterations is a good desktop default and stays fast
        // enough to open an archive interactively.
        Self {
            m_cost: 64 * 1024,
            t_cost: 3,
            p_cost: 1,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ContainerHeader {
    pub encrypted: bool,
    pub chunk_size: usize,
    pub salt: [u8; SALT_LEN],
    pub nonce: [u8; NONCE_LEN],
    pub kdf: KdfParams,
}

impl ContainerHeader {
    pub fn plain(chunk_size: usize) -> Self {
        Self {
            encrypted: false,
            chunk_size,
            salt: [0u8; SALT_LEN],
            nonce: [0u8; NONCE_LEN],
            kdf: KdfParams::default(),
        }
    }

    pub fn encrypted(chunk_size: usize, kdf: KdfParams) -> Self {
        let mut salt = [0u8; SALT_LEN];
        let mut nonce = [0u8; NONCE_LEN];
        OsRng.fill_bytes(&mut salt);
        OsRng.fill_bytes(&mut nonce);
        Self {
            encrypted: true,
            chunk_size,
            salt,
            nonce,
            kdf,
        }
    }

    pub fn encode(&self) -> [u8; HEADER_LEN] {
        let mut out = [0u8; HEADER_LEN];
        out[0..8].copy_from_slice(MAGIC);
        out[8] = CONTAINER_VERSION;
        out[9] = if self.encrypted { 1 } else { 0 };
        out[10] = KDF_ARGON2ID;
        out[11] = CIPHER_CHACHA20;
        out[12..16].copy_from_slice(&(self.chunk_size as u32).to_le_bytes());
        out[16..32].copy_from_slice(&self.salt);
        out[32..44].copy_from_slice(&self.nonce);
        out[44..48].copy_from_slice(&self.kdf.m_cost.to_le_bytes());
        out[48..52].copy_from_slice(&self.kdf.t_cost.to_le_bytes());
        out[52..56].copy_from_slice(&self.kdf.p_cost.to_le_bytes());
        out
    }

    pub fn decode(bytes: &[u8; HEADER_LEN]) -> Result<Self> {
        if &bytes[0..8] != MAGIC {
            bail!("ce fichier n'est pas une archive BootCrate (magic invalide)");
        }
        let version = bytes[8];
        if version != CONTAINER_VERSION {
            bail!("version de conteneur non supportée: {version}");
        }
        let flags = bytes[9];
        let encrypted = flags & 1 != 0;
        let kdf_id = bytes[10];
        let cipher_id = bytes[11];
        if encrypted {
            if kdf_id != KDF_ARGON2ID {
                bail!("KDF inconnu: {kdf_id}");
            }
            if cipher_id != CIPHER_CHACHA20 {
                bail!("chiffrement inconnu: {cipher_id}");
            }
        }
        let chunk_size = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
        if !(4096..=16 * 1024 * 1024).contains(&chunk_size) {
            bail!("taille de chunk invalide: {chunk_size}");
        }
        let mut salt = [0u8; SALT_LEN];
        salt.copy_from_slice(&bytes[16..32]);
        let mut nonce = [0u8; NONCE_LEN];
        nonce.copy_from_slice(&bytes[32..44]);
        let kdf = KdfParams {
            m_cost: u32::from_le_bytes(bytes[44..48].try_into().unwrap()),
            t_cost: u32::from_le_bytes(bytes[48..52].try_into().unwrap()),
            p_cost: u32::from_le_bytes(bytes[52..56].try_into().unwrap()),
        };
        if encrypted && (kdf.m_cost < 8 * 1024 || kdf.t_cost == 0 || kdf.p_cost == 0) {
            bail!("paramètres Argon2 invalides dans l'en-tête");
        }
        Ok(Self {
            encrypted,
            chunk_size,
            salt,
            nonce,
            kdf,
        })
    }

    pub fn read_from<R: Read>(reader: &mut R) -> Result<Self> {
        let mut bytes = [0u8; HEADER_LEN];
        reader
            .read_exact(&mut bytes)
            .context("lecture de l'en-tête de l'archive")?;
        Self::decode(&bytes)
    }
}

pub fn derive_key(password: &str, salt: &[u8], kdf: KdfParams) -> Result<[u8; 32]> {
    let params = Params::new(kdf.m_cost, kdf.t_cost, kdf.p_cost, Some(32))
        .map_err(|e| anyhow::anyhow!("paramètres Argon2 invalides: {e}"))?;
    let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut key = [0u8; 32];
    argon
        .hash_password_into(password.as_bytes(), salt, &mut key)
        .map_err(|e| anyhow::anyhow!("dérivation de clé impossible: {e}"))?;
    Ok(key)
}

fn chunk_nonce(base: &[u8; NONCE_LEN], index: u64) -> [u8; NONCE_LEN] {
    let mut nonce = *base;
    nonce[4..12].copy_from_slice(&index.to_be_bytes());
    nonce
}

fn new_cipher(password: &str, header: &ContainerHeader) -> Result<ChaCha20Poly1305> {
    let key = derive_key(password, &header.salt, header.kdf)?;
    Ok(ChaCha20Poly1305::new(Key::from_slice(&key)))
}

// ---------------------------------------------------------------------------
// Streaming writer
// ---------------------------------------------------------------------------

pub struct EncryptWriter<W: Write> {
    inner: W,
    cipher: Option<ChaCha20Poly1305>,
    nonce: [u8; NONCE_LEN],
    chunk_size: usize,
    buffer: Vec<u8>,
    index: u64,
}

impl<W: Write> EncryptWriter<W> {
    pub fn new(mut inner: W, password: Option<&str>) -> Result<Self> {
        let header = match password.filter(|p| !p.is_empty()) {
            Some(_) => ContainerHeader::encrypted(CHUNK_SIZE, KdfParams::default()),
            None => ContainerHeader::plain(CHUNK_SIZE),
        };
        inner.write_all(&header.encode())?;
        let cipher = match password.filter(|p| !p.is_empty()) {
            Some(p) => Some(new_cipher(p, &header)?),
            None => None,
        };
        Ok(Self {
            inner,
            cipher,
            nonce: header.nonce,
            chunk_size: header.chunk_size,
            buffer: Vec::with_capacity(header.chunk_size * 2),
            index: 0,
        })
    }

    fn write_chunk(&mut self, chunk: &[u8], last: bool) -> io::Result<()> {
        match &self.cipher {
            None => self.inner.write_all(chunk),
            Some(cipher) => {
                let nonce = chunk_nonce(&self.nonce, self.index);
                self.index += 1;
                if !last {
                    // The stream format has no explicit marker; every non-final
                    // chunk is exactly chunk_size bytes. Keep this invariant.
                    debug_assert_eq!(chunk.len(), self.chunk_size);
                }
                let ciphertext = cipher
                    .encrypt(
                        Nonce::from_slice(&nonce),
                        Payload {
                            msg: chunk,
                            aad: AAD,
                        },
                    )
                    .map_err(|_| io::Error::other("chiffrement échoué"))?;
                self.inner.write_all(&ciphertext)
            }
        }
    }

    /// Flush the final chunk and return the inner writer.
    pub fn finish(mut self) -> Result<W> {
        while self.buffer.len() > self.chunk_size {
            let chunk: Vec<u8> = self.buffer.drain(..self.chunk_size).collect();
            self.write_chunk(&chunk, false)?;
        }
        let last = std::mem::take(&mut self.buffer);
        self.write_chunk(&last, true)?;
        self.inner.flush()?;
        Ok(self.inner)
    }
}

impl<W: Write> Write for EncryptWriter<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.buffer.extend_from_slice(buf);
        while self.buffer.len() > self.chunk_size {
            let chunk: Vec<u8> = self.buffer.drain(..self.chunk_size).collect();
            self.write_chunk(&chunk, false)?;
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        // Never flush the plaintext buffer here: the final chunk is only
        // written by `finish`, because it needs the AEAD "last chunk" marker.
        self.inner.flush()
    }
}

// ---------------------------------------------------------------------------
// Streaming reader
// ---------------------------------------------------------------------------

pub struct DecryptReader<R: Read> {
    inner: R,
    #[allow(dead_code)]
    header: ContainerHeader,
    cipher: Option<ChaCha20Poly1305>,
    nonce: [u8; NONCE_LEN],
    chunk_size: usize,
    index: u64,
    plain: Vec<u8>,
    pos: usize,
    carry: Option<u8>,
    eof: bool,
}

impl<R: Read> DecryptReader<R> {
    pub fn new(mut inner: R, password: Option<&str>) -> Result<Self> {
        let header = ContainerHeader::read_from(&mut inner)?;
        let cipher = if header.encrypted {
            let password = password
                .filter(|p| !p.is_empty())
                .context("cette archive est chiffrée: mot de passe requis")?;
            Some(new_cipher(password, &header)?)
        } else {
            None
        };
        Ok(Self {
            inner,
            header: header.clone(),
            cipher,
            nonce: header.nonce,
            chunk_size: header.chunk_size,
            index: 0,
            plain: Vec::new(),
            pos: 0,
            carry: None,
            eof: false,
        })
    }

    fn read_ciphertext_chunk(&mut self) -> io::Result<Vec<u8>> {
        let target = self.chunk_size + TAG_LEN;
        let mut buf = vec![0u8; target];
        let mut filled = 0usize;
        if let Some(byte) = self.carry.take() {
            buf[0] = byte;
            filled = 1;
        }
        while filled < target {
            match self.inner.read(&mut buf[filled..]) {
                Ok(0) => break,
                Ok(n) => filled += n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            }
        }
        buf.truncate(filled);
        Ok(buf)
    }

    fn load_chunk(&mut self) -> io::Result<()> {
        let ciphertext = self.read_ciphertext_chunk()?;
        if ciphertext.is_empty() {
            self.eof = true;
            return Ok(());
        }
        if ciphertext.len() < TAG_LEN {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "chunk chiffré tronqué",
            ));
        }

        let mut last = ciphertext.len() < self.chunk_size + TAG_LEN;
        if !last {
            // Full chunk: check whether another chunk follows.
            let mut probe = [0u8; 1];
            loop {
                match self.inner.read(&mut probe) {
                    Ok(0) => {
                        last = true;
                        break;
                    }
                    Ok(_) => {
                        self.carry = Some(probe[0]);
                        break;
                    }
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                    Err(e) => return Err(e),
                }
            }
        }

        let plain =
            match &self.cipher {
                None => ciphertext,
                Some(cipher) => {
                    let nonce = chunk_nonce(&self.nonce, self.index);
                    let result = cipher.decrypt(
                        Nonce::from_slice(&nonce),
                        Payload {
                            msg: &ciphertext,
                            aad: AAD,
                        },
                    );
                    match result {
                        Ok(p) => p,
                        Err(_) => return Err(io::Error::new(
                            io::ErrorKind::InvalidData,
                            "déchiffrement impossible: mot de passe invalide ou archive corrompue",
                        )),
                    }
                }
            };
        self.index += 1;
        if last {
            self.eof = true;
        }
        self.plain = plain;
        self.pos = 0;
        Ok(())
    }
}

impl<R: Read> Read for DecryptReader<R> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if out.is_empty() {
            return Ok(0);
        }
        // Unencrypted archives still have the 64-byte header, consumed by
        // `new`; the rest is a plain zstd stream.
        if self.cipher.is_none() {
            return self.inner.read(out);
        }
        loop {
            if self.pos < self.plain.len() {
                let available = self.plain.len() - self.pos;
                let n = available.min(out.len());
                out[..n].copy_from_slice(&self.plain[self.pos..self.pos + n]);
                self.pos += n;
                return Ok(n);
            }
            if self.eof {
                return Ok(0);
            }
            self.load_chunk()?;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    fn roundtrip(data: &[u8], password: Option<&str>) {
        let mut writer = EncryptWriter::new(Vec::new(), password).unwrap();
        for slice in data.chunks(777) {
            writer.write_all(slice).unwrap();
        }
        let encoded = writer.finish().unwrap();
        assert!(encoded.starts_with(MAGIC));
        let mut reader = DecryptReader::new(encoded.as_slice(), password).unwrap();
        let mut decoded = Vec::new();
        reader.read_to_end(&mut decoded).unwrap();
        assert_eq!(decoded, data);
    }

    #[test]
    fn plain_roundtrip() {
        roundtrip(b"hello bootcrate", None);
    }

    #[test]
    fn encrypted_roundtrip_many_chunks() {
        let mut data = vec![0u8; CHUNK_SIZE * 2 + 123];
        for (i, b) in data.iter_mut().enumerate() {
            *b = (i % 251) as u8;
        }
        roundtrip(&data, Some("correct horse battery staple"));
    }

    #[test]
    fn exact_chunk_size_roundtrip() {
        let data = vec![7u8; CHUNK_SIZE];
        roundtrip(&data, Some("secret"));
    }

    #[test]
    fn wrong_password_fails() {
        let mut writer = EncryptWriter::new(Vec::new(), Some("right")).unwrap();
        writer.write_all(b"payload").unwrap();
        let encoded = writer.finish().unwrap();
        let mut reader = DecryptReader::new(encoded.as_slice(), Some("wrong")).unwrap();
        let mut decoded = Vec::new();
        assert!(reader.read_to_end(&mut decoded).is_err());
    }
}
