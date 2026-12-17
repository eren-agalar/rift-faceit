//! Instrumentation for isolated QA builds only.
use super::*;
pub fn enabled() -> bool {
    qa::dir().is_some() && env::var_os("RIFT_TIMING").is_some()
}
pub fn mark(start: std::time::Instant, kind: &str) {
    if !enabled() {
        return;
    }
    use std::io::Write;
    let mut file = fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(qa::dir().unwrap().join("timing.txt"))
        .unwrap();
    writeln!(file, "{kind} {}", start.elapsed().as_millis()).unwrap();
}

fn after(q: &SendTo, ms: u64, cmd: &'static str) {
    let out = q.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(ms));
        let _ = out.send_event(Msg::Command(cmd.into()));
    });
}
fn probe(web: &WebView, tx: &SendTo, code: &str, cmd: &'static str) {
    let q = tx.clone();
    let _ = web.evaluate_script_with_callback(code, move |s| {
        let _ = q.send_event(Msg::Command(format!("{cmd}{s}")));
    });
}
pub fn handle(
    start: std::time::Instant,
    msg: &Msg,
    web: &WebView,
    tx: &SendTo,
    flow: &mut ControlFlow,
) {
    use std::sync::atomic::{AtomicBool, Ordering};
    static INIT: AtomicBool = AtomicBool::new(false);
    let nav = env::var_os("RIFT_NAV").is_some();
    match msg{
    Msg::Page(url,loading) if url.contains("faceit.com")=>{
        mark(start,if *loading{"navigating"}else{"loaded"});
        if !*loading&&!INIT.swap(true,Ordering::Relaxed){after(tx,4000,"qa-sample");}
    }
    Msg::Command(s) if s=="qa-sample"=>probe(web,tx,"[document.title,document.body.innerText.length,Array.from(document.querySelectorAll(\"video\")).map(v=>[v.paused,v.muted,v.autoplay,v.loop,v.controls,v.videoWidth,v.getAttribute(\"role\"),v.readyState,Math.round(v.currentTime*1000),v.hasAttribute(\"poster\"),document.hidden])]","qa-sampled "),
    Msg::Command(s) if s.starts_with("qa-sampled")=>{
        mark(start,s);
        if nav{after(tx,700,"qa-click");}
        else{after(tx,env::var("RIFT_HOLD_MS").ok().and_then(|s|s.parse().ok()).unwrap_or(3000),"qa-exit");}
    }
    Msg::Command(s) if s=="qa-click"=>{
        mark(start,"click");
        probe(web,tx,r#"(()=>{const a=Array.from(document.links).find(a=>a.origin===location.origin&&a.pathname==='/en/cs2');if(!a)return false; a.click();return true})()"#,"qa-fired ");
        after(tx,50,"qa-read-profile");
    }
    Msg::Command(s) if s=="qa-read-profile"=>probe(web,tx,r#"!!(location.pathname==='/en/cs2' && document.body?.innerText.length>250 && document.body.innerText.includes("CS2") && !document.querySelector('a[href="/en/ow"]')?.innerText.includes("Overwatch 2"))"#,"qa-profile "),
    Msg::Command(s) if s.starts_with("qa-profile ")=>{
        if s.ends_with("true"){mark(start,"profile");after(tx,1200,"qa-profile-detail");}
        else if start.elapsed().as_secs()<16 {after(tx,30,"qa-read-profile");}
        else{mark(start,"timeout-profile");after(tx,0,"qa-profile-detail");}
    }
    Msg::Command(s) if s=="qa-profile-detail"=>probe(web,tx,"[document.title,document.body?.innerText.length]","qa-details "),
    Msg::Command(s) if s.starts_with("qa-details ")=>{
        mark(start,s);
        mark(start,"home");
        let _=tx.send_event(Msg::Command("home".into()));
        after(tx,50,"qa-read-home");
    }
    Msg::Command(s) if s=="qa-read-home"=>probe(web,tx,r#"!!(location.pathname==='/en' && document.body?.innerText.length>500 && document.querySelector('a[href="/en/cs2"]'))"#,"qa-home "),
    Msg::Command(s) if s.starts_with("qa-home ")=>{
        if s.ends_with("true"){mark(start,"home-ready");after(tx,800,"qa-exit");}
        else if start.elapsed().as_secs()<28{after(tx,30,"qa-read-home");}
        else{mark(start,"timeout-home");after(tx,100,"qa-exit");}
    }
    Msg::Command(s) if s=="qa-exit"=>*flow=ControlFlow::Exit,
    _=>{}
}
}
