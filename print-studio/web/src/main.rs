mod api;
mod lyrics;
mod stage;
mod ui;

use gloo_timers::callback::{Interval, Timeout};
use ps_api::*;
use stage::{CropStage, DropZone, TextEditor};
use std::rc::Rc;
use ui::*;
use wasm_bindgen_futures::spawn_local;
use yew::prelude::*;

#[derive(Clone, Copy, PartialEq)]
enum Tab { Image, Text, File, Lyrics }

fn image_defaults() -> JobOptions { JobOptions { kind: Kind::Image, auto_trim: false, dither: Some(Dither::FloydSteinberg), ..Default::default() } }
fn text_defaults() -> JobOptions {
    JobOptions { kind: Kind::Text, text: "# Print Studio\nHello from the MO-5812 ✓\n---\nação, café, pão, açaí".into(), ..Default::default() }
}
fn file_defaults() -> JobOptions { JobOptions { kind: Kind::File, auto_trim: true, dither: Some(Dither::Threshold), ..Default::default() } }

fn upd<V: 'static>(o: &JobOptions, set: &Callback<JobOptions>, f: impl Fn(&mut JobOptions, V) + 'static) -> Callback<V> {
    let (o, set) = (o.clone(), set.clone());
    Callback::from(move |v| { let mut n = o.clone(); f(&mut n, v); set.emit(n); })
}

