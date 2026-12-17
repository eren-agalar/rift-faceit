//! Public GitHub releases, no GitHub token or FACEIT credentials.
//! The signed line binds the version, byte count, SHA-256 and user-facing summary.
use crate::{Msg, SendTo};
use anyhow::{bail, ensure, Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use reqwest::{blocking::Client, redirect::Policy};
use ring::{digest, signature};
use serde_json::{json, Value};
use std::{
    fs,
    io::{Read, Write},
    os::windows::fs::OpenOptionsExt,
    path::Path,
    process::Command,
    time::Duration,
};
use tempfile::TempPath;

const REPO: &str = "eren-agalar/rift-faceit";
const FILE: &str = "Rift-Setup.exe";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const MAX: u64 = 64 * 1024 * 1024;
const KEY: &str = include_str!("update-public-key.txt");

#[derive(Debug)]
struct Release {
    tag: String,
    hash: String,
    size: u64,
    summary: String,
}
#[derive(Debug)]
pub struct Package {
    release: Release,
    path: TempPath,
}
fn version(s: &str) -> Option<[u32; 3]> {
    let mut v = [0; 3];
    let mut parts = s.split('.');
    for n in &mut v {
        let p = parts.next()?;
        if p.is_empty()
            || !p.bytes().all(|c| c.is_ascii_digit())
            || (p.len() > 1 && p.starts_with('0'))
        {
            return None;
        }
        *n = p.parse().ok()?;
    }
    parts.next().is_none().then_some(v)
}
fn parse(meta: &Value, current: &str, key: &[u8]) -> Result<Option<Release>> {
    ensure!(
        meta["draft"] == false && meta["prerelease"] == false,
        "unstable release"
    );
    let tag = meta["tag_name"].as_str().context("missing tag")?;
    let remote = tag
        .strip_prefix('v')
        .and_then(version)
        .context("invalid release version")?;
    if remote <= version(current).context("invalid current version")? {
        return Ok(None);
    }
    let body = meta["body"].as_str().context("missing notes")?;
    let line = body
        .lines()
        .find_map(|l| l.trim().strip_prefix("<!-- rift-v1 ")?.strip_suffix(" -->"))
        .context("missing signature")?;
    let fields: Vec<_> = line.split(' ').collect();
    let [signed_tag, hash, size, summary, signature] = fields.as_slice() else {
        bail!("invalid release data")
    };
    ensure!(
        *signed_tag == tag && hash.len() == 64 && hash.bytes().all(|v| v.is_ascii_hexdigit()),
        "unexpected tag or digest"
    );
    let message = format!("rift-v1 {tag} {hash} {size} {summary}");
    signature::UnparsedPublicKey::new(&signature::ECDSA_P256_SHA256_FIXED, key)
        .verify(message.as_bytes(), &STANDARD.decode(signature)?)
        .map_err(|_| anyhow::anyhow!("invalid signature"))?;
    let size = size.parse::<u64>()?;
    ensure!((1..=MAX).contains(&size), "invalid size");
    let assets = meta["assets"].as_array().context("missing assets")?;
    ensure!(
        assets
            .iter()
            .any(|a| a["name"] == FILE && a["size"] == size && a["state"] == "uploaded"),
        "setup missing"
    );
    let summary = String::from_utf8(STANDARD.decode(summary)?)?;
    ensure!(
        !summary.is_empty() && summary.len() <= 2400 && !summary.chars().any(char::is_control),
        "invalid summary"
    );
    Ok(Some(Release {
        tag: tag.to_owned(),
        hash: hash.to_string(),
        size,
        summary,
    }))
}
fn client() -> Result<Client> {
    Ok(Client::builder()
        .user_agent(concat!("Rift-Windows/", env!("CARGO_PKG_VERSION")))
        .https_only(true)
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(100))
        .redirect(Policy::custom(|a| {
            let u = a.url();
            if a.previous().len() < 4
                && u.scheme() == "https"
                && u.port().is_none()
                && matches!(
                    u.host_str(),
                    Some(
                        "github.com"
                            | "release-assets.githubusercontent.com"
                            | "objects.githubusercontent.com"
                            | "api.github.com"
                    )
                )
            {
                a.follow()
            } else {
                a.stop()
            }
        }))
        .build()?)
}
fn latest(client: &Client, current: &str) -> Result<Option<Release>> {
    let response = client
        .get(format!(
            "https://api.github.com/repos/{REPO}/releases/latest"
        ))
        .timeout(Duration::from_secs(15))
        .send()?;
    ensure!(
        response.status().is_success(),
        "GitHub {}",
        response.status()
    );
    let mut data = Vec::new();
    response.take(1024 * 1024).read_to_end(&mut data)?;
    parse(
        &serde_json::from_slice(&data)?,
        current,
        &STANDARD.decode(KEY.trim())?,
    )
}
fn verify(file: &mut fs::File, r: &Release) -> Result<()> {
    ensure!(file.metadata()?.len() == r.size, "size mismatch");
    let mut h = digest::Context::new(&digest::SHA256);
    let mut chunk = [0; 32768];
    loop {
        let n = file.read(&mut chunk)?;
        if n == 0 {
            break;
        }
        h.update(&chunk[..n]);
    }
    let found = h
        .finish()
        .as_ref()
        .iter()
        .map(|v| format!("{v:02x}"))
        .collect::<String>();
    ensure!(found == r.hash, "setup digest mismatch");
    Ok(())
}
fn download(client: &Client, root: &Path, r: Release) -> Result<Package> {
    let dir = root.join("Updates");
    fs::create_dir_all(&dir)?;
    let mut temp = tempfile::Builder::new()
        .prefix("rift-")
        .suffix(".exe")
        .tempfile_in(&dir)?;
    let url = format!(
        "https://github.com/{REPO}/releases/download/{}/{FILE}",
        r.tag
    );
    let response = client.get(url).send()?;
    ensure!(response.status().is_success(), "setup unavailable");
    ensure!(
        std::io::copy(&mut response.take(r.size + 1), &mut temp)? == r.size,
        "truncated setup"
    );
    temp.flush()?;
    let path = temp.into_temp_path();
    verify(&mut fs::File::open(&path)?, &r)?;
    Ok(Package { release: r, path })
}

