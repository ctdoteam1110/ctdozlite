//! Pure-Rust `SQLCIPHER_CRYPTO_CUSTOM` provider backed by RustCrypto (`aes`, `cbc`, `sha2`, `getrandom`).
//!
//! Eliminates any dependency on OpenSSL, Perl, or NASM across Windows MSVC, Linux glibc 2.31+,
//! and macOS while implementing SQLCipher 4.21's exact `sqlcipher_provider` ABI.

use aes::Aes256;
use cbc::{Decryptor, Encryptor};
use cipher::{BlockDecryptMut, BlockEncryptMut, KeyIvInit};
use generic_array::GenericArray;
use sha2::{Digest, Sha256, Sha512};
use std::ffi::{c_char, c_int, c_void};
use zeroize::Zeroizing;

const SQLITE_OK: c_int = 0;
const SQLITE_ERROR: c_int = 1;

const SQLCIPHER_ENCRYPT: c_int = 1;

const SQLCIPHER_HMAC_SHA1: c_int = 0;
const SQLCIPHER_HMAC_SHA256: c_int = 1;
const SQLCIPHER_HMAC_SHA512: c_int = 2;

const SQLCIPHER_PBKDF2_HMAC_SHA1: c_int = 0;
const SQLCIPHER_PBKDF2_HMAC_SHA256: c_int = 1;
const SQLCIPHER_PBKDF2_HMAC_SHA512: c_int = 2;

const KEY_SZ: c_int = 32;
const IV_SZ: c_int = 16;
const BLOCK_SZ: c_int = 16;

/// Exact C ABI layout matching `struct sqlcipher_provider` in `sqlcipher-src 421.0.0`.
#[repr(C)]
pub struct SqlcipherProvider {
    pub init: Option<unsafe extern "C" fn() -> c_int>,
    pub shutdown: Option<unsafe extern "C" fn()>,
    pub get_provider_name: Option<unsafe extern "C" fn(*mut c_void) -> *const c_char>,
    pub add_random: Option<unsafe extern "C" fn(*mut c_void, *const c_void, c_int) -> c_int>,
    pub random: Option<unsafe extern "C" fn(*mut c_void, *mut c_void, c_int) -> c_int>,
    pub hmac: Option<
        unsafe extern "C" fn(
            *mut c_void,
            c_int,
            *const u8,
            c_int,
            *const u8,
            c_int,
            *const u8,
            c_int,
            *mut u8,
        ) -> c_int,
    >,
    pub kdf: Option<
        unsafe extern "C" fn(
            *mut c_void,
            c_int,
            *const u8,
            c_int,
            *const u8,
            c_int,
            c_int,
            c_int,
            *mut u8,
        ) -> c_int,
    >,
    pub cipher: Option<
        unsafe extern "C" fn(
            *mut c_void,
            c_int,
            *const u8,
            c_int,
            *const u8,
            *const u8,
            c_int,
            *mut u8,
        ) -> c_int,
    >,
    pub get_cipher: Option<unsafe extern "C" fn(*mut c_void) -> *const c_char>,
    pub get_key_sz: Option<unsafe extern "C" fn(*mut c_void) -> c_int>,
    pub get_iv_sz: Option<unsafe extern "C" fn(*mut c_void) -> c_int>,
    pub get_block_sz: Option<unsafe extern "C" fn(*mut c_void) -> c_int>,
    pub get_hmac_sz: Option<unsafe extern "C" fn(*mut c_void, c_int) -> c_int>,
    pub ctx_init: Option<unsafe extern "C" fn(*mut *mut c_void) -> c_int>,
    pub ctx_free: Option<unsafe extern "C" fn(*mut *mut c_void) -> c_int>,
    pub fips_status: Option<unsafe extern "C" fn(*mut c_void) -> c_int>,
    pub get_provider_version: Option<unsafe extern "C" fn(*mut c_void) -> *const c_char>,
    pub next: *mut SqlcipherProvider,
}

static DUMMY_CTX: u8 = 0;