#[component]
fn App() -> Html {
    let tab = use_state(|| Tab::Image);
    let img_opts = use_state(image_defaults);
    let txt_opts = use_state(text_defaults);
    let file_opts = use_state(file_defaults);
    let lyr_opts = use_state(|| JobOptions { kind: Kind::Text, size: 30.0, align: Align::Center, line_spacing: 1.15, margin: 4, feed_lines: 0, ..Default::default() });
    let img_up = use_state(|| None::<UploadInfo>);
    let file_up = use_state(|| None::<UploadInfo>);
    let preview_all = use_state(|| None::<(u8, PreviewResponse)>);
    let preview_err = use_state(|| None::<String>);
    let loading = use_state(|| false);
    let uploading = use_state(|| false);
    let status = use_state(|| None::<PrinterStatus>);
    let info = use_state(|| None::<ServerInfo>);
    let settings = use_state(Settings::default);
    let jobs = use_state(Vec::<JobInfo>::new);
    let fonts = use_state(Vec::<String>::new);
    let toast = use_state(|| None::<(String, bool)>);
    let seq = use_mut_ref(|| 0u64);
    let tick = use_state(|| 0u32);

    let (opts, set_opts): (JobOptions, Callback<JobOptions>) = match *tab {
        Tab::Image => ((*img_opts).clone(), { let s = img_opts.clone(); Callback::from(move |o| s.set(o)) }),
        Tab::Text => ((*txt_opts).clone(), { let s = txt_opts.clone(); Callback::from(move |o| s.set(o)) }),
        Tab::File => ((*file_opts).clone(), { let s = file_opts.clone(); Callback::from(move |o| s.set(o)) }),
        Tab::Lyrics => ((*lyr_opts).clone(), { let s = lyr_opts.clone(); Callback::from(move |o| s.set(o)) }),
    };
    let preview: Option<PreviewResponse> = preview_all.as_ref().filter(|(k, _)| *k == *tab as u8).map(|(_, p)| p.clone());
    let upload: Option<UploadInfo> = match *tab { Tab::Image => (*img_up).clone(), Tab::File => (*file_up).clone(), Tab::Text | Tab::Lyrics => None };

    let notify = { let toast = toast.clone(); Callback::from(move |(m, err): (String, bool)| {
        toast.set(Some((m, err)));
        let toast = toast.clone();
        Timeout::new(if err { 6000 } else { 3500 }, move || toast.set(None)).forget();
    }) };

    // Initial load + polling.
    {
        let (status, info, settings, jobs, fonts, tick) = (status.clone(), info.clone(), settings.clone(), jobs.clone(), fonts.clone(), tick.clone());
        use_effect_with((), move |_| {
            { let (info, settings, status) = (info.clone(), settings.clone(), status.clone());
              spawn_local(async move { if let Ok(i) = api::get::<ServerInfo>("/api/info").await { settings.set(i.settings.clone()); info.set(Some(i)); }
                  if let Ok(s) = api::get::<PrinterStatus>("/api/status?refresh=1").await { status.set(Some(s)); } }); }
            { let fonts = fonts.clone(); spawn_local(async move { if let Ok(f) = api::get::<Vec<String>>("/api/fonts").await { fonts.set(f); } }); }
            { let jobs = jobs.clone(); spawn_local(async move { if let Ok(j) = api::get::<Vec<JobInfo>>("/api/jobs").await { jobs.set(j); } }); }
            let iv = Interval::new(3000, move || {
                let (status, jobs, tick) = (status.clone(), jobs.clone(), tick.clone());
                tick.set(tick.wrapping_add(1));
                spawn_local(async move {
                    if let Ok(s) = api::get::<PrinterStatus>("/api/status").await { status.set(Some(s)); }
                    if let Ok(j) = api::get::<Vec<JobInfo>>("/api/jobs").await { if *jobs != j { jobs.set(j); } }
                });
            });
            move || drop(iv)
        });
    }

    // Live preview, debounced; stale responses are dropped.
    {
        let (preview, preview_err, loading, seq) = (preview_all.clone(), preview_err.clone(), loading.clone(), seq.clone());
        let tkey = *tab as u8;
        let upload_id = upload.as_ref().map(|u| u.id.clone());
        let has_src = match *tab { Tab::Text | Tab::Lyrics => !opts.text.trim().is_empty(), _ => upload_id.is_some() };
        use_effect_with((*tab, opts.clone(), upload_id, settings.x_offset), move |(_, o, uid, _)| {
            let timeout = if has_src {
                let req = PreviewRequest { upload_id: uid.clone(), options: o.clone() };
                *seq.borrow_mut() += 1;
                let my = *seq.borrow();
                loading.set(true);
                Some(Timeout::new(200, move || spawn_local(async move {
                    let r = api::post::<_, PreviewResponse>("/api/preview", &req).await;
                    if *seq.borrow() != my { return; }
                    loading.set(false);
                    match r { Ok(p) => { preview.set(Some((tkey, p))); preview_err.set(None); } Err(e) => preview_err.set(Some(e)) }
                })))
            } else { preview.set(None); preview_err.set(None); loading.set(false); None };
            move || drop(timeout)
        });
    }

    let on_file = {
        let (tab, img_up, file_up, img_opts, file_opts, txt_opts, uploading, notify) = (tab.clone(), img_up.clone(), file_up.clone(), img_opts.clone(), file_opts.clone(), txt_opts.clone(), uploading.clone(), notify.clone());
        Callback::from(move |f: web_sys::File| {
            let (tab, img_up, file_up, img_opts, file_opts, txt_opts, uploading, notify) = (tab.clone(), img_up.clone(), file_up.clone(), img_opts.clone(), file_opts.clone(), txt_opts.clone(), uploading.clone(), notify.clone());
            uploading.set(true);
            spawn_local(async move {
                let r = api::upload(f).await;
                uploading.set(false);
                match r {
                    Err(e) => notify.emit((format!("Upload failed: {e}"), true)),
                    Ok(u) => match u.detected {
                        Detected::Text => {
                            let mut o = (*txt_opts).clone(); o.text = u.text.clone().unwrap_or_default(); txt_opts.set(o); tab.set(Tab::Text);
                            notify.emit((format!("{} opened in Text", u.name), false));
                        }
                        Detected::Photo if *tab != Tab::File => {
                            let mut o = image_defaults(); o.dither = u.suggested.dither; img_opts.set(o); img_up.set(Some(u)); tab.set(Tab::Image);
                        }
                        _ => {
                            let mut o = file_defaults(); o.dither = u.suggested.dither; o.auto_trim = u.suggested.auto_trim;
                            if u.detected == Detected::Photo { o.auto_trim = false; }
                            file_opts.set(o); file_up.set(Some(u)); tab.set(Tab::File);
                        }
                    },
                }
            });
        })
    };

    let do_print = {
        let (opts, upload, notify, jobs) = (opts.clone(), upload.clone(), notify.clone(), jobs.clone());
        Callback::from(move |_: MouseEvent| {
            let req = PreviewRequest { upload_id: upload.as_ref().map(|u| u.id.clone()), options: opts.clone() };
            let (notify, jobs) = (notify.clone(), jobs.clone());
            spawn_local(async move {
                match api::post::<_, JobInfo>("/api/print", &req).await {
                    Ok(j) => notify.emit((format!("Job #{} queued: {}", j.id, j.title), false)),
                    Err(e) => notify.emit((format!("Print failed: {e}"), true)),
                }
                if let Ok(j) = api::get::<Vec<JobInfo>>("/api/jobs").await { jobs.set(j); }
            });
        })
    };
    let refresh_status = { let status = status.clone(); Callback::from(move |_: MouseEvent| {
        let status = status.clone();
        spawn_local(async move { if let Ok(s) = api::get::<PrinterStatus>("/api/status?refresh=1").await { status.set(Some(s)); } });
    }) };
    let set_offset = { let (settings, notify) = (settings.clone(), notify.clone()); Callback::from(move |d: i32| {
        let mut s = (*settings).clone(); s.x_offset = (s.x_offset + d).clamp(-64, 64);
        let (settings, notify) = (settings.clone(), notify.clone());
        spawn_local(async move { match api::put::<_, Settings>("/api/settings", &s).await { Ok(s) => settings.set(s), Err(e) => notify.emit((e, true)) } });
    }) };
    let test_page = { let notify = notify.clone(); Callback::from(move |_: MouseEvent| {
        let notify = notify.clone();
        spawn_local(async move { match api::post_empty::<JobInfo>("/api/test-page").await { Ok(j) => notify.emit((format!("Test page queued (#{})", j.id), false)), Err(e) => notify.emit((e, true)) } });
    }) };
    let reprint = { let notify = notify.clone(); Callback::from(move |id: u64| {
        let notify = notify.clone();
        spawn_local(async move { match api::post_empty::<JobInfo>(&format!("/api/jobs/{id}/reprint")).await { Ok(j) => notify.emit((format!("Reprint queued (#{})", j.id), false)), Err(e) => notify.emit((e, true)) } });
    }) };

    let set_tab = |t: Tab| { let tab = tab.clone(); Callback::from(move |_: MouseEvent| tab.set(t)) };
    let can_print = preview.is_some() && preview_err.is_none() && !*loading;

    // ---------------- views ----------------
    let toolbar = {
        let st = (*status).clone();
        let (dot, label, sub) = match &st {
            None => ("unknown", "Connecting…".to_string(), String::new()),
            Some(s) => {
                let dot = match s.state { PrinterState::Ready => "ready", PrinterState::Printing => "printing", PrinterState::Offline => "offline", PrinterState::Unreachable => "down", PrinterState::Unknown => "unknown" };
                let label = match s.state { PrinterState::Ready => "Ready", PrinterState::Printing => "Printing", PrinterState::Offline => "Offline", PrinterState::Unreachable => "Unreachable", PrinterState::Unknown => "Not checked" };
                let sub = match s.state {
                    PrinterState::Ready | PrinterState::Printing => format!("{}{}", if s.connected { "linked" } else { "idle" }, s.last_connect_ms.map(|m| format!(" · {:.1} s", m as f32 / 1000.0)).unwrap_or_default()),
                    _ => s.detail.chars().take(48).collect(),
                };
                (dot, format!("MO-5812 · {label}"), sub)
            }
        };
        let host = info.as_ref().map(|i| if i.url.is_empty() { i.hostname.clone() } else { i.url.trim_start_matches("https://").to_string() }).unwrap_or_default();
        let queue = st.as_ref().map(|s| s.queue).unwrap_or(0);
        html! {
            <header class="toolbar">
                <div class="glass pill app-pill">
                    <span class="app-ic">{icon("printer")}</span>
                    <span class="app-t"><b>{"Print Studio"}</b><small>{host}</small></span>
                </div>
                <nav class="glass pill tabs">
                    <button class={classes!("tab", (*tab == Tab::Image).then_some("on"))} onclick={set_tab(Tab::Image)}>{icon("image")}{"Image"}</button>
                    <button class={classes!("tab", (*tab == Tab::Text).then_some("on"))} onclick={set_tab(Tab::Text)}>{icon("type")}{"Text"}</button>
                    <button class={classes!("tab", (*tab == Tab::File).then_some("on"))} onclick={set_tab(Tab::File)}>{icon("file")}{"File"}</button>
                    <button class={classes!("tab", (*tab == Tab::Lyrics).then_some("on"))} onclick={set_tab(Tab::Lyrics)}>{icon("music")}{"Lyrics"}</button>
                </nav>
                <div class="glass pill printer-pill">
                    <span class={classes!("dot", dot)} />
                    <span class="app-t"><b>{label}</b><small class="mono">{sub}</small></span>
                    { if queue > 0 { html!{ <span class="badge">{queue}</span> } } else { html!{} } }
                    <button class="ib" title="Check printer now" onclick={refresh_status}>{icon("refresh")}</button>
                </div>
            </header>
        }
    };

    let inspector = match *tab {
        Tab::Image => image_inspector(&opts, &set_opts, upload.as_ref(), on_file.clone()),
        Tab::Text => text_inspector(&opts, &set_opts, &fonts, preview.as_ref()),
        Tab::File => file_inspector(&opts, &set_opts, upload.as_ref(), on_file.clone()),
        Tab::Lyrics => lyrics_inspector(&opts, &set_opts, &fonts),
    };

    let stage = match (*tab, upload.clone()) {
        (Tab::Text, _) => html! { <TextEditor opts={opts.clone()} set={set_opts.clone()} /> },
        (Tab::Lyrics, _) => html! { <lyrics::LyricsStage opts={opts.clone()} set={set_opts.clone()} notify={notify.clone()} /> },
        (t, None) => html! {
            <DropZone on_file={on_file.clone()} accept={if t == Tab::Image { "image/*" } else { "" }}
                title={if t == Tab::Image { "Drop an image, or click to choose" } else { "Drop a file, or click to choose" }}
                hint={"PNG · JPEG · HEIC · WEBP · GIF · SVG · PDF · TXT · MD · raw ESC/POS .bin"}>
                <div class="cli mono">{icon("terminal")}{format!("curl -F file=@photo.jpg {}/api/print", info.as_ref().map(|i| if i.url.is_empty() { "http://127.0.0.1:PORT".to_string() } else { i.url.clone() }).unwrap_or_default())}</div>
            </DropZone>
        },
        (t, Some(u)) => {
            let on_crop = upd(&opts, &set_opts, |o, c: Option<Rect>| o.crop = c);
            let content = if t == Tab::File && opts.auto_trim && opts.crop.is_none() { u.content } else { None };
            let rot = |d: i32| upd(&opts, &set_opts, move |o, _: MouseEvent| { o.rotate = ((o.rotate as i32 + d).rem_euclid(360)) as u16; });
            let flip = upd(&opts, &set_opts, |o, _: MouseEvent| o.flip = !o.flip);
            let reset = upd(&opts, &set_opts, |o, _: MouseEvent| { o.crop = None; o.rotate = 0; o.flip = false; });
            let page = |d: i32| { let pages = u.pages; upd(&opts, &set_opts, move |o, _: MouseEvent| { o.page = ((o.page as i32 + d).clamp(1, pages as i32)) as u32; o.crop = None; }) };
            html! {
                <div class="stage-col">
                    <div class="stage-h"><h2>{u.name.clone()}</h2><span class="dim">{format!("{} · {} × {} px{}", u.format, u.width, u.height, if u.pages > 1 { format!(" · page {} of {}", opts.page.max(1), u.pages) } else { String::new() })}</span></div>
                    <div class="stage card">
                        <CropStage upload={u.clone()} crop={opts.crop} on_crop={on_crop} content={content} page={opts.page} />
                    </div>
                    <div class="glass pill tools">
                        { if u.pages > 1 { html!{ <>
                            <button class="ib" onclick={page(-1)}>{icon("chevl")}</button><span class="mono">{format!("{} / {}", opts.page.max(1), u.pages)}</span><button class="ib" onclick={page(1)}>{icon("chevr")}</button><span class="tool-sep" />
                        </> } } else { html!{} } }
                        <button class="ib" title="Rotate left" onclick={rot(-90)}>{icon("rotl")}</button>
                        <button class="ib" title="Rotate right" onclick={rot(90)}>{icon("rotr")}</button>
                        <button class={classes!("ib", opts.flip.then_some("on"))} title="Flip" onclick={flip}>{icon("flip")}</button>
                        <span class="tool-sep" />
                        <span class="mono dim">{format!("{}°", opts.rotate)}</span>
                        <button class="tool wide" onclick={reset}>{"Reset"}</button>
                    </div>
                </div>
            }
        }
    };

    let recent = html! {
        <div class="recent">
            <div class="row-between"><h3>{"Recent prints"}</h3><span class="dim">{format!("{} jobs", jobs.len())}</span></div>
            <div class="strip">
                { for jobs.iter().take(8).map(|j| {
                    let id = j.id; let rp = reprint.clone();
                    let st = match j.state { JobState::Queued => "queued", JobState::Printing => "printing", JobState::Done => "", JobState::Failed => "failed" };
                    html! {
                        <div class="thumb" title={j.error.clone().unwrap_or_else(|| j.title.clone())}>
                            <div class="thumb-img card"><img src={format!("/api/jobs/{id}/preview.png")} alt="" loading="lazy" />
                                { if st.is_empty() { html!{} } else { html!{ <span class={classes!("jtag", st)}>{st}</span> } } }
                                <button class="reprint" title="Print again" onclick={Callback::from(move |_| rp.emit(id))}>{icon("repeat")}</button>
                            </div>
                            <small>{j.title.chars().take(18).collect::<String>()}</small>
                        </div>
                    }
                }) }
            </div>
        </div>
    };

    let paper = {
        let p = preview.clone();
        let s = (*status).clone();
        html! {
            <section class="paper-col">
                <div class="stage-h"><h2>{"Paper"}</h2><span class="dim">{"58 mm roll · 1 dot = 1 px"}</span>{ if *loading { html!{ <span class="spin" /> } } else { html!{} } }</div>
                <div class="ruler">{ for (0..=48).map(|i| html!{ <i class={classes!(if i % 6 == 0 { "maj" } else { "" })} style={format!("left:{}px", 40 + i * 8)} /> }) }
                    <span style="left:38px">{"0"}</span><span style="left:226px">{"24"}</span><span style="left:398px">{"48 mm"}</span></div>
                <div class="paper">
                    <div class="sheet">
                        <div class="print-area" />
                        { match (&p, &*preview_err) {
                            (_, Some(e)) => html!{ <div class="paper-empty err">{e.clone()}</div> },
                            (Some(p), _) if p.height > 1 => html!{ <img class="print" src={p.png.clone()} width="384" height={p.height.to_string()} alt="preview" /> },
                            (Some(_), _) => html!{ <div class="paper-empty">{"Raw ESC/POS: no preview"}</div> },
                            (None, _) => html!{ <div class="paper-empty">{ if *uploading { "Uploading…" } else { "Preview appears here" } }</div> },
                        } }
                    </div>
                    <div class="torn" />
                </div>
                { if let Some(p) = &p { html!{ <>
                    <div class="stats">
                        <div><small>{"Size"}</small><b class="mono">{format!("{} × {}", p.width, p.height)}</b></div>
                        <div><small>{"Length"}</small><b class="mono">{format!("{:.1} mm", p.length_mm)}</b></div>
                        <div><small>{"Print time"}</small><b class="mono">{format!("≈ {:.1} s", p.est_ms as f32 / 1000.0)}</b></div>
                        <div><small>{"Data"}</small><b class="mono">{kb(p.bytes)}</b></div>
                    </div>
                    { for p.warnings.iter().map(|w| note("warn", w)) }
                </> } } else { html!{} } }
                <div class="calib card">
                    <span class="row">{icon("move")}<span>{"X offset"}</span><small class="dim">{"shift print right (+) or left (−)"}</small></span>
                    <span class="row">
                        <button class="ib" onclick={{ let s = set_offset.clone(); Callback::from(move |_| s.emit(-1)) }}>{icon("minus")}</button>
                        <b class="mono">{format!("{:+}", settings.x_offset)}</b>
                        <button class="ib" onclick={{ let s = set_offset.clone(); Callback::from(move |_| s.emit(1)) }}>{icon("plus")}</button>
                    </span>
                </div>
                <div class="printer-card card">
                    <div class="row-between"><b>{"Printer"}</b><button class="link" onclick={test_page}>{"Test page"}</button></div>
                    { if let Some(s) = s { html!{ <>
                        {kv("Status", format!("{:?} · {}", s.state, s.detail).to_lowercase())}
                        {kv("Link", s.transport.clone())}
                        {kv("Address", s.address.clone())}
                        {kv("Model", format!("{} fw {}", s.maker.clone().unwrap_or("?".into()), s.firmware.clone().unwrap_or("?".into())))}
                        {kv("Queue", format!("{} job(s)", s.queue))}
                    </> } } else { html!{} } }
                </div>
            </section>
        }
    };

    let printbar = {
        let copies = opts.copies;
        let set_c = |d: i32| upd(&opts, &set_opts, move |o, _: MouseEvent| o.copies = (o.copies as i32 + d).clamp(1, 20) as u8);
        let set_f = upd(&opts, &set_opts, |o, _: MouseEvent| o.feed_lines = match o.feed_lines { 0 => 1, 1 => 3, 3 => 5, _ => 0 });
        html! {
            <div class="glass printbar">
                <span class="row"><small class="dim">{"Copies"}</small><button class="ib" onclick={set_c(-1)}>{icon("minus")}</button><b class="mono">{copies}</b><button class="ib" onclick={set_c(1)}>{icon("plus")}</button></span>
                <span class="tool-sep" />
                <button class="tool wide" onclick={set_f} title="Blank lines after the print">{icon("down")}{format!("Feed {}", opts.feed_lines)}</button>
                <button class="print-btn" disabled={!can_print} onclick={do_print}>{icon("printer")}{"Print"}</button>
            </div>
        }
    };

    let _ = *tick;
    html! {
        <div class="app">
            <div class="wall"><i class="b1" /><i class="b2" /><i class="b3" /></div>
            {toolbar}
            <aside class="glass inspector">{inspector}</aside>
            <main class="center">{stage}{recent}</main>
            {paper}
            { if *tab == Tab::Lyrics { html!{} } else { printbar } }
            { if let Some((m, err)) = &*toast { html!{ <div class={classes!("toast", "glass", err.then_some("err"))}>{m.clone()}</div> } } else { html!{} } }
        </div>
    }
}

