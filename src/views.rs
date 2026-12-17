use super::*;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2_19, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW,
    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
};
use windows::core::Interface;
use wry::WebViewExtWindows;

fn controls(win: &Window, root: &Path, tx: &SendTo, web: &WebView) -> Result<WebView> {
    let mut local = WebContext::new(Some(root.join("Controls")));
    let size = win.inner_size().to_logical::<f64>(win.scale_factor());
    let out = tx.clone();
    let initial = std::cell::Cell::new(true);
    // Use a separate profile even if the browser process is shared. Older runtimes
    // must never fall back to the profile that hosts third-party extensions.
    let env = web.environment();
    let builder = if env
        .cast::<webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Environment10>()
        .is_ok()
    {
        WebViewBuilder::new()
            .with_environment(env)
            .with_profile_name("RiftControls")
    } else {
        WebViewBuilder::new_with_web_context(&mut local)
    };
    let ui = builder
        .with_additional_browser_args("--no-first-run")
        .with_devtools(false)
        .with_default_context_menus(false)
        .with_background_color((19, 21, 27, 255))
        .with_bounds(rect(0., size.width, size.height))
        .with_navigation_handler(move |url| {
            #[cfg(feature = "qa")]
            if let Some(d) = qa::dir() {
                let _ = fs::write(d.join("nav.txt"), url.chars().take(40).collect::<String>());
            }
            url == "about:blank"
                || (url.starts_with("data:text/html;charset=utf-8;base64,")
                    && initial.replace(false))
        })
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .with_ipc_handler(move |req| {
            let _ = out.send_event(Msg::Command(req.body().clone()));
        })
        .with_visible(false)
        .with_html(crate::i18n::panel())
        .build_as_child(win)?;

    Ok(ui)
}
fn discovery(win: &Window, root: &Path, tx: &SendTo) -> Result<WebView> {
    let mut discovery = WebContext::new(Some(root.join("Discovery")));
    let out = tx.clone();
    let newwin = tx.clone();
    let shop = WebViewBuilder::new_with_web_context(&mut discovery)
        .with_additional_browser_args("--no-first-run")
        .with_background_color((22, 24, 30, 255))
        .with_default_context_menus(false)
        .with_visible(false)
        .with_focused(false)
        .with_navigation_handler(|url| Url::parse(&url).is_ok_and(|u| store::is_store(&u)))
        .with_new_window_req_handler(move |url, _| {
            if Url::parse(&url).is_ok_and(|u| store::is_store(&u)) {
                let _ = newwin.send_event(Msg::Command(format!("detail:{url}")));
            }
            NewWindowResponse::Deny
        })
        .with_on_page_load_handler(move |state, url| {
            let _ = out.send_event(Msg::Discovery(url, matches!(state, PageLoadEvent::Started)));
        })
        .build_as_child(win)?;

    Ok(shop)
}
fn popup(win: &Window, root: &Path, tx: &SendTo) -> Result<WebView> {
    let mut remote = WebContext::new(Some(root.join("Faceit")));
    let out = tx.clone();
    let menu = WebViewBuilder::new_with_web_context(&mut remote)
        .with_default_context_menus(false)
        .with_additional_browser_args("--no-first-run")
        .with_browser_extensions_enabled(true)
        .with_visible(false)
        .with_focused(false)
        .with_background_color((22, 24, 30, 255))
        .with_navigation_handler(|url| {
            url.starts_with("chrome-extension://") || url == "about:blank"
        })
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .with_on_page_load_handler(move |state, url| {
            if matches!(state, PageLoadEvent::Finished) {
                let _ = out.send_event(Msg::MenuLoaded(url));
            }
        })
        .build_as_child(win)?;

    Ok(menu)
}
#[derive(Default)]
pub struct Aux {
    pub ui: Option<WebView>,
    pub shop: Option<WebView>,
    pub menu: Option<WebView>,
    pub entry_until: Option<std::time::Instant>,
    minimized: bool,
    covered: bool,
    pending_gc: bool,
    game: bool,
}
pub struct Views<'a> {
    pub win: &'a Window,
    pub web: &'a WebView,
    pub bar: &'a bar::Bar,
    pub root: &'a Path,
    pub tx: &'a SendTo,
    pub aux: &'a mut Aux,
}
impl Views<'_> {
    pub fn reveal(&mut self, tab: Tab) {
        if self.aux.entry_until.take().is_some() && tab == Tab::Faceit && !self.hidden() {
            let _ = self.web.set_visible(true);
            if self.foreground() {
                let _ = self.web.focus();
            }
        }
    }
    pub fn ensure_panel(&mut self) -> Result<()> {
        if self.aux.ui.is_none() {
            self.aux.ui = Some(controls(self.win, self.root, self.tx, self.web)?);
        }
        Ok(())
    }
    pub fn open_shop(&mut self, url: &str) -> Result<()> {
        self.ensure_panel()?;
        if self.aux.shop.is_none() {
            self.aux.shop = Some(discovery(self.win, self.root, self.tx)?);
        }
        self.shop()?.load_url(url)?;
        Ok(())
    }
    pub fn shop(&self) -> Result<&WebView> {
        self.aux.shop.as_ref().context(crate::i18n::t("openStore"))
    }
    pub fn open_menu(&mut self, url: &str) -> Result<()> {
        let page = popup(self.win, self.root, self.tx)?;
        page.load_url(url)?;
        self.aux.menu = Some(page);
        Ok(())
    }
    pub fn content(&self, tab: Tab) -> &WebView {
        match tab {
            Tab::Shop => self.aux.shop.as_ref(),
            Tab::Menu => self.aux.menu.as_ref(),
            _ => None,
        }
        .unwrap_or(self.web)
    }
    pub fn event(&self, v: Value) {
        if let Some(ui) = &self.aux.ui {
            event(ui, v);
        }
    }
    // A child WebView may hold the keyboard focus even when the top window does not.
    pub fn foreground(&self) -> bool {
        use tao::platform::windows::WindowExtWindows;
        self.win.is_visible()
            && !self.win.is_minimized()
            && unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow() as isize
                    == self.win.hwnd()
            }
    }
    // Once per session. If the user is interacting with the page, defer until Rift leaves the foreground.
    pub fn reclaim(&mut self) {
        self.aux.pending_gc = self.aux.game && self.foreground();
        if !self.aux.game || self.aux.pending_gc {
            return;
        }
        let done = webview2_com::CallDevToolsProtocolMethodCompletedHandler::create(Box::new(
            |result, _| {
                #[cfg(feature = "qa")]
                if let Some(dir) = qa::dir() {
                    let _ = fs::write(dir.join("reclaim.txt"), format!("{result:?}"));
                }
                let _ = result;
                Ok(())
            },
        ));
        unsafe {
            let _ = self.web.webview().CallDevToolsProtocolMethod(
                windows::core::w!("HeapProfiler.collectGarbage"),
                windows::core::w!("{}"),
                &done,
            );
        }
    }
    pub fn page_ready(&self) {
        if self.aux.game {
            self.budget(!self.foreground());
        }
    }
    pub fn check_focus(&mut self) {
        if self.aux.game {
            self.budget(!self.foreground());
            if self.aux.pending_gc {
                self.reclaim();
            }
        }
    }
    fn budget(&self, on: bool) {
        let _=self.web.evaluate_script(&format!("if(location.origin==='https://www.faceit.com')window.dispatchEvent(new CustomEvent('rift-budget',{{detail:{on}}}));"));
    }
    pub fn game(&mut self, on: bool) {
        self.budget(on && !self.foreground());
        self.aux.game = on;
        if !on {
            self.aux.pending_gc = false;
        }
        self.bar.game(on);
        self.event(json!({"game":on}));
        self.memory();
    }
    fn memory(&self) {
        let target = if self.aux.minimized || self.aux.game {
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
        } else {
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
        };
        for view in [
            Some(self.web),
            self.aux.ui.as_ref(),
            self.aux.shop.as_ref(),
            self.aux.menu.as_ref(),
        ]
        .into_iter()
        .flatten()
        {
            unsafe {
                if let Ok(api) = view.webview().cast::<ICoreWebView2_19>() {
                    let result = api.SetMemoryUsageTargetLevel(target);
                    #[cfg(feature = "qa")]
                    if crate::bench::enabled() {
                        if let Some(folder) = qa::dir() {
                            let mut level = COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL;
                            let ok = result.is_ok()
                                && api.MemoryUsageTargetLevel(&mut level).is_ok()
                                && level == target;
                            let _ = fs::write(
                                folder.join("memory.txt"),
                                format!("target={} applied={ok}", target.0),
                            );
                        }
                    }
                    let _ = result;
                }
            }
        }
    }
    fn hidden(&self) -> bool {
        self.aux.minimized || self.aux.covered
    }
    fn visible_content(&mut self, tab: Tab) {
        let visible = !self.hidden();
        if !visible && self.aux.pending_gc {
            self.reclaim();
        }
        if let Some(ui) = &self.aux.ui {
            let _ = ui.set_visible(visible && tab != Tab::Faceit);
        }
        if tab != Tab::Desk {
            let _ = self
                .content(tab)
                .set_visible(visible && (tab != Tab::Faceit || self.aux.entry_until.is_none()));
        }
    }
    pub fn coverage(&mut self, tab: Tab, covered: bool) {
        let covered = covered && self.aux.game && !self.foreground();
        if self.aux.covered == covered {
            return;
        }
        self.aux.covered = covered;
        self.visible_content(tab);
        if !self.hidden() {
            self.layout(tab);
            if self.foreground() {
                if tab == Tab::Desk {
                    if let Some(ui) = &self.aux.ui {
                        let _ = ui.focus();
                    }
                } else {
                    let _ = self.content(tab).focus();
                }
            }
        }
    }
    pub fn layout(&mut self, tab: Tab) {
        let size = self
            .win
            .inner_size()
            .to_logical::<f64>(self.win.scale_factor());
        let minimized = self.win.is_minimized() || size.height <= BAR || size.width <= 0.;
        if self.aux.minimized != minimized {
            self.aux.minimized = minimized;
            self.visible_content(tab);
            self.memory();
        }
        if self.hidden() {
            return;
        }
        if tab == Tab::Faceit {
            self.bar.layout(self.win);
        } else if let Some(ui) = &self.aux.ui {
            let _ = ui.set_bounds(rect(
                0.,
                size.width,
                if tab == Tab::Desk { size.height } else { BAR },
            ));
        }
        if tab != Tab::Desk {
            let _ = self
                .content(tab)
                .set_bounds(rect(BAR, size.width, size.height - BAR));
        }
    }
    pub fn render(&self, tab: Tab, loaded: bool) {
        self.event(json!({"game":self.aux.game,"panel":tab==Tab::Desk,"shop":tab==Tab::Shop,"menu":tab==Tab::Menu,"host":if tab==Tab::Shop{store::HOST}else{crate::i18n::t("menuTitle")},"loading":false,"loaded":loaded}));
    }
    pub fn show(&mut self, tab: Tab, loaded: bool) {
        if tab != Tab::Shop {
            self.aux.shop = None;
        }
        if tab != Tab::Menu {
            self.aux.menu = None;
        }
        if tab == Tab::Faceit {
            self.aux.ui = None;
        } else {
            let _ = self.web.set_visible(false);
            if let Some(ui) = &self.aux.ui {
                let _ = ui.set_visible(!self.hidden());
            }
            self.render(tab, loaded);
        }
        self.layout(tab);
        if self.aux.game || self.aux.minimized {
            self.memory();
        }
        self.bar.visible(tab == Tab::Faceit);
        if self.hidden() {
            return;
        }
        if tab == Tab::Faceit && self.aux.entry_until.is_some() {
            return;
        }
        if tab != Tab::Desk {
            let _ = self.content(tab).set_visible(true);
        }
        #[cfg(feature = "qa")]
        if crate::qa::dir().is_some() {
            return;
        }
        if tab == Tab::Desk {
            if let Some(ui) = &self.aux.ui {
                let _ = ui.focus();
            }
        } else {
            let _ = self.content(tab).focus();
        }
    }
}
