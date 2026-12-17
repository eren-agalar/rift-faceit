//! Only HTTPS Chrome Web Store packages. Never fetch a user-supplied URL directly.
use anyhow::{ensure, Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use reqwest::{blocking::Client, redirect::Policy};
use ring::{digest, signature};
use serde_json::Value;
use std::{
    fs,
    io::{self, Cursor, Read},
    path::Path,
    time::Duration,
};
use tempfile::TempDir;
use url::Url;

#[cfg(any(test, feature = "qa"))]
pub const SAMPLE: &str = "eimadpbcbfnmbkopoojfekhnkhdbieeh";
pub const HOST: &str = "chromewebstore.google.com";
const MAX: u64 = 48 * 1024 * 1024;
pub fn is_store(u: &Url) -> bool {
    u.scheme() == "https"
        && u.host_str() == Some(HOST)
        && u.port().is_none()
        && u.username().is_empty()
        && u.password().is_none()
}
pub fn id(input: &str) -> Result<String> {
    let s = input.trim();
    let valid = |v: &str| v.len() == 32 && v.bytes().all(|b| (b'a'..=b'p').contains(&b));
    if valid(s) {
        return Ok(s.to_owned());
    }
    let err =
        "Önce mağazada bir eklentinin ayrıntı sayfasını aç veya geçerli bir mağaza bağlantısı gir.";
    let url = Url::parse(s).context(err)?;
    ensure!(is_store(&url), err);
    let parts: Vec<_> = url.path().trim_matches('/').split('/').collect();
    ensure!(matches!(&parts[..], ["detail", _] | ["detail", _, _]), err);
    let value = parts.last().context(err)?;
    ensure!(valid(value), err);
    Ok(value.to_string())
}
pub fn search(text: &str) -> Result<String> {
    let s = text.trim();
    ensure!(
        s.chars().count() <= 100 && !matches!(s, "." | "..") && !s.contains(['/', ':', '\\']),
        "Bir eklenti adı, 32 harfli kimlik veya Chrome Web Mağazası bağlantısı gir."
    );
    let mut url = Url::parse("https://chromewebstore.google.com/search")?;
    url.path_segments_mut()
        .unwrap()
        .push(if s.is_empty() { "faceit" } else { s });
    url.query_pairs_mut().append_pair("hl", "tr");
    Ok(url.into())
}

fn download(key: &str) -> Result<Vec<u8>> {
    let client = Client::builder()
        .timeout(Duration::from_secs(55))
        .https_only(true)
        .redirect(Policy::custom(|attempt| {
            let u = attempt.url();
            if attempt.previous().len() < 5
                && u.scheme() == "https"
                && u.port().is_none()
                && matches!(
                    u.host_str(),
                    Some("clients2.googleusercontent.com" | "clients2.google.com")
                )
            {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .build()?;
    let response = client
        .get("https://clients2.google.com/service/update2/crx")
        .query(&[
            ("response", "redirect"),
            ("prodversion", "150.0.0.0"),
            ("acceptformat", "crx3"),
            ("x", &format!("id={key}&installsource=ondemand&uc")),
        ])
        .send()
        .map_err(|e| e.without_url())
        .context("Google indirme hizmetine bağlanılamadı.")?;
    ensure!(
        response.status().as_u16() == 200,
        "Mağaza bu paketi sunmadı ({}). Kimliği ve mağaza bağlantısını kontrol et.",
        response.status()
    );
    let mut bytes = Vec::new();
    response.take(MAX + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= MAX, "İndirme 48 MB sınırını aşıyor.");
    Ok(bytes)
}

// CRX3 uses length-delimited protobuf fields. Reject unknown wire encodings.
fn number(b: &mut &[u8]) -> Option<usize> {
    let mut n = 0;
    for shift in (0..32).step_by(7) {
        let (&v, rest) = b.split_first()?;
        *b = rest;
        n |= ((v & 127) as usize).checked_shl(shift)?;
        if v < 128 {
            return Some(n);
        }
    }
    None
}
fn fields(mut b: &[u8]) -> Option<Vec<(usize, &[u8])>> {
    let mut items = Vec::new();
    while !b.is_empty() {
        let tag = number(&mut b)?;
        if tag & 7 != 2 || items.len() >= 64 {
            return None;
        }
        let len = number(&mut b)?;
        items.push((tag >> 3, b.get(..len)?));
        b = &b[len..];
    }
    Some(items)
}
fn part<'a>(items: &[(usize, &'a [u8])], tag: usize) -> Option<&'a [u8]> {
    let mut list = items.iter().filter(|v| v.0 == tag);
    let value = list.next()?.1;
    if list.next().is_some() {
        return None;
    }
    Some(value)
}
fn der<'a>(buf: &mut &'a [u8], tag: u8) -> Option<&'a [u8]> {
    if *buf.first()? != tag {
        return None;
    }
    let (n, start) = match *buf.get(1)? {
        0x81 => (*buf.get(2)? as usize, 3),
        0x82 => (
            u16::from_be_bytes(buf.get(2..4)?.try_into().ok()?) as usize,
            4,
        ),
        v if v < 128 => (v as usize, 2),
        _ => return None,
    };
    let value = buf.get(start..start + n)?;
    *buf = &buf[start + n..];
    Some(value)
}
fn spki(mut b: &[u8]) -> Option<&[u8]> {
    let mut body = der(&mut b, 0x30)?;
    der(&mut body, 0x30)?;
    let bits = der(&mut body, 3)?.strip_prefix(&[0])?;
    (b.is_empty() && body.is_empty()).then_some(bits)
}
// Chromium, components/crx_file/crx_verifier.cc, production publisher SPKI hash.
const PUBLISHER: [u8; 32] = [
    0x61, 0xf7, 0xf2, 0xa6, 0xbf, 0xcf, 0x74, 0xcd, 0x0b, 0xc1, 0xfe, 0x24, 0x97, 0xcc, 0x9b, 0x04,
    0x25, 0x4c, 0x65, 0x8f, 0x79, 0xf2, 0x14, 0x53, 0x92, 0x86, 0x7e, 0xa8, 0x36, 0x63, 0x67, 0xcf,
];
fn verify<'a>(bytes: &'a [u8], key: &str) -> Option<(&'a [u8], String)> {
    let data = bytes.strip_prefix(b"Cr24\x03\0\0\0")?;
    let n = u32::from_le_bytes(data.get(..4)?.try_into().ok()?) as usize;
    if n > 1_048_576 {
        return None;
    }
    let header = fields(data.get(4..4 + n)?)?;
    let zip = &data[4 + n..];
    let signed = part(&header, 10000)?;
    let raw = part(&fields(signed)?, 1)?;
    if raw.len() != 16
        || !raw
            .iter()
            .flat_map(|v| [b'a' + (v >> 4), b'a' + (v & 15)])
            .eq(key.bytes())
    {
        return None;
    }
    let msg = [
        b"CRX3 SignedData\0".as_slice(),
        &(signed.len() as u32).to_le_bytes(),
        signed,
        zip,
    ]
    .concat();
    let mut developer = None;
    let mut publisher = false;
    for (tag, proof) in header {
        let alg: &dyn signature::VerificationAlgorithm = match tag {
            2 => &signature::RSA_PKCS1_2048_8192_SHA256,
            3 => &signature::ECDSA_P256_SHA256_ASN1,
            _ => continue,
        };
        let keys = fields(proof)?;
        let public = part(&keys, 1)?;
        let hash = digest::digest(&digest::SHA256, public);
        if hash.as_ref() != PUBLISHER && &hash.as_ref()[..16] != raw {
            continue;
        }
        signature::UnparsedPublicKey::new(alg, spki(public)?)
            .verify(&msg, part(&keys, 2)?)
            .ok()?;
        if hash.as_ref() == PUBLISHER {
            publisher = true
        }
        if &hash.as_ref()[..16] == raw {
            developer = Some(STANDARD.encode(public))
        }
    }
    if !publisher {
        return None;
    }
    Some((zip, developer?))
}
fn safe_name(path: &str) -> bool {
    path.strip_suffix('/').unwrap_or(path).split('/').all(|v| {
        let stem = v
            .split('.')
            .next()
            .unwrap_or("")
            .trim()
            .to_ascii_uppercase();
        !v.is_empty()
            && !v.ends_with([' ', '.'])
            && !v.contains(['\\', ':', '<', '>', '"', '|', '?', '*'])
            && !v.chars().any(char::is_control)
            && !matches!(
                stem.as_str(),
                "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
            )
            && !((stem.starts_with("COM") || stem.starts_with("LPT")) && stem.chars().count() == 4)
    })
}
fn unpack(folder: &Path, bytes: &[u8], key: &str) -> Result<()> {
    let (data, public) = verify(bytes, key)
        .context("Mağaza imzası, geliştirici imzası veya eklenti kimliği doğrulanamadı.")?;
    let mut zip = zip::ZipArchive::new(Cursor::new(data))?;
    ensure!(zip.len() <= 10000, "Paket çok fazla dosya içeriyor.");
    let mut left = 128 * 1024 * 1024u64;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i)?;
        ensure!(
            !entry.is_symlink() && safe_name(entry.name()),
            "Paket güvenli olmayan dosya yolu içeriyor."
        );
        if entry.name().starts_with("_metadata/") || entry.is_dir() {
            continue;
        }
        let out = folder.join(entry.enclosed_name().context("Geçersiz paket yolu.")?);
        fs::create_dir_all(out.parent().unwrap())?;
        let mut file = fs::File::create_new(out)?;
        let n = entry.size();
        ensure!(
            n <= left && io::copy(&mut entry.by_ref().take(n + 1), &mut file)? == n,
            "Paket boyutu geçersiz veya açılmış boyut 128 MB üzerinde."
        );
        left -= n;
    }
    crate::extensions::manifest(folder)?;
    let file = folder.join("manifest.json");
    let mut manifest: Value =
        serde_json::from_str(fs::read_to_string(&file)?.trim_start_matches('\u{feff}'))?;
    if let Some(k) = manifest["key"].as_str() {
        ensure!(k == public, "Paketin anahtarı uyuşmuyor.")
    }
    manifest["key"] = Value::String(public);
    fs::write(file, serde_json::to_vec(&manifest)?)?;
    Ok(())
}
pub fn prepare(root: &Path, input: &str) -> Result<TempDir> {
    let key = id(input)?;
    let data = download(&key)?;
    let base = root.join("Packages");
    fs::create_dir_all(&base)?;
    let dir = tempfile::Builder::new()
        .prefix(&format!("{key}-"))
        .tempdir_in(base)?;
    unpack(dir.path(), &data, &key)?;
    Ok(dir)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn input() {
        assert_eq!(
            id(&format!("https://{HOST}/detail/sample/{SAMPLE}?hl=tr")).unwrap(),
            SAMPLE
        );
        assert_eq!(id(SAMPLE).unwrap(), SAMPLE);
        for v in [
            format!("https://{HOST}.example.com/detail/{SAMPLE}"),
            format!("https://{HOST}/search/{SAMPLE}"),
            "z".repeat(32),
        ] {
            assert!(id(&v).is_err())
        }
        for v in [
            "../x", "C:/tmp", "a//b", "a\\b", "x:abc", "NUL.txt", "/hello", "bad./x",
        ] {
            assert!(!safe_name(v))
        }
        assert!(safe_name("_locales/tr/messages.json"));
    }
    #[test]
    #[ignore = "online, download only"]
    fn live_package() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut data = download(SAMPLE)?;
        unpack(dir.path(), &data, SAMPLE)?;
        println!("{:?}", crate::extensions::manifest(dir.path())?);
        assert!(verify(&data, &"a".repeat(32)).is_none());
        *data.last_mut().unwrap() ^= 1;
        assert!(verify(&data, SAMPLE).is_none());
        Ok(())
    }
}