fn source_card(u: &UploadInfo, on_file: Callback<web_sys::File>) -> Html {
    let input = NodeRef::default();
    let pick = { let input = input.clone(); Callback::from(move |_| { if let Some(i) = input.cast::<web_sys::HtmlInputElement>() { i.click(); } }) };
    let onchange = Callback::from(move |e: Event| {
        let i: web_sys::HtmlInputElement = e.target_unchecked_into();
        if let Some(f) = i.files().and_then(|l| l.get(0)) { on_file.emit(f); }
    });
    html! {
        <div class="src-card">
            <img class="src-thumb" src={format!("/api/uploads/{}/source", u.id)} alt="" />
            <span class="app-t"><b>{u.name.clone()}</b><small class="mono">{format!("{} · {}×{} · {}", u.format, u.width, u.height, kb(u.bytes))}</small></span>
            <input type="file" ref={input} hidden=true {onchange} />
            <button class="chip" onclick={pick}>{"Replace"}</button>
        </div>
    }
}

fn adjust_section(o: &JobOptions, set: &Callback<JobOptions>) -> Html {
    let auto = upd(o, set, |o, _: MouseEvent| { o.brightness = 0.0; o.contrast = 0.0; o.gamma = 1.0; o.sharpen = 0.0; });
    section("Adjust", html!{ <button class="link" onclick={auto}>{"Reset"}</button> }, html! { <>
        {slider("Brightness", o.brightness, -100.0, 100.0, 1.0, format!("{:+.0}", o.brightness), upd(o, set, |o, v| o.brightness = v))}
        {slider("Contrast", o.contrast, -100.0, 100.0, 1.0, format!("{:+.0}", o.contrast), upd(o, set, |o, v| o.contrast = v))}
        {slider("Gamma", o.gamma, 0.3, 2.5, 0.05, format!("{:.2}", o.gamma), upd(o, set, |o, v| o.gamma = v))}
        {slider("Sharpen", o.sharpen, 0.0, 1.0, 0.05, format!("{:.2}", o.sharpen), upd(o, set, |o, v| o.sharpen = v))}
    </> })
}