fn sha1_digest(parts: &[&[u8]]) -> [u8; 20] {
    let mut h: [u32; 5] = [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476, 0xc3d2e1f0];
    let mut total_len: u64 = 0;
    let mut block = [0u8; 64];
    let mut used = 0usize;

    let compress = |state: &mut [u32; 5], blk: &[u8; 64]| {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                blk[i * 4],
                blk[i * 4 + 1],
                blk[i * 4 + 2],
                blk[i * 4 + 3],
            ]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let mut a = state[0];
        let mut b = state[1];
        let mut c = state[2];
        let mut d = state[3];
        let mut e = state[4];
        for (i, &wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5a827999u32),
                20..=39 => (b ^ c ^ d, 0x6ed9eba1u32),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8f1bbcdcu32),
                _ => (b ^ c ^ d, 0xca62c1d6u32),
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }
        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
        state[4] = state[4].wrapping_add(e);
    };

    for part in parts {
        total_len = total_len.wrapping_add(part.len() as u64);
        let mut offset = 0usize;
        while offset < part.len() {
            let take = (64 - used).min(part.len() - offset);
            block[used..used + take].copy_from_slice(&part[offset..offset + take]);
            used += take;
            offset += take;
            if used == 64 {
                compress(&mut h, &block);
                used = 0;
            }
        }
    }

    block[used] = 0x80;
    used += 1;
    if used > 56 {
        block[used..64].fill(0);
        compress(&mut h, &block);
        used = 0;
    }
    block[used..56].fill(0);
    block[56..64].copy_from_slice(&(total_len.wrapping_mul(8)).to_be_bytes());
    compress(&mut h, &block);

    let mut out = [0u8; 20];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

fn hmac_sha1(key: &[u8], in1: &[u8], in2: &[u8]) -> [u8; 20] {
    let mut k_block = Zeroizing::new([0u8; 64]);
    if key.len() > 64 {
        let hashed = sha1_digest(&[key]);
        k_block[..20].copy_from_slice(&hashed);
    } else {
        k_block[..key.len()].copy_from_slice(key);
    }
    let mut ipad = Zeroizing::new([0x36u8; 64]);
    let mut opad = Zeroizing::new([0x5cu8; 64]);
    for i in 0..64 {
        ipad[i] ^= k_block[i];
        opad[i] ^= k_block[i];
    }
    let inner = sha1_digest(&[&ipad[..], in1, in2]);
    sha1_digest(&[&opad[..], &inner])
}

fn hmac_sha256(key: &[u8], in1: &[u8], in2: &[u8]) -> [u8; 32] {
    let mut k_block = Zeroizing::new([0u8; 64]);
    if key.len() > 64 {
        let hashed = Sha256::digest(key);
        k_block[..32].copy_from_slice(&hashed);
    } else {
        k_block[..key.len()].copy_from_slice(key);
    }
    let mut ipad = Zeroizing::new([0x36u8; 64]);
    let mut opad = Zeroizing::new([0x5cu8; 64]);
    for i in 0..64 {
        ipad[i] ^= k_block[i];
        opad[i] ^= k_block[i];
    }
    let mut inner = Sha256::new();
    inner.update(&ipad[..]);
    inner.update(in1);
    if !in2.is_empty() {
        inner.update(in2);
    }
    let inner_hash = inner.finalize();
    let mut outer = Sha256::new();
    outer.update(&opad[..]);
    outer.update(inner_hash);
    outer.finalize().into()
}

fn hmac_sha512(key: &[u8], in1: &[u8], in2: &[u8]) -> [u8; 64] {
    let mut k_block = Zeroizing::new([0u8; 128]);
    if key.len() > 128 {
        let hashed = Sha512::digest(key);
        k_block[..64].copy_from_slice(&hashed);
    } else {
        k_block[..key.len()].copy_from_slice(key);
    }
    let mut ipad = Zeroizing::new([0x36u8; 128]);
    let mut opad = Zeroizing::new([0x5cu8; 128]);
    for i in 0..128 {
        ipad[i] ^= k_block[i];
        opad[i] ^= k_block[i];
    }
    let mut inner = Sha512::new();
    inner.update(&ipad[..]);
    inner.update(in1);
    if !in2.is_empty() {
        inner.update(in2);
    }
    let inner_hash = inner.finalize();
    let mut outer = Sha512::new();
    outer.update(&opad[..]);
    outer.update(inner_hash);
    outer.finalize().into()
}