#[derive(Debug)]
pub enum Event {
    Poll,
    Downloading,
    Done(Result<Option<Package>, String>),
}
#[derive(Default)]
pub struct Updater {
    active: bool,
    manual: bool,
    notified: bool,
    pub pending: Option<Package>,
    pub disabled: bool,
    pub status: String,
}
impl Updater {
    pub fn state(&self) -> Value {
        json!({"updates":{"current":VERSION,"enabled":!self.disabled,"checking":self.active,
            "status":self.status,"ready":self.pending.as_ref().map(|p|json!({"tag":p.release.tag,"text":p.release.summary}))}})
    }
    pub fn start(&mut self, root: &Path, tx: &SendTo, manual: bool) {
        if self.pending.is_some() {
            if manual {
                self.notified = false;
            }
            return;
        }
        if self.active || (!manual && self.disabled) {
            return;
        }
        self.active = true;
        self.manual = manual;
        self.status = "GitHub’da yeni sürüm aranıyor…".into();
        let target = root.to_owned();
        let out = tx.clone();
        let created = std::thread::Builder::new()
            .name("Rift update".into())
            .spawn(move || {
                let check = || -> Result<Option<Package>> {
                    let client = client()?;
                    let Some(r) = latest(&client, VERSION)? else {
                        return Ok(None);
                    };
                    let _ = out.send_event(Msg::Update(Event::Downloading));
                    Ok(Some(download(&client, &target, r)?))
                };
                let result = check().map_err(|_| {
                    "GitHub’a ulaşılamadı veya paket doğrulanamadı. Mevcut sürüm korunuyor."
                        .to_string()
                });
                let _ = out.send_event(Msg::Update(Event::Done(result)));
            });
        if created.is_err() {
            self.active = false;
            self.status = "Kontrol başlatılamadı.".into();
        }
    }
    pub fn process(&mut self, e: Event, root: &Path, tx: &SendTo) {
        match e {
            Event::Poll => self.start(root, tx, false),
            Event::Downloading => self.status = "Güncelleme indiriliyor ve doğrulanıyor…".into(),
            Event::Done(result) => {
                self.active = false;
                match result {
                    Ok(Some(p)) => {
                        self.pending = Some(p);
                        self.notified = !self.manual && self.disabled;
                        self.status =
                            "Güncelleme doğrulandı. Kurulum için CS2 kapalı olmalı.".into();
                    }
                    Ok(None) => self.status = "Rift güncel.".into(),
                    Err(e) => self.status = e,
                }
            }
        }
    }
    pub fn prompt(&self) -> Option<String> {
        let info = &self.pending.as_ref()?.release;
        Some(format!("Rift {} → {}\n\n{}\n\nGüncelleme indirildi ve doğrulandı. Rift kapatılıp güncellensin mi?\n\nDaha sonra Ayarlar ve yardım bölümünden de kurabilirsin.",VERSION,info.tag,info.summary))
    }
    pub fn notify(&mut self) -> bool {
        if self.pending.is_none() || self.notified {
            return false;
        }
        self.notified = true;
        true
    }
    pub fn install(&mut self) -> Result<bool> {
        let Some(p) = &self.pending else {
            return Ok(false);
        };
        if crate::meter::snapshot().map_or(true, |l| !l.games.is_empty()) {
            self.status = "CS2 açık veya oyun durumu okunamadı. Daha sonra yeniden dene.".into();
            return Ok(false);
        }
        // Deny writes/deletion while verifying and launching this exact file.
        let mut lock = fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(&p.path)?;
        verify(&mut lock, &p.release)?;
        Command::new(&p.path)
            .args(["/SP-", "/SILENT", "/NORESTART", "/RIFTUPDATE=1"])
            .current_dir(p.path.parent().context("setup folder")?)
            .spawn()?;
        Ok(true)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ordered_versions() {
        assert!(version("1.10.0") > version("1.9.99"));
        for s in [
            "2.0",
            "01.2.3",
            "2.0.0-rc",
            "v1.2.3",
            "2.0.0/evil",
            "4.1.2.3",
        ] {
            assert!(version(s).is_none());
        }
    }
    #[test]
    fn signed_metadata_only() {
        use ring::{
            rand::SystemRandom,
            signature::{EcdsaKeyPair, KeyPair, ECDSA_P256_SHA256_FIXED_SIGNING},
        };
        let rng = SystemRandom::new();
        let pk = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &rng).unwrap();
        let kp =
            EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, pk.as_ref(), &rng).unwrap();
        let msg = format!("rift-v1 v2.0.0 {} 3 b2s=", "a".repeat(64));
        let sig = STANDARD.encode(kp.sign(&rng, msg.as_bytes()).unwrap());
        let mut meta = json!({"draft":false,"prerelease":false,"tag_name":"v2.0.0","assets":[{"name":FILE,"size":3,"state":"uploaded"}],"body":format!("<!-- {msg} {sig} -->")});
        let read = |m: &Value, v| parse(m, v, kp.public_key().as_ref());
        assert!(read(&meta, "1.0.0").unwrap().is_some());
        assert!(read(&meta, "2.0.0").unwrap().is_none());
        assert!(read(&meta, "3.0.0").unwrap().is_none());
        meta["body"] = json!(format!("<!-- {} {sig} -->", msg.replace("b2s=", "YmFk")));
        assert!(read(&meta, "1.0.0").is_err());
    }
    #[test]
    #[ignore = "Verifies the actual GitHub release without executing it"]
    fn published_setup() {
        let c = client().unwrap();
        let r = latest(&c, "0.0.0").unwrap().unwrap();
        let d = tempfile::tempdir().unwrap();
        let p = download(&c, d.path(), r).unwrap();
        assert!(p.path.is_file());
    }
}
