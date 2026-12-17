use crate::{Msg, SendTo};
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::{fs, path::Path};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::core::{Interface, BOOL, HSTRING, PWSTR};
use wry::{WebView, WebViewExtWindows};

fn api(view: &WebView) -> Result<ICoreWebView2Profile7> {
    Ok(unsafe {
        view.webview()
            .cast::<ICoreWebView2_13>()?
            .Profile()?
            .cast::<ICoreWebView2Profile7>()?
    })
}
pub fn manifest(folder: &Path) -> Result<(String, String)> {
    let file = folder.join("manifest.json");
    if fs::metadata(&file)
        .context("Klasörün içinde manifest.json bulunamadı.")?
        .len()
        > 2_000_000
    {
        bail!("manifest.json çok büyük.")
    }
    let raw = fs::read_to_string(file)?;
    let data: Value = serde_json::from_str(raw.trim_start_matches('\u{feff}'))
        .context("Geçersiz manifest.json")?;
    if data["manifest_version"].as_u64() != Some(3) {
        bail!("Manifest V3 kullanan bir Chrome eklentisi seçin.")
    }
    let name = data["name"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .context("Eklenti adı eksik.")?;
    let ver = data["version"].as_str().context("Sürüm bilgisi eksik.")?;
    let mut scopes = vec![];
    for key in [
        "permissions",
        "host_permissions",
        "optional_permissions",
        "optional_host_permissions",
    ] {
        if let Some(items) = data[key].as_array() {
            scopes.extend(items.iter().filter_map(Value::as_str));
        }
    }
    if let Some(scripts) = data["content_scripts"].as_array() {
        for script in scripts {
            if let Some(items) = script["matches"].as_array() {
                scopes.extend(items.iter().filter_map(Value::as_str));
            }
        }
    }
    scopes.sort_unstable();
    scopes.dedup();
    Ok((format!("{name} · {ver}"), scopes.join(", ")))
}

pub fn add(view: &WebView, folder: &Path, tx: SendTo) -> Result<()> {
    let cb = ProfileAddBrowserExtensionCompletedHandler::create(Box::new(move |res, ext| {
        let mut id = PWSTR::null();
        let result =
            res.and_then(|_| unsafe { ext.ok_or_else(windows::core::Error::empty)?.Id(&mut id) });
        let _ = tx.send_event(match result {
            Ok(()) => Msg::Added(take_pwstr(id)),
            Err(e) => Msg::Error(format!("Eklenti bu WebView2 sürümüyle yüklenemedi. {e}")),
        });
        Ok(())
    }));
    unsafe {
        api(view)?.AddBrowserExtension(&HSTRING::from(folder), &cb)?;
    }
    Ok(())
}

pub fn query(view: &WebView, tx: SendTo, action: Option<(String, bool)>) -> Result<()> {
    let cb = ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(move |res, list| {
        let work = || -> Result<()> {
            res?;
            let list = list.context("Eklentiler okunamadı.")?;
            let mut n = 0;
            let mut rows = vec![];
            unsafe {
                list.Count(&mut n)?;
                for i in 0..n {
                    let ext = list.GetValueAtIndex(i)?;
                    let mut key = PWSTR::null();
                    let mut name = PWSTR::null();
                    let mut enabled = BOOL::default();
                    ext.Id(&mut key)?;
                    let key = take_pwstr(key);
                    if matches!(
                        key.as_str(),
                        "dgiklkfkllikcanfonkcabmbdfmgleag" | "mhjfbmdgcfjbbpaeojofohoefgiehjai"
                    ) {
                        continue;
                    }
                    ext.Name(&mut name)?;
                    let name = take_pwstr(name);
                    ext.IsEnabled(&mut enabled)?;
                    if let Some((id, remove)) = &action {
                        if key != *id {
                            continue;
                        }
                        let proxy = tx.clone();
                        if *remove {
                            let cb = BrowserExtensionRemoveCompletedHandler::create(Box::new(
                                move |r| {
                                    let _ = proxy.send_event(if r.is_ok() {
                                        Msg::Changed("Eklenti kaldırıldı.")
                                    } else {
                                        Msg::Error("Kaldırma başarısız.".into())
                                    });
                                    Ok(())
                                },
                            ));
                            ext.Remove(&cb)?;
                        } else {
                            let cb = BrowserExtensionEnableCompletedHandler::create(Box::new(
                                move |r| {
                                    let _ = proxy.send_event(if r.is_ok() {
                                        Msg::Changed("Eklenti durumu değişti.")
                                    } else {
                                        Msg::Error("Durum değiştirilemedi.".into())
                                    });
                                    Ok(())
                                },
                            ));
                            ext.Enable(!enabled.as_bool(), &cb)?;
                        }
                        return Ok(());
                    }
                    rows.push(json!({"id":key,"name":name,"on":enabled.as_bool()}));
                }
            }
            if action.is_some() {
                bail!("Eklenti artık listede yok.")
            }
            let _ = tx.send_event(Msg::List(Value::Array(rows)));
            Ok(())
        };
        if let Err(err) = work() {
            let _ = tx.send_event(Msg::Error(err.to_string()));
        }
        Ok(())
    }));
    unsafe {
        api(view)?.GetBrowserExtensions(&cb)?;
    }
    Ok(())
}

pub fn entry(folder: &Path, id: &str) -> Option<String> {
    let data = fs::read_to_string(folder.join("manifest.json")).ok()?;
    let d: Value = serde_json::from_str(data.trim_start_matches('\u{feff}')).ok()?;
    let page = [
        &d["action"]["default_popup"],
        &d["options_ui"]["page"],
        &d["options_page"],
    ]
    .into_iter()
    .filter_map(Value::as_str)
    .find(|s| !s.is_empty())?;
    let base = url::Url::parse(&format!("chrome-extension://{id}/")).ok()?;
    let dest = base.join(page).ok()?;
    (dest.scheme() == base.scheme()
        && dest.host_str() == Some(id)
        && dest.username().is_empty()
        && dest.password().is_none())
    .then(|| dest.into())
}