fn pbkdf2_compute(
    pass: &[u8],
    salt: &[u8],
    iterations: u32,
    out: &mut [u8],
    digest_len: usize,
    mac_fn: impl Fn(&[u8], &[u8], &[u8], &mut [u8]),
) {
    let mut written = 0usize;
    let mut block_index = 1u32;
    let mut u = Zeroizing::new(vec![0u8; digest_len]);
    let mut acc = Zeroizing::new(vec![0u8; digest_len]);
    let mut prev = Zeroizing::new(vec![0u8; digest_len]);

    while written < out.len() {
        let be = block_index.to_be_bytes();
        mac_fn(pass, salt, &be, u.as_mut_slice());
        acc.copy_from_slice(u.as_slice());
        for _ in 1..iterations {
            prev.copy_from_slice(u.as_slice());
            mac_fn(pass, prev.as_slice(), &[], u.as_mut_slice());
            for (dst, &src) in acc.iter_mut().zip(u.iter()) {
                *dst ^= src;
            }
        }
        let take = (out.len() - written).min(digest_len);
        out[written..written + take].copy_from_slice(&acc[..take]);
        written += take;
        block_index = block_index.wrapping_add(1);
    }
}

unsafe extern "C" fn provider_get_name(_ctx: *mut c_void) -> *const c_char {
    c"ctdo-rustcrypto".as_ptr()
}

unsafe extern "C" fn provider_get_version(_ctx: *mut c_void) -> *const c_char {
    c"1.0.0".as_ptr()
}

unsafe extern "C" fn provider_add_random(
    _ctx: *mut c_void,
    _buffer: *const c_void,
    _length: c_int,
) -> c_int {
    SQLITE_OK
}

unsafe extern "C" fn provider_random(
    _ctx: *mut c_void,
    buffer: *mut c_void,
    length: c_int,
) -> c_int {
    if buffer.is_null() || length < 0 {
        return SQLITE_ERROR;
    }
    if length == 0 {
        return SQLITE_OK;
    }
    let slice = unsafe { std::slice::from_raw_parts_mut(buffer.cast::<u8>(), length as usize) };
    if getrandom::fill(slice).is_ok() {
        SQLITE_OK
    } else {
        SQLITE_ERROR
    }
}

unsafe extern "C" fn provider_hmac(
    _ctx: *mut c_void,
    algorithm: c_int,
    hmac_key: *const u8,
    key_sz: c_int,
    in_ptr: *const u8,
    in_sz: c_int,
    in2_ptr: *const u8,
    in2_sz: c_int,
    out_ptr: *mut u8,
) -> c_int {
    if in_ptr.is_null() || out_ptr.is_null() || key_sz < 0 || in_sz < 0 || in2_sz < 0 {
        return SQLITE_ERROR;
    }
    if hmac_key.is_null() && key_sz > 0 {
        return SQLITE_ERROR;
    }
    let key = if key_sz == 0 {
        &[][..]
    } else {
        unsafe { std::slice::from_raw_parts(hmac_key, key_sz as usize) }
    };
    let in1 = unsafe { std::slice::from_raw_parts(in_ptr, in_sz as usize) };
    let in2 = if in2_ptr.is_null() || in2_sz == 0 {
        &[][..]
    } else {
        unsafe { std::slice::from_raw_parts(in2_ptr, in2_sz as usize) }
    };
    match algorithm {
        SQLCIPHER_HMAC_SHA1 => {
            let mac = hmac_sha1(key, in1, in2);
            let out = unsafe { std::slice::from_raw_parts_mut(out_ptr, 20) };
            out.copy_from_slice(&mac);
            SQLITE_OK
        }
        SQLCIPHER_HMAC_SHA256 => {
            let mac = hmac_sha256(key, in1, in2);
            let out = unsafe { std::slice::from_raw_parts_mut(out_ptr, 32) };
            out.copy_from_slice(&mac);
            SQLITE_OK
        }
        SQLCIPHER_HMAC_SHA512 => {
            let mac = hmac_sha512(key, in1, in2);
            let out = unsafe { std::slice::from_raw_parts_mut(out_ptr, 64) };
            out.copy_from_slice(&mac);
            SQLITE_OK
        }
        _ => SQLITE_ERROR,
    }
}