fn dither_section(o: &JobOptions, set: &Callback<JobOptions>, items: &[(Option<Dither>, &str)]) -> Html {
    section("Dithering", html!{}, html! { <>
        {seg(items, &o.dither, upd(o, set, |o, v| o.dither = v))}
        { if o.dither == Some(Dither::Threshold) { slider("Threshold", o.threshold as f32, 40.0, 230.0, 1.0, o.threshold.to_string(), upd(o, set, |o, v: f32| o.threshold = v as u8)) } else { html!{} } }
        {toggle("Invert", "White on black", o.invert, upd(o, set, |o, v| o.invert = v))}
    </> })
}

fn image_inspector(o: &JobOptions, set: &Callback<JobOptions>, u: Option<&UploadInfo>, on_file: Callback<web_sys::File>) -> Html {
    let Some(u) = u else { return html! { <div class="empty-insp">{note("info", "Choose an image to start. It is fitted to the 384-dot line, and you can crop, adjust and pick a dithering mode.")}</div> } };
    let aspect = {
        let (o, set, u) = (o.clone(), set.clone(), u.clone());
        Callback::from(move |r: (u32, u32)| {
            let mut n = o.clone();
            if r == (0, 0) { n.crop = None; set.emit(n); return; }
            let (w, h) = (u.width, u.height);
            let (cw, ch) = if w * r.1 > h * r.0 { (h * r.0 / r.1, h) } else { (w, w * r.1 / r.0) };
            n.crop = Some(Rect { x: (w - cw) / 2, y: (h - ch) / 2, w: cw, h: ch });
            set.emit(n);
        })
    };
    let fit_dots = match o.fit { Fit::Width => 384, Fit::Original => u.width.min(384), Fit::Custom => o.width_dots.unwrap_or(384) };
    html! { <>
        {section("Source", html!{}, html!{ <> {source_card(u, on_file)} { for u.notes.iter().map(|n| note("info", n)) } </> })}
        {section("Crop", html!{}, html!{ <>
            {seg(&[((0, 0), "Full"), ((1, 1), "1:1"), ((4, 3), "4:3"), ((3, 2), "3:2"), ((3, 4), "3:4")], &if o.crop.is_none() { (0u32, 0u32) } else { (99, 99) }, aspect)}
            <div class="fields">
                { o.crop.map(|c| html!{ <> <span class="field"><small>{"X"}</small><b class="mono">{c.x}</b></span><span class="field"><small>{"Y"}</small><b class="mono">{c.y}</b></span>
                    <span class="field"><small>{"W"}</small><b class="mono">{c.w}</b></span><span class="field"><small>{"H"}</small><b class="mono">{c.h}</b></span> </> })
                    .unwrap_or_else(|| html!{ <span class="dim small">{"Drag the corners on the image to crop."}</span> }) }
            </div>
        </> })}
        {section("Size on paper", html!{}, html!{ <>
            {seg(&[(Fit::Width, "Fit width"), (Fit::Original, "Original"), (Fit::Custom, "Custom")], &o.fit, upd(o, set, |o, v| o.fit = v))}
            { if o.fit == Fit::Custom { slider("Width", fit_dots as f32, 32.0, 384.0, 8.0, format!("{} dots · {:.0} mm", fit_dots, fit_dots as f32 / 8.0), upd(o, set, |o, v: f32| o.width_dots = Some(v as u32))) }
              else { html!{ <div class="fields"><span class="field"><small>{"Width"}</small><b class="mono">{format!("{:.0} mm", fit_dots as f32 / 8.0)}</b></span></div> } } }
        </> })}
        {adjust_section(o, set)}
        {dither_section(o, set, &[(Some(Dither::FloydSteinberg), "Floyd–S."), (Some(Dither::Atkinson), "Atkinson"), (Some(Dither::Threshold), "Threshold"), (Some(Dither::Ordered), "Halftone")])}
    </> }
}

