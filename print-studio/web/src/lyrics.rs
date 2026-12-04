//! Lyrics tab: search synced lyrics (lrclib.net via the server) or open an .srt/.lrc, then let the
//! server print each line on time while the song plays. Playback runs on the server, so a sleeping
//! phone or a closed tab does not stop it.
use crate::api;
use crate::stage::DropZone;
use crate::ui::*;
use gloo_timers::callback::Interval;
use ps_api::lyrics::{fmt, parse, parse_lrc, parse_time, Cue};
use ps_api::*;
use wasm_bindgen_futures::spawn_local;
use yew::prelude::*;

#[derive(Properties, PartialEq)]
pub struct LyricsProps {
    pub opts: JobOptions,
    pub set: Callback<JobOptions>,
    pub notify: Callback<(String, bool)>,
}

#[derive(Clone, PartialEq)]
struct Song { title: String, cues: Vec<Cue> }

fn dur(s: Option<f64>) -> String { s.map(|d| fmt((d * 1000.0) as i64)[..5].to_string()).unwrap_or_else(|| "--:--".into()) }

#[component]
pub fn LyricsStage(p: &LyricsProps) -> Html {
    let query = use_state(String::new);
    let results = use_state(|| None::<Vec<LyricHit>>);
    let searching = use_state(|| false);
    let song = use_state(|| None::<Song>);
    let picked = use_state(|| None::<usize>);
    let status = use_state(|| None::<LyricsStatus>);
    let start_at = use_state(|| "0:00".to_string());
    let lead = use_state(|| 250u64);
    let print_title = use_state(|| true);

    // Poll the server's playback; adopt a song that is already playing (e.g. started on another device).
    {
        let (status, song) = (status.clone(), song.clone());
        use_effect_with((), move |_| {
            let tick = move || {
                let (status, song) = (status.clone(), song.clone());
                spawn_local(async move {
                    let full = song.is_none();
                    if let Ok(s) = api::get::<LyricsStatus>(if full { "/api/lyrics/status?full=1" } else { "/api/lyrics/status" }).await {
                        if let (true, Some(lines)) = (s.state == LyricsState::Playing, s.lines.clone()) {
                            song.set(Some(Song { title: s.title.clone(), cues: lines }));
                        }
                        status.set(Some(s));
                    }
                });
            };
            tick();
            let iv = Interval::new(400, tick);
            move || drop(iv)
        });
    }
    let playing = status.as_ref().is_some_and(|s| s.state == LyricsState::Playing);
    let cur = status.as_ref().filter(|s| s.state != LyricsState::Idle).and_then(|s| s.index);

    // Keep the current line centred inside the lyrics list (without scrolling the page).
    use_effect_with(cur, |_| {
        let doc = web_sys::window().and_then(|w| w.document());
        if let Some(doc) = doc {
            use wasm_bindgen::JsCast;
            let list = doc.query_selector(".lyr-lines").ok().flatten().and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok());
            let line = doc.get_element_by_id("lyr-cur").and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok());
            if let (Some(list), Some(line)) = (list, line) {
                list.set_scroll_top(line.offset_top() - list.client_height() / 2 + line.client_height() / 2);
            }
        }
    });

    let choose = {
        let (song, set, opts) = (song.clone(), p.set.clone(), p.opts.clone());
        Callback::from(move |s: Song| {
            // The paper preview shows the title and the first lines in the chosen style.
            let mut o = opts.clone();
            let mut lines = s.title.lines();
            o.text = format!("## ♪ {} ♪\n{}\n{}", lines.next().unwrap_or(""), lines.collect::<Vec<_>>().join("\n"),
                s.cues.iter().take(3).map(|c| c.text.clone()).collect::<Vec<_>>().join("\n"));
            set.emit(o);
            song.set(Some(s));
        })
    };

    let do_search = {
        let (query, results, searching, notify) = (query.clone(), results.clone(), searching.clone(), p.notify.clone());
        Callback::from(move |e: SubmitEvent| {
            e.prevent_default();
            let q = (*query).trim().to_string();
            if q.is_empty() { return; }
            let (results, searching, notify) = (results.clone(), searching.clone(), notify.clone());
            searching.set(true);
            spawn_local(async move {
                let url = format!("/api/lyrics/search?q={}", String::from(js_sys::encode_uri_component(&q)));
                match api::get::<Vec<LyricHit>>(&url).await {
                    Ok(r) => results.set(Some(r)),
                    Err(e) => notify.emit((format!("Search failed: {e}"), true)),
                }
                searching.set(false);
            });
        })
    };

    let on_file = {
        let (choose, notify) = (choose.clone(), p.notify.clone());
        Callback::from(move |f: web_sys::File| {
            let (choose, notify) = (choose.clone(), notify.clone());
            spawn_local(async move {
                let name = f.name();
                let text = wasm_bindgen_futures::JsFuture::from(f.text()).await.ok().and_then(|v| v.as_string()).unwrap_or_default();
                let cues = parse(&name, &text);
                if cues.is_empty() { notify.emit((format!("{name}: no timed lines (expected .srt or .lrc)"), true)); return; }
                let title = name.rsplit_once('.').map(|(a, _)| a.to_string()).unwrap_or(name);
                choose.emit(Song { title, cues });
            });
        })
    };

    let start = {
        let (song, start_at, lead, print_title, opts, notify, status) = (song.clone(), start_at.clone(), lead.clone(), print_title.clone(), p.opts.clone(), p.notify.clone(), status.clone());
        Callback::from(move |_: MouseEvent| {
            let Some(s) = (*song).clone() else { return };
            let start_ms = parse_time(&start_at).unwrap_or(0);
            let req = LyricsPlayRequest { title: s.title, cues: s.cues, start_ms, lead_ms: *lead, print_title: *print_title && start_ms == 0,
                options: JobOptions { text: String::new(), ..opts.clone() } };
            let (notify, status) = (notify.clone(), status.clone());
            spawn_local(async move {
                match api::post::<_, LyricsStatus>("/api/lyrics/play", &req).await { Ok(s) => status.set(Some(s)), Err(e) => notify.emit((format!("Could not start: {e}"), true)) }
            });
        })
    };
    let nudge = |d: i64| {
        let status = status.clone();
        Callback::from(move |_: MouseEvent| {
            let status = status.clone();
            spawn_local(async move { if let Ok(s) = api::post::<_, LyricsStatus>("/api/lyrics/nudge", &Nudge { delta_ms: d }).await { status.set(Some(s)); } });
        })
    };
    let stop = {
        let status = status.clone();
        Callback::from(move |_: MouseEvent| {
            let status = status.clone();
            spawn_local(async move { if let Ok(s) = api::post_empty::<LyricsStatus>("/api/lyrics/stop").await { status.set(Some(s)); } });
        })
    };

    let search_box = html! {
        <form class="search glass pill" onsubmit={do_search}>
            {icon("search")}
            <input value={(*query).clone()} placeholder="Search a song — artist and title"
                oninput={{ let q = query.clone(); Callback::from(move |e: InputEvent| q.set(e.target_unchecked_into::<web_sys::HtmlInputElement>().value())) }} />
            <button class="chip" type="submit" disabled={*searching}>{ if *searching { "Searching…" } else { "Search" } }</button>
        </form>
    };

    let results_view = match &*results {
        None => html! {},
        Some(r) if r.is_empty() => html! { <div class="dim small">{"No songs with synced lyrics. Try other words, or drop an .lrc/.srt file."}</div> },
        Some(r) => html! {
            <div class="hits">
                { for r.iter().enumerate().map(|(i, h)| {
                    let (choose, h2, picked2) = (choose.clone(), h.clone(), picked.clone());
                    let sel = *picked == Some(i) && song.is_some();
                    let onclick = Callback::from(move |_| { picked2.set(Some(i)); choose.emit(Song { title: format!("{}\n{}", h2.track, h2.artist), cues: parse_lrc(&h2.lrc) }) });
                    html! {
                        <button class={classes!("hit", "card", sel.then_some("on"))} {onclick}>
                            <span class="app-t"><b>{h.track.clone()}</b><small>{format!("{}{}", h.artist, h.album.as_ref().map(|a| format!(" · {a}")).unwrap_or_default())}</small></span>
                            <span class="mono dim">{dur(h.duration_s)}</span>
                        </button>
                    }
                }) }
            </div>
        },
    };

    let player = match &*song {
        None => html! {
            <DropZone on_file={on_file.clone()} accept=".lrc,.srt,.txt" title="…or drop your own .lrc / .srt" hint="Lines print on time while you play the song anywhere (Spotify, a record…)" />
        },
        Some(s) => {
            let st = (*status).clone();
            let mut tl = s.title.lines();
            let (t1, t2) = (tl.next().unwrap_or("").to_string(), tl.collect::<Vec<_>>().join(" · "));
            let pos = st.as_ref().filter(|x| x.state != LyricsState::Idle).map(|x| x.position_ms).unwrap_or(0);
            let off = st.as_ref().map(|x| x.offset_ms).unwrap_or(0);
            let state_txt = match st.as_ref().map(|x| x.state) { Some(LyricsState::Playing) => "playing", Some(LyricsState::Finished) => "finished", Some(LyricsState::Stopped) => "stopped", _ => "ready" };
            html! {
                <div class="player card">
                    <div class="player-h">
                        <span class="app-t"><b>{t1}</b><small>{t2}</small></span>
                        <span class="row"><span class={classes!("jtag-s", state_txt)}>{state_txt}</span><b class="mono clock">{fmt(pos)}</b></span>
                    </div>
                    <div class="player-ctl">
                        { if playing { html! { <>
                            <button class="tool wide" onclick={nudge(-500)} title="Lines come earlier">{"−0.5 s"}</button>
                            <span class="mono dim">{format!("{:+.1} s", off as f32 / 1000.0)}</span>
                            <button class="tool wide" onclick={nudge(500)} title="Lines come later">{"+0.5 s"}</button>
                            <button class="stop-btn" onclick={stop}>{icon("stop")}{"Stop"}</button>
                        </> } } else { html! { <>
                            <label class="row small">{"Song is at"}
                                <input class="input mono at" value={(*start_at).clone()}
                                    oninput={{ let s = start_at.clone(); Callback::from(move |e: InputEvent| s.set(e.target_unchecked_into::<web_sys::HtmlInputElement>().value())) }} />
                            </label>
                            <button class="play-btn" onclick={start}>{icon("play")}{"Start"}</button>
                        </> } } }
                    </div>
                    { if !playing { html!{ <div class="dim small">{"Start the song, then press Start (at 0:00) — or type where it already is."}</div> } } else { html!{} } }
                    <div class="lyr-lines">
                        { for s.cues.iter().enumerate().map(|(i, c)| {
                            let cls = match cur { Some(k) if k == i => "cur", Some(k) if i < k => "past", _ => "" };
                            html! { <div class={classes!("lyr", cls)} id={if cls == "cur" { "lyr-cur" } else { "" }}><span class="mono t">{fmt(c.at_ms)}</span><span>{c.text.clone()}</span></div> }
                        }) }
                    </div>
                </div>
            }
        }
    };

    let side = html! {
        <div class="lyr-opts">
            {toggle("Print title first", "Song name above the lyrics", *print_title, { let s = print_title.clone(); Callback::from(move |v| s.set(v)) })}
            {slider("Print lead", *lead as f32, 0.0, 1500.0, 50.0, format!("{} ms early", *lead), { let s = lead.clone(); Callback::from(move |v: f32| s.set(v as u64)) })}
        </div>
    };

    html! {
        <div class="stage-col lyrics">
            <div class="stage-h"><h2>{"Lyrics"}</h2><span class="dim">{"synced lyrics from lrclib.net · printed on time"}</span></div>
            { if song.is_none() { search_box } else { html!{} } }
            { if song.is_none() { results_view } else { html!{} } }
            {player}
            {side}
            { if song.is_some() && !playing { html!{ <button class="link" onclick={{ let s = song.clone(); Callback::from(move |_| s.set(None)) }}>{"← choose another song or file"}</button> } } else { html!{} } }
        </div>
    }
}