unsafe extern "C" fn provider_kdf(
    _ctx: *mut c_void,
    algorithm: c_int,
    pass_ptr: *const u8,
    pass_sz: c_int,
    salt_ptr: *const u8,
    salt_sz: c_int,
    workfactor: c_int,
    key_sz: c_int,
    out_ptr: *mut u8,
) -> c_int {
    if out_ptr.is_null() || workfactor <= 0 || key_sz <= 0 || pass_sz < 0 || salt_sz < 0 {
        return SQLITE_ERROR;
    }
    if (pass_ptr.is_null() && pass_sz > 0) || (salt_ptr.is_null() && salt_sz > 0) {
        return SQLITE_ERROR;
    }
    let pass = if pass_sz == 0 {
        &[][..]
    } else {
        unsafe { std::slice::from_raw_parts(pass_ptr, pass_sz as usize) }
    };
    let salt = if salt_sz == 0 {
        &[][..]
    } else {
        unsafe { std::slice::from_raw_parts(salt_ptr, salt_sz as usize) }
    };
    let out = unsafe { std::slice::from_raw_parts_mut(out_ptr, key_sz as usize) };
    let iter = workfactor as u32;
    match algorithm {
        SQLCIPHER_PBKDF2_HMAC_SHA1 => {
            pbkdf2_compute(pass, salt, iter, out, 20, |k, a, b, dst| {
                dst.copy_from_slice(&hmac_sha1(k, a, b));
            });
            SQLITE_OK
        }
        SQLCIPHER_PBKDF2_HMAC_SHA256 => {
            pbkdf2_compute(pass, salt, iter, out, 32, |k, a, b, dst| {
                dst.copy_from_slice(&hmac_sha256(k, a, b));
            });
            SQLITE_OK
        }
        SQLCIPHER_PBKDF2_HMAC_SHA512 => {
            pbkdf2_compute(pass, salt, iter, out, 64, |k, a, b, dst| {
                dst.copy_from_slice(&hmac_sha512(k, a, b));
            });
            SQLITE_OK
        }
        _ => SQLITE_ERROR,
    }
}

unsafe extern "C" fn provider_cipher(
    _ctx: *mut c_void,
    mode: c_int,
    key_ptr: *const u8,
    key_sz: c_int,
    iv_ptr: *const u8,
    in_ptr: *const u8,
    in_sz: c_int,
    out_ptr: *mut u8,
) -> c_int {
    if key_ptr.is_null()
        || iv_ptr.is_null()
        || in_ptr.is_null()
        || out_ptr.is_null()
        || key_sz != KEY_SZ
        || in_sz < 0
        || in_sz % BLOCK_SZ != 0
    {
        return SQLITE_ERROR;
    }
    if in_sz == 0 {
        return SQLITE_OK;
    }
    let key = unsafe { std::slice::from_raw_parts(key_ptr, KEY_SZ as usize) };
    let iv = unsafe { std::slice::from_raw_parts(iv_ptr, IV_SZ as usize) };
    let input = unsafe { std::slice::from_raw_parts(in_ptr, in_sz as usize) };
    let mut buf = Zeroizing::new(input.to_vec());

    if mode == SQLCIPHER_ENCRYPT {
        let Ok(mut enc) = Encryptor::<Aes256>::new_from_slices(key, iv) else {
            return SQLITE_ERROR;
        };
        for chunk in buf.chunks_exact_mut(BLOCK_SZ as usize) {
            enc.encrypt_block_mut(GenericArray::from_mut_slice(chunk));
        }
    } else {
        let Ok(mut dec) = Decryptor::<Aes256>::new_from_slices(key, iv) else {
            return SQLITE_ERROR;
        };
        for chunk in buf.chunks_exact_mut(BLOCK_SZ as usize) {
            dec.decrypt_block_mut(GenericArray::from_mut_slice(chunk));
        }
    }

    let out = unsafe { std::slice::from_raw_parts_mut(out_ptr, in_sz as usize) };
    out.copy_from_slice(buf.as_slice());
    SQLITE_OK
}

