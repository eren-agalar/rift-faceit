#![windows_subsystem = "windows"]
mod bar;
mod i18n;
use i18n::home;
use tao::platform::windows::WindowExtWindows;
#[cfg(feature = "qa")]
mod bench;
mod extension_meter;
mod extensions;
mod game;
mod meter;
mod update;
mod views;
use views::{Aux, Views};
mod store;
use tempfile::TempDir;
#[cfg(feature = "qa")]
mod qa;
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::{
    env, fs,
    path::{Path, PathBuf},
};
use tao::{
    dpi::{LogicalPosition, LogicalSize},
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    window::{Icon, Theme, Window, WindowBuilder},
};
use url::Url;
use wry::{
    NewWindowResponse, PageLoadEvent, Rect, WebContext, WebView, WebViewBuilder,
    WebViewBuilderExtWindows,
};

const BAR: f64 = 60.;
type SendTo = EventLoopProxy<Msg>;
#[derive(Debug)]
enum Msg {
    Command(String),
    Update(update::Event),
    Game(bool),
    Coverage(bool),
    CheckFocus,
    Reveal,
    Reclaim,
    Page(String, bool),
    Discovery(String, bool),
    Link(Url),
    MenuLoaded(String),
    Prepare(std::result::Result<TempDir, String>),
    Added(String),
    Changed(&'static str),
    List(Value),
    MeasureAgain(Box<extension_meter::Sample>),
    Measured(Value),
    Error(String),
}
fn data_root() -> Result<PathBuf> {
    #[cfg(feature = "qa")]
    if let Some(p) = qa::dir() {
        return Ok(p);
    }
    if let Some(folder) = env::var_os("RIFT_DATA_DIR").map(PathBuf::from) {
        if !folder.is_absolute() {
            bail!(crate::i18n::t("rootError"))
        }
        return Ok(folder);
    }
    Ok(
        PathBuf::from(env::var_os("LOCALAPPDATA").context(crate::i18n::t("folderError"))?)
            .join("Rift"),
    )
}
fn review(dir: &TempDir) -> Result<Value> {
    let (name, perms) = extensions::manifest(dir.path())?;
    let key = dir
        .path()
        .file_name()
        .context(crate::i18n::t("badPackage"))?
        .to_string_lossy();
    let key = key.split('-').next().unwrap_or_default();
    Ok(
        json!({"review":{"name":name,"permissions":perms,"source":format!("{} · {key}",i18n::t("store"))}}),
    )
}
fn allowed(s: &str) -> bool {
    if s == "about:blank" {
        return true;
    }
    #[cfg(feature = "qa")]
    if qa::dir().is_some() && s.starts_with("http://127.0.0.1:") {
        return true;
    }
    Url::parse(s).is_ok_and(|u| https(&u))
}
fn https(u: &Url) -> bool {
    u.scheme() == "https"
        && u.host_str().is_some()
        && u.username().is_empty()
        && u.password().is_none()
}
fn event(ui: &WebView, v: Value) {
    let _ = ui.evaluate_script(&format!("window.render?.({v})"));
}
fn rect(y: f64, w: f64, h: f64) -> Rect {
    Rect {
        position: LogicalPosition::new(0., y).into(),
        size: LogicalSize::new(w.max(1.), h.max(1.)).into(),
    }
}
#[derive(PartialEq, Eq, Clone, Copy)]
enum Tab {
    Desk,
    Faceit,
    Shop,
    Menu,
}

fn filter_on_page(url: &str) -> bool {
    let Some(p) = url.strip_prefix("https://www.faceit.com/") else {
        return false;
    };
    !p.split(['?', '#'])
        .next()
        .unwrap_or("")
        .split('/')
        .any(|s| {
            matches!(
                s,
                "login"
                    | "signup"
                    | "auth"
                    | "oauth"
                    | "register"
                    | "checkout"
                    | "payment"
                    | "subscriptions"
                    | "billing"
            )
        })
}
// Only match third-party advertising scripts, not logins, first-party resources or site APIs.
fn lightweight(view: &WebView, enabled: std::rc::Rc<std::cell::Cell<bool>>) -> Result<()> {
    use webview2_com::{
        Microsoft::Web::WebView2::Win32::COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT,
        WebResourceRequestedEventHandler,
    };
    use windows::core::{w, HSTRING};
    use wry::WebViewExtWindows;
    let core = view.webview();
    let env = view.environment();
    let mut token = 0;
    unsafe {
        core.add_WebResourceRequested(
            &WebResourceRequestedEventHandler::create(Box::new(move |sender, args| {
                if !enabled.get() {
                    return Ok(());
                }
                let (Some(sender), Some(args)) = (sender, args) else {
                    return Ok(());
                };
                let mut source = windows::core::PWSTR::null();
                sender.Source(&mut source)?;
                let url = webview2_com::take_pwstr(source);
                if filter_on_page(&url) {
                    let response = env.CreateWebResourceResponse(
                        None,
                        204,
                        w!("No Content"),
                        w!("Cache-Control: no-store\r\nContent-Type: application/javascript"),
                    )?;
                    args.SetResponse(&response)?;
                }
                Ok(())
            })),
            &mut token,
        )?;
        for pattern in [
            "https://connect.facebook.net/*/fbevents.js*",
            "https://analytics.tiktok.com/i18n/pixel/*",
            "https://www.redditstatic.com/ads/pixel.js*",
            "https://static.ads-twitter.com/uwt.js*",
            "https://www.google-analytics.com/analytics.js*",
            "https://www.googletagmanager.com/gtag/js*",
            "https://www.googletagmanager.com/gtm.js*",
            "https://cdn.mouseflow.com/projects/*.js*",
        ] {
            core.AddWebResourceRequestedFilter(
                &HSTRING::from(pattern),
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT,
            )?;
        }
    }
    Ok(())
}

fn startup_mode(root: &Path) -> String {
    match fs::read_to_string(root.join("startup")).as_deref() {
        Ok("desk") => "desk",
        _ => "faceit",
    }
    .into()
}
fn enter_faceit(web: &WebView, aux: &mut Aux) -> Result<()> {
    web.load_url(home())?;
    aux.entry_until = Some(std::time::Instant::now() + std::time::Duration::from_secs(5));
    Ok(())
}

fn route_guest(web: &WebView, tx: &SendTo, fresh: bool) -> Result<()> {
    let send = tx.clone();
    web.evaluate_script_with_callback(include_str!("entry.js"), move |guest| {
        if !fresh && guest != "true" {
            let _ = send.send_event(Msg::Reveal);
        }
    })?;
    Ok(())
}
fn confirm(title: &str, text: &str) -> bool {
    rfd::MessageDialog::new()
        .set_title(title)
        .set_description(text)
        .set_buttons(rfd::MessageButtons::YesNo)
        .set_level(rfd::MessageLevel::Warning)
        .show()
        == rfd::MessageDialogResult::Yes
}
fn icon() -> Option<Icon> {
    let dir =
        ico::IconDir::read(std::io::Cursor::new(include_bytes!("../assets/rift.ico"))).ok()?;
    let im = dir.entries().first()?.decode().ok()?;
    Icon::from_rgba(im.rgba_data().to_vec(), im.width(), im.height()).ok()
}
fn main() {
    if let Err(e) = run() {
        #[cfg(feature = "qa")]
        if let Some(path) = qa::dir() {
            let _ = fs::write(path.join("fatal.txt"), format!("{e:#}"));
            return;
        }
        rfd::MessageDialog::new()
            .set_title(crate::i18n::t("startupError"))
            .set_description(format!("{e:#}\n\n{}", i18n::t("runtimeError")))
            .set_level(rfd::MessageLevel::Error)
            .show();
    }
}
fn run() -> Result<()> {
    #[cfg(feature = "qa")]
    let start = std::time::Instant::now();
    let root = data_root()?;
    fs::create_dir_all(&root)?;
    let settings = env::args_os().skip(1).any(|v| v == "--settings");
    let eloop = EventLoopBuilder::<Msg>::with_user_event().build();
    let tx = eloop.create_proxy();
    #[cfg(feature = "qa")]
    let testing = qa::dir().is_some();
    #[cfg(not(feature = "qa"))]
    let testing = false;
    let win = WindowBuilder::new()
        .with_focusable(!testing)
        .with_focused(!testing)
        .with_title("Rift  ·  FACEIT")
        .with_theme(Some(Theme::Dark))
        .with_background_color((18, 18, 20, 255))
        .with_window_icon(icon())
        .with_inner_size(LogicalSize::new(1280., 836.))
        .with_min_inner_size(LogicalSize::new(830., 570.))
        .with_visible(false)
        .build(&eloop)?;
    let mut mode = startup_mode(&root);
    let mut loaded = mode == "faceit" && !settings;
    let mut tab = if loaded { Tab::Faceit } else { Tab::Desk };
    let bar = bar::Bar::new(&win, tx.clone())?;
    if loaded {
        bar.layout(&win);
        bar.visible(true);
        if !testing {
            win.set_visible(true);
            unsafe {
                windows_sys::Win32::Graphics::Gdi::UpdateWindow(win.hwnd() as _);
            }
        }
        #[cfg(feature = "qa")]
        bench::mark(start, "shell");
    }
    let mut fresh_profile = !root.join("Faceit").exists();
    let mut remote = WebContext::new(Some(root.join("Faceit")));
    let size = win.inner_size().to_logical::<f64>(win.scale_factor());
    let out = tx.clone();
    let links = tx.clone();
    let web = WebViewBuilder::new_with_web_context(&mut remote)
        .with_initialization_script(include_str!("faceit.js"))
        .with_default_context_menus(false)
        .with_browser_extensions_enabled(true)
        .with_additional_browser_args("--no-first-run")
        .with_background_color((18, 18, 20, 255))
        .with_bounds(rect(BAR, size.width, size.height - BAR))
        .with_visible(false)
        .with_focused(false)
        .with_navigation_handler(|url| allowed(&url))
        .with_new_window_req_handler(move |url, _| {
            if let Ok(u) = Url::parse(&url) {
                if https(&u) {
                    let _ = links.send_event(Msg::Link(u));
                }
            }
            NewWindowResponse::Deny
        })
        .with_on_page_load_handler(move |state, url| {
            let _ = out.send_event(Msg::Page(url, matches!(state, PageLoadEvent::Started)));
        })
        .build_as_child(&win)?;
    let compat = root.join("compatibility");
    let lite = std::rc::Rc::new(std::cell::Cell::new(!compat.exists()));
    if lightweight(&web, lite.clone()).is_err() {
        lite.set(false);
    }
    let mut aux = Aux::default();
    if loaded {
        enter_faceit(&web, &mut aux)?;
    }
    let mut route_pending = loaded;
    let mut monitor = game::watch(tx.clone(), root.clone(), win.hwnd())?;
    let no_update = root.join("no-auto-update");
    let mut updates = update::Updater::default();
    updates.disabled = no_update.is_file();
    let mut playing = false;
    let mut busy = false;
    let mut pending: Option<TempDir> = None;
    let mut committing = false;
    let mut measuring = false;
    let mut measurement = Value::Null;
    let mut enabled = std::collections::HashSet::<String>::new();
    let entries = root.join("Menus");
    {
        let mut views = Views {
            win: &win,
            web: &web,
            bar: &bar,
            aux: &mut aux,
            tx: &tx,
            root: &root,
        };
        if !loaded {
            views.ensure_panel()?;
        }
        views.show(tab, loaded);
    }
    #[cfg(feature = "qa")]
    let mut test = (!bench::enabled()).then(qa::Probe::new);
    #[cfg(feature = "qa")]
    bench::mark(start, "built");
    if !testing && !loaded {
        win.set_visible(true);
    }
    eloop.run(move |ev,_,flow|{
        *flow=ControlFlow::Wait;
        let _keep=&remote;
        let mut views=Views{win:&win,web:&web,bar:&bar,aux:&mut aux,tx:&tx,root:&root};
        match ev{
            Event::LoopDestroyed=>monitor.close(),
            Event::WindowEvent{event:WindowEvent::CloseRequested,..}=>*flow=ControlFlow::Exit,
            Event::WindowEvent{event:WindowEvent::Focused(true),..} if win.is_visible()=>{views.coverage(tab,false);views.check_focus();}
            Event::WindowEvent{event:WindowEvent::Resized(_)|WindowEvent::ScaleFactorChanged{..},..}=>views.layout(tab),
            Event::UserEvent(msg)=>{
                #[cfg(feature="qa")] if testing{if let Some(test)=test.as_mut(){test.handle(&msg,&views,&tx,flow);}else{bench::handle(start,&msg,&web,&tx,flow);}}
                let result=(||->Result<()>{
                match msg{
                    Msg::Coverage(covered)=>{
                        #[cfg(feature="qa")] if bench::enabled(){bench::mark(start,if covered{"covered"}else{"visible"});}
                        views.coverage(tab,covered);
                    }
                    Msg::Update(event)=>{
                        if !testing {updates.process(event,&root,&tx);views.event(updates.state());}
                    }
                    Msg::CheckFocus=>views.check_focus(),
                    Msg::Reveal=>views.reveal(tab),
                    Msg::Reclaim=>views.reclaim(),
                    Msg::Game(on)=>{
                        playing=on;
                        if !on{views.coverage(tab,false);}
                        views.game(on);
                        #[cfg(feature="qa")] if bench::enabled(){bench::mark(start,if on{"game-low"}else{"normal"});}
                    }
                    Msg::Link(url)=>{
                        if tab==Tab::Faceit && !busy{
                            if store::is_store(&url){views.open_shop(url.as_str())?;tab=Tab::Shop;views.show(tab,loaded);}
                            else{web.load_url(url.as_str())?;}
                        }
                    }
                    Msg::Page(url,loading)=>{
                        if !loading && url!="about:blank" {
                            let first = std::mem::take(&mut route_pending);
                            if first && url==home() {
                                if route_guest(&web,&tx,fresh_profile).is_err(){views.reveal(tab);}
                                fresh_profile=false;
                            } else {
                                views.reveal(tab);
                            }
                        }
                        if let Ok(u)=Url::parse(&url){
                            bar.page(u.host_str().unwrap_or("faceit.com"),loading);
                            if u.host_str()==Some("www.faceit.com"){views.page_ready();}
                        }
                    }
                    Msg::Discovery(url,loading) if tab==Tab::Shop=>{
                        views.event(json!({"loading":loading,"host":Url::parse(&url)?.host_str()}));
                    }
                    Msg::MenuLoaded(url) if tab==Tab::Menu && !url.starts_with("chrome-extension://")=>bail!(crate::i18n::t("menuError")),
                    Msg::Discovery(..)|Msg::MenuLoaded(..)=>{}
                    Msg::MeasureAgain(sample)=>extension_meter::finish(&web,*sample),
                    Msg::Measured(result)=>{
                        measuring=false;
                        measurement=result;
                        views.event(json!({"measuring":false,"measurement":measurement}));
                    }
                    Msg::List(mut rows)=>{
                        enabled.clear();
                        for row in rows.as_array_mut().unwrap(){
                            let id=row["id"].as_str().unwrap().to_owned();
                            if row["on"]==true{enabled.insert(id.clone());}
                            row["menu"]=json!(entries.join(id).is_file());
                        }
                        views.event(json!({"list":rows}));
                    }
                    Msg::Error(text)=>bail!(text),
                    Msg::Prepare(result)=>{
                        let item=result.map_err(anyhow::Error::msg)?;
                        let info=review(&item)?;
                        pending=Some(item);
                        views.event(info);
                    }
                    Msg::Added(key)=>{
                        committing=false;
                        if let Some(item)=pending.take(){
                            let page=extensions::entry(item.path(),&key);
                            let _=item.keep();
                            if let Some(page)=page{fs::create_dir_all(&entries)?;fs::write(entries.join(&key),page)?;}
                            else if entries.join(&key).is_file(){fs::remove_file(entries.join(&key))?;}
                        }
                        let _=tx.send_event(Msg::Changed(crate::i18n::t("installed")));
                    }
                    Msg::Changed(text)=>{
                        busy=false;
                        views.event(json!({"message":text,"busy":false}));
                        extensions::query(&web,tx.clone(),None)?;
                        if loaded{web.reload()?;}
                    }
                    Msg::Command(command)=>{
                        let cmd=command.as_str();
                        if busy && (committing || !matches!(cmd,"accept"|"cancel")){return Ok(())}
                        match cmd{
                            "lite-on"|"lite-off"=>{
                                let on=cmd=="lite-on";
                                if on{if compat.is_file(){fs::remove_file(&compat)?;}}else{fs::write(&compat,"1")?;}
                                lite.set(on);
                                views.event(json!({"lite":on,"message":crate::i18n::t("saved")}));
                            }
                            "measure" if !measuring && matches!(tab,Tab::Desk|Tab::Menu)=>{
                                measuring=true;
                                views.event(json!({"measuring":true}));
                                extension_meter::start(&web,&enabled,tx.clone());
                            }
                            "report"=>{
                                let path=root.join("Rift-CS2-RAM.md");
                                let report=fs::metadata(&path).ok().filter(|m|m.len()<32768).and_then(|_|fs::read_to_string(path).ok()).unwrap_or_default();
                                views.event(json!({"report":report}));
                            }
                            "update-check" if !testing=>{
                                updates.start(&root,&tx,true);
                                views.event(updates.state());
                            }
                            "update-enable"|"update-disable" if !testing=>{
                                let disable=cmd=="update-disable";
                                if disable{fs::write(&no_update,"1")?;}
                                else if no_update.is_file(){fs::remove_file(&no_update)?;}
                                updates.disabled=disable;
                                views.event(updates.state());
                            }
                            "update-install" if !testing && !playing=>{
                                match updates.install(){
                                    Ok(true)=>*flow=ControlFlow::Exit,
                                    Ok(false)=>views.event(updates.state()),
                                    Err(_)=>{
                                        updates.pending=None;
                                        updates.status=crate::i18n::t("setupError").into();
                                        views.event(updates.state());
                                        if tab==Tab::Faceit{bail!("{}",updates.status);}
                                    }
                                }
                            }
                            "ready"=>{
                                views.event(updates.state());
                                views.event(json!({"language":i18n::preference(),"mode":mode,"lite":lite.get(),"path":root.display().to_string(),"measuring":measuring,"measurement":measurement}));
                                views.render(tab,loaded);
                                extensions::query(&web,tx.clone(),None)?;
                            }
                            "panel"=>{
                                let existing=views.aux.ui.is_some();
                                views.ensure_panel()?;
                                tab=Tab::Desk;
                                views.show(tab,loaded);
                                if existing{extensions::query(&web,tx.clone(),None)?;}
                            }
                            "faceit"|"home"=>{
                                if !loaded {
                                    enter_faceit(&web,views.aux)?;
                                    route_pending=true;
                                    loaded=true;
                                } else if cmd=="home" && web.url()? != home() {
                                    web.load_url(home())?;
                                    route_pending=true;
                                } else if web.url()? == home() && !route_pending {
                                    route_guest(&web,&tx,false)?;
                                }
                                if tab!=Tab::Faceit{tab=Tab::Faceit;views.show(tab,loaded);}
                            }
                            "sync"=>{extensions::query(&web,tx.clone(),None)?;}
                            "back"=>{let _=views.content(tab).go_back();}
                            "next"=>{let _=views.content(tab).go_forward();}
                            "refresh"=>{views.content(tab).reload()?;}
                            _ if cmd.starts_with("detail:")=>{
                                let url=&cmd[7..];
                                if tab==Tab::Shop && store::is_store(&Url::parse(url)?){views.shop()?.load_url(url)?;}
                            }
                            _ if cmd.starts_with("menu:")=>{
                                let key=&cmd[5..];
                                if enabled.contains(key) && store::id(key).is_ok(){
                                    let page=fs::read_to_string(entries.join(key))?;
                                    if !page.starts_with(&format!("chrome-extension://{key}/")){bail!(crate::i18n::t("menuError"))}
                                    views.open_menu(&page)?;
                                    tab=Tab::Menu;views.show(tab,loaded);
                                }
                            }
                            _ if cmd.starts_with("find:")||cmd=="install"=>{
                                let input=match cmd{
                                    "install" if tab==Tab::Shop=>views.shop()?.url()?,
                                    _=>cmd.strip_prefix("find:").context(crate::i18n::t("openStore"))?.to_string()
                                };
                                if cmd.starts_with("find:") && store::id(&input).is_err(){
                                    views.open_shop(&store::search(&input)?)?;
                                    tab=Tab::Shop;views.show(tab,loaded);
                                }else{
                                    let key=store::id(&input)?;
                                    let out=tx.clone();
                                    let base=root.clone();
                                    tab=Tab::Desk;views.show(tab,loaded);
                                    busy=true;
                                    views.event(json!({"busy":true,"status":crate::i18n::t("downloading")}));
                                    std::thread::spawn(move||{
                                        let result=store::prepare(&base,&key).map_err(|e|format!("{e:#}"));
                                        let _=out.send_event(Msg::Prepare(result));
                                    });
                                }
                            }
                            "cancel" if pending.is_some()=>{pending=None;busy=false;views.event(json!({"busy":false,"message":crate::i18n::t("cancelled")}));}
                            "accept" if pending.is_some()=>{
                                views.event(json!({"busy":true,"status":crate::i18n::t("installing")}));
                                committing=true;
                                extensions::add(&web,pending.as_ref().unwrap().path(),tx.clone())?;
                            }
                            _ if cmd.starts_with("lang:")=>{
                                let result=i18n::save(&cmd[5..]);
                                views.event(json!({"language":i18n::preference()}));
                                result?;
                                views.event(json!({"message":i18n::t("restart")}));
                            }
                            _ if cmd.starts_with("mode:")=>{
                                let value=&cmd[5..];
                                if ["desk","faceit"].contains(&value){
                                    fs::write(root.join("startup"),value)?;
                                    mode=value.into();views.event(json!({"message":crate::i18n::t("startupSaved"),"mode":mode}));
                                }
                            }
                            _ if cmd.starts_with("toggle:")||cmd.starts_with("remove:")=>{
                                let (op,id)=cmd.split_once(':').unwrap();let remove=op=="remove";
                                if !remove||confirm(crate::i18n::t("removeTitle"),crate::i18n::t("removeAsk")){
                                    extensions::query(&web,tx.clone(),Some((id.into(),remove)))?;busy=true;
                                }
                            }
                            _=>()
                        }
                    }
                } Ok(())})();
                if let Err(e)=result{
                    busy=false;committing=false;pending=None;
                    if tab==Tab::Menu{tab=Tab::Desk;views.show(tab,loaded);}
                    if views.aux.ui.is_some(){views.event(json!({"busy":false,"error":format!("{e:#}")}));}
                    else if !testing{rfd::MessageDialog::new().set_title("Rift").set_description(format!("{e:#}")).show();}
                }
            }
            _=>()
        }
        if let Some(deadline)=views.aux.entry_until {
            if std::time::Instant::now() >= deadline {views.reveal(tab);}
            else if *flow==ControlFlow::Wait {*flow=ControlFlow::WaitUntil(deadline);}
        }
        if updates.pending.is_some() && !playing && !busy && !measuring && *flow!=ControlFlow::Exit
            && matches!(tab,Tab::Faceit|Tab::Desk) && views.foreground() && updates.notify(){
            if tab==Tab::Desk{
                views.event(json!({"openUpdate":true}));
            }else if let Some(text)=updates.prompt(){
                if confirm(crate::i18n::t("updateTitle"),&text){
                    let _=tx.send_event(Msg::Command("update-install".into()));
                }
            }
        }
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn default_and_explicit_startup() -> Result<()> {
        let root = tempfile::tempdir()?;
        assert_eq!(startup_mode(root.path()), "faceit");
        for choice in ["desk", "faceit"] {
            fs::write(root.path().join("startup"), choice)?;
            assert_eq!(startup_mode(root.path()), choice);
        }
        Ok(())
    }

    #[test]
    fn secure_urls() {
        assert!(allowed(home()));
        assert!(allowed("https://accounts.faceit.com/"));
        for url in [
            "javascript:alert(1)",
            "http://www.faceit.com",
            "file:///c:/",
            "https://a@b.com/",
            "data:text/html,<b>x</b>",
            "ms-edge:example",
        ] {
            assert!(!allowed(url))
        }
    }
    #[test]
    fn resources_are_scoped() {
        assert!(filter_on_page(home()));
        assert!(filter_on_page("https://www.faceit.com/tr/cs2"));
        for url in [
            "https://foo.faceit.com/tr",
            "https://www.faceit.com.fake.net/tr",
            "https://www.faceit.com/tr/login?lang=tr",
            "https://www.faceit.com/tr/checkout",
        ] {
            assert!(!filter_on_page(url));
        }
    }
    #[test]
    fn invalid_manifest() {
        assert!(extensions::manifest(Path::new("src")).is_err());
    }
}
