//! Small controls shared by the inspectors.
use yew::prelude::*;

pub fn icon(name: &str) -> Html {
    // Minimal inline icon set (lucide-style strokes).
    let d = match name {
        "printer" => "M6 9V3h12v6M6 18H4a2 2 0 0 1-2-2v-5a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2v5a2 2 0 0 1-2 2h-2M6 14h12v8H6z",
        "image" => "M3 5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2zM8.5 10a1.5 1.5 0 1 0 0-3 1.5 1.5 0 0 0 0 3zM21 15l-5-5L5 21",
        "type" => "M4 7V4h16v3M9 20h6M12 4v16",
        "file" => "M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8zM14 2v6h6M12 18v-6M9 15l3-3 3 3",
        "refresh" => "M21 12a9 9 0 1 1-3-6.7L21 8M21 3v5h-5",
        "rotl" => "M3 12a9 9 0 1 0 3-6.7L3 8M3 3v5h5",
        "rotr" => "M21 12a9 9 0 1 1-3-6.7L21 8M21 3v5h-5",
        "flip" => "M12 3v18M16 7l4 5-4 5M8 7l-4 5 4 5",
        "minus" => "M5 12h14",
        "plus" => "M12 5v14M5 12h14",
        "down" => "M12 5v14M5 12l7 7 7-7",
        "upload" => "M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4M17 8l-5-5-5 5M12 3v12",
        "sparkles" => "M12 3l1.9 5.1L19 10l-5.1 1.9L12 17l-1.9-5.1L5 10l5.1-1.9z",
        "check" => "M20 6L9 17l-5-5",
        "alert" => "M10.3 3.9L1.8 18a2 2 0 0 0 1.7 3h17a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0zM12 9v4M12 17h.01",
        "chevl" => "M15 18l-6-6 6-6",
        "chevr" => "M9 18l6-6-6-6",
        "move" => "M18 8l4 4-4 4M6 8l-4 4 4 4M2 12h20",
        "terminal" => "M4 17l6-6-6-6M12 19h8",
        "repeat" => "M17 1l4 4-4 4M3 11V9a4 4 0 0 1 4-4h14M7 23l-4-4 4-4M21 13v2a4 4 0 0 1-4 4H3",
        "scan" => "M3 7V5a2 2 0 0 1 2-2h2M17 3h2a2 2 0 0 1 2 2v2M21 17v2a2 2 0 0 1-2 2h-2M7 21H5a2 2 0 0 1-2-2v-2",
        "music" => "M9 18V5l12-2v13M9 18a3 3 0 1 1-6 0 3 3 0 0 1 6 0zM21 16a3 3 0 1 1-6 0 3 3 0 0 1 6 0z",
        "search" => "M11 19a8 8 0 1 0 0-16 8 8 0 0 0 0 16zM21 21l-4.3-4.3",
        "play" => "M6 4l14 8-14 8z",
        "stop" => "M6 6h12v12H6z",
        _ => "M12 12h.01",
    };
    html! { <svg class="ic" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d={d.to_string()} /></svg> }
}

pub fn section(title: &str, right: Html, body: Html) -> Html {
    html! {
        <section class="sec">
            <div class="sec-h"><span class="lab">{title}</span>{right}</div>
            {body}
        </section>
    }
}

pub fn seg<T: PartialEq + Clone + 'static>(items: &[(T, &str)], cur: &T, on: Callback<T>) -> Html {
    html! {
        <div class="seg">
            { for items.iter().map(|(v, label)| {
                let on = on.clone(); let v2 = v.clone();
                html! { <button class={classes!("seg-i", (v == cur).then_some("on"))} onclick={Callback::from(move |_| on.emit(v2.clone()))}>{*label}</button> }
            }) }
        </div>
    }
}

pub fn slider(label: &str, value: f32, min: f32, max: f32, step: f32, shown: String, on: Callback<f32>) -> Html {
    let oninput = Callback::from(move |e: InputEvent| {
        let v: f32 = e.target_unchecked_into::<web_sys::HtmlInputElement>().value().parse().unwrap_or(0.0);
        on.emit(v);
    });
    let pct = ((value - min) / (max - min) * 100.0).clamp(0.0, 100.0);
    html! {
        <label class="slider">
            <div class="row-between"><span>{label}</span><span class="mono dim">{shown}</span></div>
            <input type="range" min={min.to_string()} max={max.to_string()} step={step.to_string()} value={value.to_string()}
                   style={format!("--p:{pct}%")} {oninput} />
        </label>
    }
}

pub fn toggle(label: &str, hint: &str, on: bool, cb: Callback<bool>) -> Html {
    html! {
        <button class="toggle-row" onclick={Callback::from(move |_| cb.emit(!on))}>
            <span class="toggle-l"><span>{label}</span>{ if hint.is_empty() { html!{} } else { html!{ <small>{hint}</small> } } }</span>
            <span class={classes!("switch", on.then_some("on"))}><span class="knob" /></span>
        </button>
    }
}

pub fn note(kind: &str, text: &str) -> Html {
    let ic = match kind { "ok" => "check", "warn" => "alert", _ => "sparkles" };
    html! { <div class={classes!("note", kind.to_string())}>{icon(ic)}<span>{text}</span></div> }
}

pub fn kv(k: &str, v: String) -> Html {
    html! { <div class="kv"><span>{k}</span><span class="mono">{v}</span></div> }
}

pub fn kb(bytes: u64) -> String {
    if bytes >= 1_048_576 { format!("{:.1} MB", bytes as f64 / 1_048_576.0) } else { format!("{:.0} KB", (bytes as f64 / 1024.0).max(1.0)) }
}
