//! Перепаковка APK игры и подпись по схеме APK Signature Scheme v2.
//!
//! Зачем это нужно: игра ставится из готового APK, у которого в манифесте объявлена
//! категория `LAUNCHER` — из-за неё после установки на рабочем столе появляется иконка.
//! Лаунчер перед установкой заменяет строку категории в бинарном манифесте на нейтральную
//! (длина строки не меняется), пересобирает ZIP с сохранением выравнивания и подписывает
//! результат собственным ключом (APK Signature Scheme v2). После этого игра запускается
//! только явным компонентом из лаунчера.

use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::Path;

use crc32fast::hash as crc32;
use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;
use flate2::Compression;
use rsa::pkcs1v15::SigningKey;
use rsa::pkcs8::DecodePrivateKey;
use rsa::signature::{SignatureEncoding, Signer};
use rsa::RsaPrivateKey;
use sha2::{Digest, Sha256};

const GAME_KEY_PK8: &[u8] = include_bytes!("../assets/gamekey/game_key.pk8");
const GAME_CERT_DER: &[u8] = include_bytes!("../assets/gamekey/game_cert.der");
const GAME_PUB_DER: &[u8] = include_bytes!("../assets/gamekey/game_pub.der");

const EOCD_SIG: &[u8; 4] = b"PK\x05\x06";
const CD_SIG: &[u8; 4] = b"PK\x01\x02";
const LOCAL_SIG: &[u8; 4] = b"PK\x03\x04";

const SIG_ALGO_RSA_PKCS1_SHA256: u32 = 0x0103;
const V2_BLOCK_ID: u32 = 0x7109_871a;
const APK_SIG_MAGIC: &[u8; 16] = b"APK Sig Block 42";

const LAUNCHER_CATEGORY_UTF16: &[u8] = b"a\0n\0d\0r\0o\0i\0d\0.\0i\0n\0t\0e\0n\0t\0.\0c\0a\0t\0e\0g\0o\0r\0y\0.\0L\0A\0U\0N\0C\0H\0E\0R\0";
const OTHER_CATEGORY_UTF16: &[u8] = b"a\0n\0d\0r\0o\0i\0d\0.\0i\0n\0t\0e\0n\0t\0.\0c\0a\0t\0e\0g\0o\0r\0y\0.\0W\0I\0N\0G\0E\0R\0_\0X\0";
const LAUNCHER_CATEGORY_UTF8: &[u8] = b"android.intent.category.LAUNCHER";
const OTHER_CATEGORY_UTF8: &[u8] = b"android.intent.category.WINGER_X";

/// Результат перепаковки.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RepackOutcome {
    /// Манифест изменён, APK пересобран и подписан.
    Patched,
}

struct Entry {
    name: String,
    method: u16,
    flags: u16,
    comp_size: u32,
    uncomp_size: u32,
    crc: u32,
    local_off: u64,
    /// Смещение записи Central Directory в буфере CD.
    cd_pos: usize,
    cd_len: usize,
    name_len: usize,
    extra_len: usize,
}

struct Eocd {
    total_entries: u16,
    cd_size: u32,
    cd_off: u32,
    comment_len: u16,
    tail: Vec<u8>,
}

/// Длина с little-endian префиксом (LP-строка формата APK Signature Scheme).
fn lp(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(4 + data.len());
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(data);
    out
}

fn u16_at(buf: &[u8], off: usize) -> Result<u16, String> {
    let b = buf.get(off..off + 2).ok_or_else(|| tr!(
        "повреждённый ZIP: обрезанное поле u16",
        "corrupted ZIP: truncated u16 field"
    ).to_owned())?;
    Ok(u16::from_le_bytes([b[0], b[1]]))
}