fn text_inspector(o: &JobOptions, set: &Callback<JobOptions>, fonts: &[String], p: Option<&PreviewResponse>) -> Html {
    let font_in = upd(o, set, |o, e: Event| o.font = e.target_unchecked_into::<web_sys::HtmlInputElement>().value());
    let rendered = o.text_mode == TextMode::Rendered;
    let enc_bad: String = o.text.chars().filter(|c| !is_cp1252(*c)).collect();
    html! { <>
        {section("Mode", html!{}, html!{ <>
            {seg(&[(TextMode::Rendered, "Rendered"), (TextMode::PrinterFont, "Printer font")], &o.text_mode, upd(o, set, |o, v| o.text_mode = v))}
            {note("info", if rendered { "Drawn as an image: any font and size, exactly as previewed." } else { "Sent as text in the printer's own font: fastest, 32 columns (16 when size ≥ 40)." })}
        </> })}
        {section("Font", html!{}, html!{ <>
            { if rendered { html!{ <>
                <input class="input" list="fonts" value={o.font.clone()} onchange={font_in} placeholder="sans-serif" />
                <datalist id="fonts">{ for fonts.iter().map(|f| html!{ <option value={f.clone()} /> }) }</datalist>
            </> } } else { html!{} } }
            {slider("Size", o.size, 12.0, 120.0, 1.0, format!("{:.0} dots · {:.1} mm", o.size, o.size / 8.0), upd(o, set, |o, v| o.size = v))}
            {seg(&[(Align::Left, "Left"), (Align::Center, "Center"), (Align::Right, "Right")], &o.align, upd(o, set, |o, v| o.align = v))}
            {toggle("Bold", "", o.bold, upd(o, set, |o, v| o.bold = v))}
        </> })}
        { if rendered { section("Layout", html!{}, html!{ <>
            {slider("Line spacing", o.line_spacing, 0.9, 2.5, 0.05, format!("{:.2}", o.line_spacing), upd(o, set, |o, v| o.line_spacing = v))}
            {slider("Side margin", o.margin as f32, 0.0, 64.0, 1.0, format!("{} dots", o.margin), upd(o, set, |o, v: f32| o.margin = v as u32))}
        </> }) } else { html!{} } }
        {section("Encoding", html!{}, html!{
            if enc_bad.is_empty() { {note("ok", &format!("All {} characters fit CP1252, so Printer font mode works too.", o.text.chars().count()))} }
            else { {note(if rendered { "info" } else { "warn" }, &format!("Not in CP1252: {} — fine in Rendered mode, printed as '?' in Printer font.", enc_bad.chars().take(12).collect::<String>()))} }
        })}
        { if let Some(p) = p { html!{ <div class="dim small">{format!("{} × {} dots", p.width, p.height)}</div> } } else { html!{} } }
    </> }
}

