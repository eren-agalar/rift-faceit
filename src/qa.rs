//! Runs only with --features qa and a separate, newly created test directory.
use super::*;
use std::{
    io::{Read, Write},
    net::TcpListener,
    thread,
    time::Duration,
};
pub fn dir() -> Option<PathBuf> {
    env::var_os("RIFT_QA_DIR").map(PathBuf::from)
}
pub struct Probe {
    pub enabled: bool,
    step: u8,
    base: PathBuf,
    addr: String,
    key: String,
}
impl Probe {
    pub fn new() -> Self {
        let folder = dir();
        let mut item = Self {
            enabled: folder.is_some(),
            step: 0,
            base: folder.unwrap_or_default(),
            addr: String::new(),
            key: String::new(),
        };
        if item.enabled {
            let probe = item.base.join("fixture");
            fs::create_dir(&probe).unwrap();
            fs::write(probe.join("manifest.json"),r#"{"name":"Rift QA","version":"1.0","key":"MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEAxK0o6E4litB4Y0q2mq11//KT9hi5mMTY3WDhBsLaulNwhp6T2wNaBKJSGz/ZU1VasfKZjGiqrjST+uiSgQEI6lhPBFjWbGGVIwlR+PVzfHvznxTtjCUth5vQPlEYVt9TbEXCgVoyD0hmuz5Muc7g/Y+HahVWohCTl9Kx7y9qDxvkEh3M46ndhu1FEDqNomEO7Crpg6pLnZrpFG0rlOcKWrtIMWeWV0EAA/lPEyKIE6s1DfBRu0tQqUPme59NxmRKSu6iZBz1it3H7950WwleUOCS6klxvh6Z8FEMp1/5Y9js6xLm/+tOKJMax6zC/iypSpqcPDDsKZv4ZrFrKiteqQIDAQAB","manifest_version":3,"action":{"default_popup":"popup.html"},"content_scripts":[{"matches":["http://127.0.0.1/*"],"js":["probe.js"],"run_at":"document_end"}]}"#).unwrap();
            fs::write(
                probe.join("probe.js"),
                "document.documentElement.dataset.rift='MV3-ok';",
            )
            .unwrap();
            fs::write(
                probe.join("popup.html"),
                "<html><body>Rift popup ok</body></html>",
            )
            .unwrap();
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            item.addr = format!("http://{}/", listener.local_addr().unwrap());
            thread::spawn(move || {
                for sock in listener.incoming().flatten() {
                    let mut s = sock;
                    let mut buf = [0u8; 1024];
                    let _ = s.set_read_timeout(Some(Duration::from_secs(3)));
                    let _ = s.read(&mut buf);
                    let _=s.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nConnection: close\r\n\r\n<html><body>Rift extension test</body></html>");
                }
            });
            thread::spawn(|| {
                thread::sleep(Duration::from_secs(90));
                std::process::exit(9);
            });
        }
        item
    }
    fn log(&self, line: &str) {
        let mut f = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.base.join("events.log"))
            .unwrap();
        writeln!(f, "{line}").unwrap();
    }
    pub fn handle(&mut self, msg: &Msg, views: &Views<'_>, tx: &SendTo, flow: &mut ControlFlow) {
        let web = views.web;
        let ui = || views.aux.ui.as_ref().context("Panel closed");
        match msg {
            Msg::Page(url, start) => {
                self.log(&format!("page {} {start}", url.split('?').next().unwrap()));
            }
            _ => self.log(&format!("{} {msg:?}", self.step)),
        }
        let go = || tx.clone();
        let work = (|| -> Result<()> {
            match (self.step, msg) {
                (0, Msg::Page(url, false)) if url.starts_with("https://accounts.faceit.com/") => {
                    self.step = 70;
                    let q = go();
                    thread::spawn(move || {
                        thread::sleep(Duration::from_millis(4200));
                        let _ = q.send_event(Msg::Command("qa-login".into()));
                        thread::sleep(Duration::from_secs(3));
                        let _ = q.send_event(Msg::Command("qa-login-done".into()));
                    });
                }
                (70, Msg::Command(s)) if s == "qa-login" => {
                    capture(web, &self.base.join("login.png"))?;
                    views.bar.snapshot(&self.base.join("login-bar.raw"));
                }
                (70, Msg::Command(s)) if s == "qa-login-done" => {
                    let url = Url::parse(&web.url()?)?;
                    anyhow::ensure!(
                        url.origin().ascii_serialization() == "https://accounts.faceit.com"
                            && url.path() == "/login"
                            && views.aux.ui.is_none()
                            && views.aux.entry_until.is_none(),
                        "login route not ready"
                    );
                    self.log("PASS fresh profile opens FACEIT login");
                    *flow = ControlFlow::Exit;
                }
                (0, Msg::List(rows)) if rows.as_array().unwrap().is_empty() => {
                    verify_profiles(web, ui()?)?;
                    self.log("PASS isolated control profile");
                    self.step = 30;
                    let q = go();
                    thread::spawn(move || {
                        thread::sleep(Duration::from_millis(350));
                        let _ = q.send_event(Msg::Command("qa-preview".into()));
                    });
                }
                (30, Msg::Command(s)) if s == "qa-preview" => {
                    capture(ui()?, &self.base.join("preview.png"))?;
                    if env::var_os("RIFT_LOCALE_QA").is_some() {
                        self.step = 90;
                        let q = go();
                        thread::spawn(move || {
                            for name in ["qa-options", "qa-localized", "qa-done"] {
                                thread::sleep(Duration::from_millis(700));
                                let _ = q.send_event(Msg::Command(name.into()));
                            }
                        });
                        return Ok(());
                    }
                    let q = go();
                    thread::spawn(move || {
                        thread::sleep(Duration::from_millis(350));
                        let _ = q.send_event(Msg::Command("qa-fixture".into()));
                    });
                    self.step = 31;
                }
                (90, Msg::Command(s)) if s == "qa-options" => {
                    ui()?.evaluate_script("document.querySelector('#options').click()")?;
                }
                (90, Msg::Command(s)) if s == "qa-localized" => {
                    capture(ui()?, &self.base.join("settings.png"))?;
                    let q = go();
                    ui()?.evaluate_script_with_callback("(()=>{const l=document.querySelector('#language');const ok=l.value===document.documentElement.lang && l.options.length===6 && document.querySelector('#settings').open && document.querySelector('#open').textContent===L.openSite && document.documentElement.scrollWidth<=window.innerWidth; l.value=l.value==='fr'?'en':'fr';l.dispatchEvent(new Event('change'));return ok})()",move|s|{let _=q.send_event(Msg::Command(format!("qa-locale-{s}")));})?;
                }
                (90, Msg::Command(s)) if s == "qa-locale-true" => {
                    self.step = 91;
                }
                (91, Msg::Command(s)) if s == "qa-done" => {
                    anyhow::ensure!(
                        i18n::preference() == if i18n::code() == "fr" { "en" } else { "fr" }
                    );
                    self.log("PASS translated panel, settings and language switch");
                    *flow = ControlFlow::Exit;
                }
                (31, Msg::Command(s)) if s == "qa-fixture" => {
                    self.step = 60;
                    ui()?.evaluate_script(r#"window.render({game:false,updates:{current:'1.7.0',enabled:true,checking:false,ready:{tag:'v1.7.1',text:'Sample release notes for the update dialog.'}},openUpdate:true})"#)?;
                    let q = go();
                    thread::spawn(move || {
                        thread::sleep(Duration::from_millis(450));
                        let _ = q.send_event(Msg::Command("qa-upgrade".into()));
                    });
                }
                (60, Msg::Command(s)) if s == "qa-upgrade" => {
                    self.step = 61;
                    capture(ui()?, &self.base.join("upgrade.png"))?;
                    let q = go();
                    thread::spawn(move || {
                        thread::sleep(Duration::from_millis(400));
                        let _ = q.send_event(Msg::Command("qa-check-upgrade".into()));
                    });
                }
                (61, Msg::Command(s)) if s == "qa-check-upgrade" => {
                    self.step = 62;
                    let q = go();
                    ui()?.evaluate_script_with_callback(r#"(()=>{let d=document.querySelector('#upgrade'),b=document.querySelector('#updateInstall');const ready=d.open&&!b.disabled;window.render({game:true});const blocked=b.disabled;document.querySelector('#later').click();window.render({game:false,updates:{current:'1.7.0',enabled:true}});return ready&&blocked&&!d.open})()"#,move|s|{let _=q.send_event(Msg::Command(format!("qa-checked-upgrade-{s}")));})?;
                }
                (62, Msg::Command(s)) if s == "qa-checked-upgrade-true" => {
                    self.log("PASS update dialog, defer and game guard");
                    self.step = 32;
                    let q = go();
                    ui()?.evaluate_script_with_callback("(()=>{if(document.querySelector('[data-c=pick]'))return false;document.querySelector('#memoryButton').click();return true})()",move|v|{let _=q.send_event(Msg::Command(format!("qa-report-{v}")));})?;
                }
                (32, Msg::Command(s)) if s == "qa-report-true" => {
                    let q = go();
                    thread::spawn(move || {
                        thread::sleep(Duration::from_millis(400));
                        let _ = q.send_event(Msg::Command("qa-check-report".into()));
                    });
                    self.step = 33;
                }
                (33, Msg::Command(s)) if s == "qa-check-report" => {
                    let q = go();
                    ui()?.evaluate_script_with_callback("(()=>{const ok=document.querySelector('#memory').open&&document.querySelector('#report').innerText.length>10;document.querySelector('#memory').close();return ok})()",move|v|{let _=q.send_event(Msg::Command(format!("qa-report-ok-{v}")));})?;
                    self.step = 34;
                }
                (34, Msg::Command(s)) if s == "qa-report-ok-true" => {
                    self.log("PASS panel and report");
                    self.step = 1;
                    let p = self.base.join("fixture");
                    extensions::manifest(&p)?;
                    let dir = tempfile::Builder::new()
                        .prefix("fixture-")
                        .tempdir_in(&self.base)?;
                    for name in ["probe.js", "manifest.json", "popup.html"] {
                        fs::copy(p.join(name), dir.path().join(name))?;
                    }
                    let _ = go().send_event(Msg::Prepare(Ok(dir)));
                }
                (1, Msg::Prepare(Ok(_))) => {
                    ui()?.evaluate_script(
                        "setTimeout(()=>document.querySelector('#accept').click(),100)",
                    )?;
                }
                (1, Msg::List(rows)) if rows[0]["on"] == true => {
                    self.key = rows[0]["id"].as_str().unwrap().into();
                    anyhow::ensure!(self.key == "jjkfphilkhjjeibhikcmomhkklbdmfeb");
                    self.step = 2;
                    web.load_url(&self.addr)?;
                }
                (2, Msg::Page(url, false)) if url.starts_with(&self.addr) => {
                    self.step = 3;
                    let q = go();
                    web.evaluate_script_with_callback(
                        "document.documentElement.dataset.rift",
                        move |s| {
                            let _ = q.send_event(Msg::Command(format!("qa-{s}")));
                        },
                    )?;
                }
                (3, Msg::Command(s)) if s.contains("MV3-ok") => {
                    self.step = 10;
                    ui()?.evaluate_script("document.querySelector('.menu-btn').click()")?;
                }
                (10, Msg::MenuLoaded(url)) if url.starts_with("chrome-extension://") => {
                    self.step = 11;
                    let q = go();
                    views.content(Tab::Menu).evaluate_script_with_callback(
                        "document.body.innerText.slice(0,60)",
                        move |s| {
                            let _ = q.send_event(Msg::Command(format!("qa-popup-{s}")));
                        },
                    )?;
                }
                (11, Msg::Command(s)) if s.starts_with("qa-popup-") => {
                    anyhow::ensure!(s.contains("Rift popup ok"));
                    self.step = 50;
                    ui()?.evaluate_script("document.querySelector('#measureMenu').click()")?;
                }
                (50, Msg::Measured(result)) => {
                    anyhow::ensure!(
                        result["error"].is_null()
                            && result["rows"][0]["id"] == self.key
                            && result["rows"][0]["ram"].is_number()
                            && result["rows"][0]["cpu"].is_number(),
                        "invalid extension report: {result}"
                    );
                    self.step = 51;
                    let q = go();
                    thread::spawn(move || {
                        thread::sleep(Duration::from_millis(250));
                        let _ = q.send_event(Msg::Command("qa-result".into()));
                    });
                }
                (51, Msg::Command(s)) if s == "qa-result" => {
                    self.step = 52;
                    ui()?.evaluate_script("document.querySelector('#measureMenu').click()")?;
                }
                (52, Msg::List(_)) => {
                    self.step = 53;
                    let q = go();
                    thread::spawn(move || {
                        thread::sleep(Duration::from_millis(400));
                        let _ = q.send_event(Msg::Command("qa-report-preview".into()));
                    });
                }
                (53, Msg::Command(s)) if s == "qa-report-preview" => {
                    self.step = 54;
                    capture(ui()?, &self.base.join("perf.png"))?;
                    let q = go();
                    ui()?.evaluate_script_with_callback("document.querySelector('#perf').open && document.querySelector('#metrics').textContent.includes('Rift QA')",move|s|{let _=q.send_event(Msg::Command(format!("qa-ext-{s}")));})?;
                }
                (54, Msg::Command(s)) if s == "qa-ext-true" => {
                    self.log("PASS extension performance dialog");
                    self.step = 55;
                    let q = go();
                    thread::spawn(move || {
                        thread::sleep(Duration::from_millis(550));
                        let _ = q.send_event(Msg::Command("qa-end-report".into()));
                    });
                }
                (55, Msg::Command(s)) if s == "qa-end-report" => {
                    self.step = 56;
                    ui()?.evaluate_script("document.querySelector('#endPerf').click();document.querySelector('#measureButton').click()")?;
                }
                (56, Msg::Measured(result)) => {
                    anyhow::ensure!(
                        result["error"].is_null()
                            && result["rows"][0]["id"] == self.key
                            && result["site"]["ram"].is_number(),
                        "panel measurement failed"
                    );
                    self.log("PASS panel measurement");
                    ui()?.evaluate_script("document.querySelector('#endPerf').click()")?;
                    self.step = 4;
                    extensions::query(web, go(), Some((self.key.clone(), false)))?;
                }
                (4, Msg::List(rows)) if rows[0]["on"] == false => {
                    self.step = 5;
                    extensions::query(web, go(), Some((self.key.clone(), true)))?;
                }
                (5, Msg::List(rows)) if rows.as_array().unwrap().is_empty() => {
                    self.step = 6;
                    self.log("PASS add, inject, disable, remove");
                    ui()?.evaluate_script("document.querySelector('[data-c=faceit]').click()")?;
                }
                (6, Msg::Page(url, false)) if url.starts_with("https://") => {
                    if !url.starts_with("https://accounts.faceit.com/") {
                        return Ok(());
                    }
                    self.log("PASS panel opens official sign-in");
                    self.step = 7;
                    let q = go();
                    web.evaluate_script_with_callback("JSON.stringify([document.title,location.hostname,document.body.innerText.length])",move |s|{let _=q.send_event(Msg::Command(format!("qa-title-{s}")));})?;
                }
                (7, Msg::Command(s)) if s.starts_with("qa-title-") => {
                    let q = go();
                    self.step = 8;
                    thread::spawn(move || {
                        thread::sleep(Duration::from_secs(6));
                        let _ = q.send_event(Msg::Command("qa-finish".into()));
                    });
                }
                (8, Msg::Command(s)) if s == "qa-finish" => {
                    let q = go();
                    self.step = 9;
                    web.evaluate_script_with_callback("JSON.stringify([document.title,location.hostname,document.body.innerText.length])",move |s|{let _=q.send_event(Msg::Command(format!("qa-final-{s}")));})?;
                }
                (9, Msg::Command(s)) if s.starts_with("qa-final-") => {
                    anyhow::ensure!(
                        views.aux.ui.is_none()
                            && views.aux.shop.is_none()
                            && views.aux.menu.is_none()
                    );
                    // Exercise suspension on a public page, outside the authentication flow.
                    self.step = 71;
                    web.load_url(home())?;
                }
                (71, Msg::Page(url, false)) if url == home() => {
                    self.step = 72;
                    let q = go();
                    thread::spawn(move || {
                        thread::sleep(Duration::from_millis(2400));
                        let _ = q.send_event(Msg::Command("qa-resume-checks".into()));
                    });
                }
                (72, Msg::Command(s)) if s == "qa-resume-checks" => {
                    anyhow::ensure!(web.url()? == home(), "unexpected login loop");
                    self.log("PASS return to home without login loop");
                    self.step = 22;
                    let _ = go().send_event(Msg::Game(true));
                    let q = go();
                    thread::spawn(move || {
                        thread::sleep(Duration::from_millis(300));
                        let _ = q.send_event(Msg::Command("qa-low".into()));
                    });
                }
                (22, Msg::Command(s)) if s == "qa-low" => {
                    check_target(web, 1)?;
                    views.bar.snapshot(&self.base.join("bar.raw"));
                    self.step = 39;
                    let q = go();
                    web.evaluate_script_with_callback(r#"document.getAnimations().filter(a=>a.effect?.getTiming().iterations===Infinity && a.effect?.target?.childElementCount>=4).map(a=>a.playState)"#,move|s|{let _=q.send_event(Msg::Command(format!("qa-motion-low-{s}")));})?;
                }
                (39, Msg::Command(s)) if s.starts_with("qa-motion-low-") => {
                    self.step = 40;
                    let _ = go().send_event(Msg::Coverage(true));
                    let q = go();
                    thread::spawn(move || {
                        thread::sleep(Duration::from_millis(300));
                        let _ = q.send_event(Msg::Command("qa-covered".into()));
                    });
                }
                (40, Msg::Command(s)) if s == "qa-covered" => {
                    use wry::WebViewExtWindows;
                    let mut visible = windows::core::BOOL::default();
                    unsafe {
                        web.controller().IsVisible(&mut visible)?;
                    }
                    use tao::platform::windows::WindowExtWindows;
                    let foreground = unsafe {
                        windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow() as isize
                            == views.win.hwnd()
                    };
                    self.log(&format!(
                        "controller visible={} foreground={foreground} window visible={}",
                        visible.as_bool(),
                        views.win.is_visible()
                    ));
                    anyhow::ensure!(!visible.as_bool(), "controller remains visible");
                    let q = go();
                    web.evaluate_script_with_callback(
                        r#"(()=>{window.__riftProbe={url:location.href};setTimeout(()=>window.__riftProbe.fired=document.hidden,60);return document.hidden})()"#,
                        move |s| { let _=q.send_event(Msg::Command(format!("qa-hidden-{s}"))); },
                    )?;
                    self.step = 41;
                }
                (41, Msg::Command(s)) if s.starts_with("qa-hidden-") => {
                    anyhow::ensure!(s.ends_with("true"), "page still visible");
                    self.step = 42;
                    let q = go();
                    thread::spawn(move || {
                        thread::sleep(Duration::from_millis(2300));
                        let _ = q.send_event(Msg::Coverage(false));
                        thread::sleep(Duration::from_millis(300));
                        let _ = q.send_event(Msg::Command("qa-restore".into()));
                    });
                }
                (42, Msg::Command(s)) if s == "qa-restore" => {
                    check_target(web, 1)?;
                    self.step = 43;
                    let q = go();
                    web.evaluate_script_with_callback(
                        r#"(()=>{const p=window.__riftProbe;delete window.__riftProbe;return [document.hidden,p?.fired,p?.url===location.href,document.body.innerText.length>250]})()"#,
                        move|s|{let _=q.send_event(Msg::Command(format!("qa-restored-{s}")));},
                    )?;
                }
                (43, Msg::Command(s)) if s.starts_with("qa-restored-") => {
                    anyhow::ensure!(
                        s.ends_with("[false,true,true,true]"),
                        "visibility, timer, URL or DOM did not survive: {s}"
                    );
                    self.log("PASS hidden timer and restore without reload");
                    self.step = 23;
                    let _ = go().send_event(Msg::Game(false));
                    let _ = go().send_event(Msg::Command("qa-normal".into()));
                }
                (23, Msg::Command(s)) if s == "qa-normal" => {
                    check_target(web, 0)?;
                    self.log("PASS low and normal targets");
                    self.step = 44;
                    let q = go();
                    thread::spawn(move || {
                        thread::sleep(Duration::from_millis(1450));
                        let _ = q.send_event(Msg::Command("qa-video".into()));
                    });
                }
                (44, Msg::Command(s)) if s == "qa-video" => {
                    self.step = 45;
                    let q = go();
                    web.evaluate_script_with_callback(
                        r#"(()=>{const a=[...document.querySelectorAll('video')].filter(v=>v.muted&&v.autoplay&&!v.controls&&!v.srcObject&&v.videoWidth>0);return [a.length,a.some(v=>!v.paused||v.ended)]})()"#,
                        move|s|{let _=q.send_event(Msg::Command(format!("qa-media-{s}")));},
                    )?;
                }
                (45, Msg::Command(s)) if s.starts_with("qa-media-") => {
                    if s.ends_with("[0,false]") {
                        self.log("SKIP no homepage clip");
                    } else {
                        anyhow::ensure!(s.ends_with(",true]"), "video failed to resume: {s}");
                        self.log("PASS muted autoplay resumed");
                    }
                    self.step = 46;
                    let q = go();
                    web.evaluate_script_with_callback(r#"document.getAnimations().filter(a=>a.effect?.getTiming().iterations===Infinity && a.effect?.target?.childElementCount>=4).map(a=>a.playState)"#,move|s|{let _=q.send_event(Msg::Command(format!("qa-motion-normal-{s}")));})?;
                }
                (46, Msg::Command(s)) if s.starts_with("qa-motion-normal-") => {
                    self.step = 21;
                    views.bar.test_panel();
                }
                (21, Msg::List(_)) => {
                    self.step = 12;
                    ui()?.evaluate_script("document.querySelector('#submit').click()")?;
                }
                (12, Msg::Discovery(url, false))
                    if url.starts_with("https://chromewebstore.google.com/search/") =>
                {
                    self.step = 13;
                    let q = go();
                    thread::spawn(move || {
                        thread::sleep(Duration::from_secs(3));
                        let _ = q.send_event(Msg::Command("qa-results".into()));
                    });
                }
                (13, Msg::Command(s)) if s == "qa-results" => {
                    self.step = 14;
                    let q = go();
                    views.shop()?.evaluate_script_with_callback("JSON.stringify([document.title,document.body.innerText.length,document.body.innerText.slice(0,120),document.querySelectorAll('a[href*=detail]').length])",move|s|{let _=q.send_event(Msg::Command(format!("qa-store-{s}")));})?;
                }
                (14, Msg::Command(s)) if s.starts_with("qa-store-") => {
                    self.step = 15;
                    let _ = go().send_event(Msg::Command(format!(
                        "detail:https://chromewebstore.google.com/detail/{}?hl=en",
                        store::SAMPLE
                    )));
                }
                (15, Msg::Discovery(url, false)) if url.contains(store::SAMPLE) => {
                    self.step = 16;
                    ui()?.evaluate_script("document.querySelector('#install').click()")?;
                }
                (16, Msg::Prepare(Ok(dir))) => {
                    self.log(&format!(
                        "signed review {:?}",
                        extensions::manifest(dir.path())?
                    ));
                    self.step = 17;
                    let q = go();
                    thread::spawn(move || {
                        thread::sleep(Duration::from_millis(350));
                        let _ = q.send_event(Msg::Command("qa-review".into()));
                    });
                }
                (17, Msg::Command(s)) if s == "qa-review" => {
                    capture(ui()?, &self.base.join("review.png"))?;
                    ui()?.evaluate_script(
                        "setTimeout(()=>document.querySelector('#cancel').click(),250)",
                    )?;
                }
                (17, Msg::Command(s)) if s == "cancel" => {
                    self.step = 18;
                    let _ = go().send_event(Msg::Command("qa-check".into()));
                }
                (18, Msg::Command(s)) if s == "qa-check" => {
                    anyhow::ensure!(fs::read_dir(self.base.join("Packages"))?.next().is_none());
                    self.log("DONE - cancelled package discarded");
                    *flow = ControlFlow::Exit;
                }
                (_, Msg::Error(_)) => *flow = ControlFlow::Exit,
                _ => {}
            }
            Ok(())
        })();
        if let Err(e) = work {
            self.log(&format!("failed {e:#}"));
            *flow = ControlFlow::Exit;
        }
    }
}

fn capture(view: &WebView, file: &Path) -> Result<()> {
    use webview2_com::{
        CapturePreviewCompletedHandler,
        Microsoft::Web::WebView2::Win32::COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,
    };
    use windows::{
        core::HSTRING,
        Win32::{
            System::Com::{STGM_CREATE, STGM_SHARE_EXCLUSIVE, STGM_WRITE},
            UI::Shell::SHCreateStreamOnFileEx,
        },
    };
    use wry::WebViewExtWindows;
    unsafe {
        let stream = SHCreateStreamOnFileEx(
            &HSTRING::from(file),
            (STGM_CREATE | STGM_SHARE_EXCLUSIVE | STGM_WRITE).0,
            0,
            true,
            None,
        )?;
        let cb = CapturePreviewCompletedHandler::create(Box::new(|r| r));
        view.webview().CapturePreview(
            COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,
            &stream,
            &cb,
        )?;
    }
    Ok(())
}

fn check_target(view: &WebView, value: i32) -> Result<()> {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2_19, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL,
    };
    use windows::core::Interface;
    use wry::WebViewExtWindows;
    let mut level = COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL(-1);
    unsafe {
        view.webview()
            .cast::<ICoreWebView2_19>()?
            .MemoryUsageTargetLevel(&mut level)?;
    }
    anyhow::ensure!(level.0 == value, "expected {value}, got {}", level.0);
    Ok(())
}

fn verify_profiles(site: &WebView, controls: &WebView) -> Result<()> {
    use webview2_com::{take_pwstr, Microsoft::Web::WebView2::Win32::ICoreWebView2_13};
    use windows::core::{Interface, PWSTR};
    use wry::WebViewExtWindows;
    fn path(web: &WebView) -> Result<String> {
        let mut value = PWSTR::null();
        unsafe {
            web.webview()
                .cast::<ICoreWebView2_13>()?
                .Profile()?
                .ProfilePath(&mut value)?;
        }
        Ok(take_pwstr(value))
    }
    anyhow::ensure!(path(site)? != path(controls)?);
    Ok(())
}