fn u32_at(buf: &[u8], off: usize) -> Result<u32, String> {
    let b = buf.get(off..off + 4).ok_or_else(|| tr!(
        "повреждённый ZIP: обрезанное поле u32",
        "corrupted ZIP: truncated u32 field"
    ).to_owned())?;
    Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn parse_eocd(file: &mut File, len: u64) -> Result<Eocd, String> {
    let tail_len = len.min(70_000) as usize;
    file.seek(SeekFrom::Start(len - tail_len as u64))
        .map_err(|e| trf!("чтение ZIP: {e}", "reading the ZIP: {e}"))?;
    let mut tail = vec![0u8; tail_len];
    file.read_exact(&mut tail).map_err(|e| trf!("чтение ZIP: {e}", "reading the ZIP: {e}"))?;
    let mut found = None;
    if tail.len() >= 22 {
        for pos in (0..=tail.len() - 22).rev() {
            if &tail[pos..pos + 4] == EOCD_SIG {
                let comment_len = u16::from_le_bytes([tail[pos + 20], tail[pos + 21]]);
                if pos + 22 + comment_len as usize == tail.len() {
                    found = Some(pos);
                    break;
                }
            }
        }
    }
    let pos = found.ok_or_else(|| tr!(
        "в APK не найден конец центрального каталога (ZIP)",
        "the end of the ZIP central directory was not found in the APK"
    ).to_owned())?;
    let eocd = &tail[pos..];
    let total_entries = u16_at(eocd, 10)?;
    let cd_size = u32_at(eocd, 12)?;
    let cd_off = u32_at(eocd, 16)?;
    if total_entries == 0xFFFF || cd_size == 0xFFFF_FFFF || cd_off == 0xFFFF_FFFF {
        return Err(tr!(
            "APK/архив в формате ZIP64 не поддерживается",
            "ZIP64 APKs/archives are not supported"
        ).into());
    }
    Ok(Eocd {
        total_entries,
        cd_size,
        cd_off,
        comment_len: u16::from_le_bytes([eocd[20], eocd[21]]),
        tail: eocd.to_vec(),
    })
}

fn parse_cd(cd: &[u8], count: usize) -> Result<Vec<Entry>, String> {
    let mut entries = Vec::with_capacity(count);
    let mut pos = 0usize;
    while pos + 46 <= cd.len() && &cd[pos..pos + 4] == CD_SIG && entries.len() < count {
        let flags = u16_at(cd, pos + 8)?;
        let method = u16_at(cd, pos + 10)?;
        let crc = u32_at(cd, pos + 16)?;
        let comp_size = u32_at(cd, pos + 20)?;
        let uncomp_size = u32_at(cd, pos + 24)?;
        let name_len = u16_at(cd, pos + 28)? as usize;
        let extra_len = u16_at(cd, pos + 30)? as usize;
        let comment_len = u16_at(cd, pos + 32)? as usize;
        let local_off = u32_at(cd, pos + 42)? as u64;
        if comp_size == 0xFFFF_FFFF || local_off == 0xFFFF_FFFF {
            return Err(tr!(
                "APK/архив в формате ZIP64 не поддерживается",
                "ZIP64 APKs/archives are not supported"
            ).into());
        }
        let name_bytes = cd
            .get(pos + 46..pos + 46 + name_len)
            .ok_or_else(|| tr!(
                "повреждённый центральный каталог ZIP",
                "corrupted ZIP central directory"
            ).to_owned())?;
        let name = String::from_utf8_lossy(name_bytes).into_owned();
        let cd_len = 46 + name_len + extra_len + comment_len;
        if pos + cd_len > cd.len() {
            return Err(tr!(
                "повреждённый центральный каталог ZIP",
                "corrupted ZIP central directory"
            ).into());
        }
        entries.push(Entry {
            name,
            method,
            flags,
            comp_size,
            uncomp_size,
            crc,
            local_off,
            cd_pos: pos,
            cd_len,
            name_len,
            extra_len,
        });
        pos += cd_len;
    }
    if entries.is_empty() {
        return Err(tr!("центральный каталог ZIP пуст", "the ZIP central directory is empty").into());
    }
    Ok(entries)
}

/// Подменяет строку категории LAUNCHER в бинарном манифесте, не меняя его размер.
fn patch_manifest(manifest: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = manifest.to_vec();
    let mut patched = false;
    if let Some(pos) = find_subslice(&out, LAUNCHER_CATEGORY_UTF16) {
        out[pos..pos + OTHER_CATEGORY_UTF16.len()].copy_from_slice(OTHER_CATEGORY_UTF16);
        patched = true;
    }
    if let Some(pos) = find_subslice(&out, LAUNCHER_CATEGORY_UTF8) {
        out[pos..pos + OTHER_CATEGORY_UTF8.len()].copy_from_slice(OTHER_CATEGORY_UTF8);
        patched = true;
    }
    if !patched {
        return Err(tr!(
            "в манифесте игры не найдена категория LAUNCHER",
            "the LAUNCHER category was not found in the game manifest"
        ).into());
    }
    Ok(out)
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack.windows(needle.len()).position(|w| w == needle)
}

/// Поточный расчёт дайджеста APK Signature Scheme v2 (чанки по 1 МиБ на секцию).
struct ApkDigest {
    pending: Vec<u8>,
    chunk_digests: Vec<u8>,
    count: u32,
}

impl ApkDigest {
    fn new() -> Self {
        Self {
            pending: Vec::with_capacity(1024 * 1024),
            chunk_digests: Vec::new(),
            count: 0,
        }
    }

    fn feed(&mut self, mut data: &[u8]) {
        while !data.is_empty() {
            let space = (1024 * 1024) - self.pending.len();
            let take = space.min(data.len());
            self.pending.extend_from_slice(&data[..take]);
            data = &data[take..];
            if self.pending.len() == 1024 * 1024 {
                self.flush_chunk();
            }
        }
    }

    fn flush_chunk(&mut self) {
        if self.pending.is_empty() {
            return;
        }
        let mut h = Sha256::new();
        h.update([0xa5u8]);
        h.update((self.pending.len() as u32).to_le_bytes());
        h.update(&self.pending);
        self.chunk_digests.extend_from_slice(&h.finalize());
        self.count += 1;
        self.pending.clear();
    }

    /// Завершает секцию (документ: chunk boundary не выходит за пределы секции).
    fn end_section(&mut self) {
        self.flush_chunk();
    }

    fn finish(mut self) -> [u8; 32] {
        self.flush_chunk();
        let mut h = Sha256::new();
        h.update([0x5au8]);
        h.update(self.count.to_le_bytes());
        h.update(&self.chunk_digests);
        let out = h.finalize();
        let mut res = [0u8; 32];
        res.copy_from_slice(&out);
        res
    }
}

/// Собирает блок подписи APK Signature Scheme v2 (один подписант, RSA PKCS#1 v1.5 SHA-256).
fn build_v2_block(digest: &[u8; 32]) -> Result<Vec<u8>, String> {
    let key = RsaPrivateKey::from_pkcs8_der(GAME_KEY_PK8)
        .map_err(|e| trf!("не удалось прочитать ключ подписи: {e}", "could not read the signing key: {e}"))?;
    let signing_key = SigningKey::<Sha256>::new(key);

    // digests: последовательность { алгоритм, дайджест }
    let mut digest_entry = Vec::with_capacity(4 + 32);
    digest_entry.extend_from_slice(&SIG_ALGO_RSA_PKCS1_SHA256.to_le_bytes());
    digest_entry.extend_from_slice(digest);
    let digests = lp(&lp(&digest_entry));

    // certificates: самоподписанный сертификат (DER)
    let certificates = lp(&lp(GAME_CERT_DER));

    // additional attributes: пусто
    let attributes = lp(&[]);

    let mut signed_data = Vec::new();
    signed_data.extend_from_slice(&digests);
    signed_data.extend_from_slice(&certificates);
    signed_data.extend_from_slice(&attributes);

    let signature = signing_key.sign(&signed_data);
    let sig_bytes = signature.to_vec();
    if sig_bytes.len() != 256 {
        return Err(trf!("неожиданная длина подписи RSA: {}", "unexpected RSA signature length: {}", sig_bytes.len()));
    }

    let mut sig_entry = Vec::with_capacity(4 + sig_bytes.len());
    sig_entry.extend_from_slice(&SIG_ALGO_RSA_PKCS1_SHA256.to_le_bytes());
    sig_entry.extend_from_slice(&sig_bytes);
    let signatures = lp(&lp(&sig_entry));

    let mut signer = Vec::new();
    signer.extend_from_slice(&lp(&signed_data));
    signer.extend_from_slice(&signatures);
    signer.extend_from_slice(&lp(GAME_PUB_DER));
    let signers = lp(&lp(&signer));

    // Пара ID–значение блока v2.
    let mut pair = Vec::new();
    pair.extend_from_slice(&((4 + signers.len()) as u64).to_le_bytes());
    pair.extend_from_slice(&V2_BLOCK_ID.to_le_bytes());
    pair.extend_from_slice(&signers);

    // Собираем APK Signing Block: size | pairs | size | magic.
    let block_size = (pair.len() + 8 + 16) as u64;
    let mut block = Vec::with_capacity(block_size as usize + 8);
    block.extend_from_slice(&block_size.to_le_bytes());
    block.extend_from_slice(&pair);
    block.extend_from_slice(&block_size.to_le_bytes());
    block.extend_from_slice(APK_SIG_MAGIC);
    Ok(block)
}

/// Перепаковывает APK: убирает категорию LAUNCHER из манифеста, сохраняет выравнивание
/// всех записей и подписывает результат схемой v2.
pub fn hide_from_home_screen(src: &Path, dst: &Path) -> Result<RepackOutcome, String> {
    let mut file = File::open(src).map_err(|e| trf!("не удалось открыть APK игры: {e}", "could not open the game APK: {e}"))?;
    let len = file.metadata().map_err(|e| trf!("APK игры: {e}", "game APK: {e}"))?.len();
    if len < 22 {
        return Err(tr!("файл игры слишком мал для APK", "the game file is too small to be an APK").into());
    }

    let eocd = parse_eocd(&mut file, len)?;
    let cd_off = eocd.cd_off as u64;
    let cd_size = eocd.cd_size as usize;
    let mut cd = vec![0u8; cd_size];
    file.seek(SeekFrom::Start(cd_off)).map_err(|e| trf!("чтение ZIP: {e}", "reading the ZIP: {e}"))?;
    file.read_exact(&mut cd).map_err(|e| trf!("чтение ZIP: {e}", "reading the ZIP: {e}"))?;
    let entries = parse_cd(&cd, eocd.total_entries as usize)?;

    // Порядок записей в файле — по смещению локального заголовка.
    let mut order: Vec<usize> = (0..entries.len()).collect();
    order.sort_by_key(|&i| entries[i].local_off);

    let manifest_idx = entries
        .iter()
        .position(|e| e.name == "AndroidManifest.xml")
        .ok_or_else(|| tr!(
            "в APK игры нет AndroidManifest.xml",
            "the game APK has no AndroidManifest.xml"
        ).to_owned())?;
    let manifest = &entries[manifest_idx];
    let manifest_pos_in_order = order
        .iter()
        .position(|&i| i == manifest_idx)
        .ok_or_else(|| tr!("некорректный ZIP игры", "the game ZIP is invalid").to_owned())?;
    let manifest_start = manifest.local_off;
    let manifest_end = order
        .get(manifest_pos_in_order + 1)
        .map(|&i| entries[i].local_off)
        .unwrap_or(cd_off);
    let manifest_old_total = manifest_end
        .checked_sub(manifest_start)
        .ok_or_else(|| tr!(
            "некорректные смещения ZIP игры",
            "the game ZIP has invalid offsets"
        ).to_owned())? as usize;

    // Читаем и распаковываем манифест.
    let mut header = [0u8; 30];
    file.seek(SeekFrom::Start(manifest_start)).map_err(|e| trf!("чтение APK: {e}", "reading the APK: {e}"))?;
    file.read_exact(&mut header).map_err(|e| trf!("чтение APK: {e}", "reading the APK: {e}"))?;
    if &header[0..4] != LOCAL_SIG {
        return Err(tr!(
            "повреждён локальный заголовок AndroidManifest.xml",
            "the local header of AndroidManifest.xml is corrupted"
        ).into());
    }
    let name_len = manifest.name_len as usize;
    let extra_len = manifest.extra_len as usize;
    let data_start = manifest_start + 30 + name_len as u64 + extra_len as u64;
    let mut comp = vec![0u8; manifest.comp_size as usize];
    file.seek(SeekFrom::Start(data_start)).map_err(|e| trf!("чтение APK: {e}", "reading the APK: {e}"))?;
    file.read_exact(&mut comp).map_err(|e| trf!("чтение APK: {e}", "reading the APK: {e}"))?;
    let raw_manifest = match manifest.method {
        0 => comp.clone(),
        8 => {
            let mut out = Vec::with_capacity(manifest.uncomp_size as usize);
            DeflateDecoder::new(&comp[..])
                .read_to_end(&mut out)
                .map_err(|e| trf!("не удалось распаковать манифест игры: {e}", "could not unpack the game manifest: {e}"))?;
            out
        }
        other => return Err(trf!("неизвестный метод сжатия манифеста: {other}", "unknown manifest compression method: {other}")),
    };
    if raw_manifest.len() != manifest.uncomp_size as usize {
        return Err(tr!(
            "размер манифеста игры не совпал с ожидаемым",
            "the game manifest size does not match"
        ).into());
    }

    let patched_manifest = patch_manifest(&raw_manifest)?;

    let mut new_comp = Vec::new();
    {
        let mut enc = DeflateEncoder::new(&mut new_comp, Compression::new(6));
        enc.write_all(&patched_manifest).map_err(|e| trf!("сжатие манифеста: {e}", "compressing the manifest: {e}"))?;
        enc.finish().map_err(|e| trf!("сжатие манифеста: {e}", "compressing the manifest: {e}"))?;
    }
    let new_crc = crc32(&patched_manifest);

    // Дополняем extra-поле так, чтобы длина записи изменилась кратно 4096 байтам —
    // выравнивание resources.arsc и .so для остальных записей сохраняется.
    let base_total = 30 + name_len + new_comp.len();
    let pad = ((manifest_old_total as i64 - base_total as i64).rem_euclid(4096)) as usize;
    let new_extra_len = pad;
    if new_extra_len > u16::MAX as usize {
        return Err(tr!(
            "не удалось выровнять манифест в APK игры",
            "could not align the manifest in the game APK"
        ).into());
    }
    let new_total = base_total + new_extra_len;
    let delta: i64 = new_total as i64 - manifest_old_total as i64;

    let mod_time_date = &header[10..14];
    let mut new_header = Vec::with_capacity(30 + name_len + new_extra_len);
    new_header.extend_from_slice(LOCAL_SIG);
    new_header.extend_from_slice(&20u16.to_le_bytes()); // version needed = 2.0
    new_header.extend_from_slice(&0u16.to_le_bytes()); // flags
    new_header.extend_from_slice(&8u16.to_le_bytes()); // deflate
    new_header.extend_from_slice(mod_time_date);
    new_header.extend_from_slice(&new_crc.to_le_bytes());
    new_header.extend_from_slice(&(new_comp.len() as u32).to_le_bytes());
    new_header.extend_from_slice(&(patched_manifest.len() as u32).to_le_bytes());
    new_header.extend_from_slice(&(name_len as u16).to_le_bytes());
    new_header.extend_from_slice(&(new_extra_len as u16).to_le_bytes());
    new_header.extend_from_slice(b"AndroidManifest.xml");
    new_header.resize(new_header.len() + new_extra_len, 0);

    // Новый центральный каталог: правим смещения записей, идущих после манифеста.
    let mut new_cd = cd.clone();
    for e in &entries {
        if e.local_off > manifest_start {
            let new_off = (e.local_off as i64 + delta) as u32;
            new_cd[e.cd_pos + 42..e.cd_pos + 46].copy_from_slice(&new_off.to_le_bytes());
        }
    }
    let new_cd_off = (cd_off as i64 + delta) as u64;
    let mut new_eocd = eocd.tail.clone();
    new_eocd[16..20].copy_from_slice(&(new_cd_off as u32).to_le_bytes());
    let _ = eocd.comment_len;

    // Пишем новый APK и параллельно считаем дайджест секции 1 (содержимое ZIP-записей).
    let out_file = File::create(dst).map_err(|e| trf!("не удалось создать {}: {e}", "could not create {}: {e}", dst.display()))?;
    let mut out = BufWriter::with_capacity(256 * 1024, out_file);
    let mut digest = ApkDigest::new();
    let mut src_reader = BufReader::with_capacity(256 * 1024, File::open(src).map_err(|e| trf!("APK игры: {e}", "game APK: {e}"))?);
    let mut cursor: u64 = 0;

    let mut copy_range = |reader: &mut BufReader<File>,
                          out: &mut BufWriter<File>,
                          digest: &mut ApkDigest,
                          from: u64,
                          to: u64|
     -> Result<(), String> {
        if to <= from {
            return Ok(());
        }
        reader.seek(SeekFrom::Start(from)).map_err(|e| trf!("чтение APK: {e}", "reading the APK: {e}"))?;
        let mut remaining = to - from;
        let mut buf = vec![0u8; 256 * 1024];
        while remaining > 0 {
            let want = (remaining as usize).min(buf.len());
            reader.read_exact(&mut buf[..want]).map_err(|e| trf!("чтение APK: {e}", "reading the APK: {e}"))?;
            out.write_all(&buf[..want]).map_err(|e| trf!("запись APK: {e}", "writing the APK: {e}"))?;
            digest.feed(&buf[..want]);
            remaining -= want as u64;
        }
        Ok(())
    };

    for (pos, &idx) in order.iter().enumerate() {
        let next = order
            .get(pos + 1)
            .map(|&i| entries[i].local_off)
            .unwrap_or(cd_off);
        if idx == manifest_idx {
            copy_range(&mut src_reader, &mut out, &mut digest, cursor, manifest_start)?;
            out.write_all(&new_header).map_err(|e| trf!("запись APK: {e}", "writing the APK: {e}"))?;
            digest.feed(&new_header);
            out.write_all(&new_comp).map_err(|e| trf!("запись APK: {e}", "writing the APK: {e}"))?;
            digest.feed(&new_comp);
            cursor = manifest_end;
        } else {
            copy_range(&mut src_reader, &mut out, &mut digest, cursor, next)?;
            cursor = next;
        }
    }
    copy_range(&mut src_reader, &mut out, &mut digest, cursor, cd_off)?;
    digest.end_section();

    // Секция 3 — центральный каталог, секция 4 — EOCD (со смещением CD на блок подписи).
    digest.feed(&new_cd);
    digest.end_section();
    digest.feed(&new_eocd);
    digest.end_section();
    let final_digest = digest.finish();

    let block = build_v2_block(&final_digest)?;
    out.write_all(&block).map_err(|e| trf!("запись подписи APK: {e}", "writing the APK signature: {e}"))?;
    out.write_all(&new_cd).map_err(|e| trf!("запись APK: {e}", "writing the APK: {e}"))?;
    out.write_all(&new_eocd).map_err(|e| trf!("запись APK: {e}", "writing the APK: {e}"))?;
    out.flush().map_err(|e| trf!("запись APK: {e}", "writing the APK: {e}"))?;
    Ok(RepackOutcome::Patched)
}