fn lyrics_inspector(o: &JobOptions, set: &Callback<JobOptions>, fonts: &[String]) -> Html {
    let font_in = upd(o, set, |o, e: Event| o.font = e.target_unchecked_into::<web_sys::HtmlInputElement>().value());
    html! { <>
        {section("Lyrics", html!{}, note("info", "Search a song (or drop an .lrc/.srt), start it anywhere, press Start. The service prints each line on time — your phone can sleep."))}
        {section("Text", html!{}, html!{ <>
            {seg(&[(TextMode::Rendered, "Rendered"), (TextMode::PrinterFont, "Printer font")], &o.text_mode, upd(o, set, |o, v| o.text_mode = v))}
            { if o.text_mode == TextMode::Rendered { html!{ <>
                <input class="input" list="fonts" value={o.font.clone()} onchange={font_in} placeholder="sans-serif" />
                <datalist id="fonts">{ for fonts.iter().map(|f| html!{ <option value={f.clone()} /> }) }</datalist>
            </> } } else { html!{} } }
            {slider("Size", o.size, 14.0, 80.0, 1.0, format!("{:.0} dots · {:.1} mm", o.size, o.size / 8.0), upd(o, set, |o, v| o.size = v))}
            {seg(&[(Align::Left, "Left"), (Align::Center, "Center"), (Align::Right, "Right")], &o.align, upd(o, set, |o, v| o.align = v))}
            {toggle("Bold", "", o.bold, upd(o, set, |o, v| o.bold = v))}
        </> })}
    </> }
}