unsafe extern "C" fn provider_get_cipher(_ctx: *mut c_void) -> *const c_char {
    c"aes-256-cbc".as_ptr()
}

unsafe extern "C" fn provider_get_key_sz(_ctx: *mut c_void) -> c_int {
    KEY_SZ
}

unsafe extern "C" fn provider_get_iv_sz(_ctx: *mut c_void) -> c_int {
    IV_SZ
}

unsafe extern "C" fn provider_get_block_sz(_ctx: *mut c_void) -> c_int {
    BLOCK_SZ
}

unsafe extern "C" fn provider_get_hmac_sz(_ctx: *mut c_void, algorithm: c_int) -> c_int {
    match algorithm {
        SQLCIPHER_HMAC_SHA1 => 20,
        SQLCIPHER_HMAC_SHA256 => 32,
        SQLCIPHER_HMAC_SHA512 => 64,
        _ => 0,
    }
}

unsafe extern "C" fn provider_ctx_init(ctx: *mut *mut c_void) -> c_int {
    if ctx.is_null() {
        return SQLITE_ERROR;
    }
    unsafe {
        *ctx = (&DUMMY_CTX as *const u8).cast_mut().cast::<c_void>();
    }
    SQLITE_OK
}

unsafe extern "C" fn provider_ctx_free(ctx: *mut *mut c_void) -> c_int {
    if !ctx.is_null() {
        unsafe {
            *ctx = std::ptr::null_mut();
        }
    }
    SQLITE_OK
}

unsafe extern "C" fn provider_fips_status(_ctx: *mut c_void) -> c_int {
    0
}

/// Entry point invoked by SQLCipher compiled with
/// `-DSQLCIPHER_CRYPTO_CUSTOM=ctdo_sqlcipher_provider_setup`.
///
/// # Safety
/// `p` must be a valid, writable pointer to a `sqlcipher_provider` struct allocated by SQLCipher.
#[no_mangle]
pub unsafe extern "C" fn ctdo_sqlcipher_provider_setup(p: *mut SqlcipherProvider) -> c_int {
    if p.is_null() {
        return SQLITE_ERROR;
    }
    unsafe {
        (*p).init = None;
        (*p).shutdown = None;
        (*p).get_provider_name = Some(provider_get_name);
        (*p).add_random = Some(provider_add_random);
        (*p).random = Some(provider_random);
        (*p).hmac = Some(provider_hmac);
        (*p).kdf = Some(provider_kdf);
        (*p).cipher = Some(provider_cipher);
        (*p).get_cipher = Some(provider_get_cipher);
        (*p).get_key_sz = Some(provider_get_key_sz);
        (*p).get_iv_sz = Some(provider_get_iv_sz);
        (*p).get_block_sz = Some(provider_get_block_sz);
        (*p).get_hmac_sz = Some(provider_get_hmac_sz);
        (*p).ctx_init = Some(provider_ctx_init);
        (*p).ctx_free = Some(provider_ctx_free);
        (*p).fips_status = Some(provider_fips_status);
        (*p).get_provider_version = Some(provider_get_version);
        (*p).next = std::ptr::null_mut();
    }
    SQLITE_OK
}

/// Force the linker to retain [`ctdo_sqlcipher_provider_setup`] in every final binary.
pub fn ensure_linked() {
    let ptr = ctdo_sqlcipher_provider_setup as *const ();
    std::hint::black_box(ptr);
}