fn is_cp1252(c: char) -> bool {
    c == '\n' || (c as u32) < 0x80 || ((c as u32) >= 0xA0 && (c as u32) <= 0xFF) || "€‚ƒ„…†‡ˆ‰Š‹ŒŽ‘’“”•–—˜™š›œžŸ".contains(c)
}

fn file_inspector(o: &JobOptions, set: &Callback<JobOptions>, u: Option<&UploadInfo>, on_file: Callback<web_sys::File>) -> Html {
    let Some(u) = u else { return html! { <div class="empty-insp">{note("info", "Drop a PDF, image or text file. The format is detected and the content is fitted to the 48 mm printable width.")}</div> } };
    let scale = u.content.map(|c| if o.auto_trim && o.crop.is_none() { c.w } else { u.width }).unwrap_or(u.width).max(1);
    let fit_val = (o.auto_trim, o.rotate == 90 || o.rotate == 270);
    html! { <>
        {section("File", html!{}, html!{ <>
            {source_card(u, on_file)}
            <div class="kvs card">
                {kv("Detected", format!("{:?}", u.detected).to_lowercase())}
                {kv("Format", format!("{} · {} page{}", u.format, u.pages, if u.pages == 1 { "" } else { "s" }))}
                {kv("Source", format!("{} × {} px", u.width, u.height))}
                { if let Some(c) = u.content { kv("Content", format!("{} × {} px", c.w, c.h)) } else { html!{} } }
                {kv("Scale to paper", format!("{:.0} %", 384.0 / scale as f32 * 100.0))}
            </div>
            { for u.notes.iter().map(|n| note("info", n)) }
        </> })}
        {section("Fit", html!{}, html!{ <>
            {seg(&[((true, false), "Content"), ((false, false), "Full page"), ((true, true), "Rotate 90°")], &fit_val,
                 upd(o, set, |o, (trim, rot): (bool, bool)| { o.auto_trim = trim; o.rotate = if rot { 90 } else { 0 }; o.crop = None; }))}
            {toggle("Boost small text", "Thickens strokes under 8 dots", o.boost, upd(o, set, |o, v| o.boost = v))}
        </> })}
        {dither_section(o, set, &[(Some(Dither::Threshold), "Threshold"), (Some(Dither::FloydSteinberg), "Dither"), (None, "Auto")])}
        {adjust_section(o, set)}
    </> }
}

fn main() {
    let _ = Rc::new(());
    yew::Renderer::<App>::new().render();
}
