//! Centre column: image crop stage, text editor, file page view.
use crate::ui::*;
use ps_api::*;
use std::cell::RefCell;
use std::rc::Rc;
use yew::prelude::*;

#[derive(Clone, Copy, PartialEq)]
enum Mode { Move, TL, TR, BL, BR }
struct Drag { mode: Mode, x0: f64, y0: f64, start: Rect, scale: f64 }

#[derive(Properties, PartialEq)]
pub struct CropProps {
    pub upload: UploadInfo,
    pub crop: Option<Rect>,
    pub on_crop: Callback<Option<Rect>>,
    /// Show this rectangle as a dashed "content" outline (files).
    #[prop_or_default]
    pub content: Option<Rect>,
    #[prop_or_default]
    pub page: u32,
}

/// Source image with a draggable crop box. Coordinates are in source pixels.
#[component]
pub fn CropStage(p: &CropProps) -> Html {
    let (w, h) = (p.upload.width.max(1), p.upload.height.max(1));
    let full = Rect { x: 0, y: 0, w, h };
    let local = use_state(|| p.crop.unwrap_or(full));
    {
        let local = local.clone();
        use_effect_with((p.crop, p.upload.id.clone()), move |(c, _)| { local.set(c.unwrap_or(full)); });
    }
    let drag: Rc<RefCell<Option<Drag>>> = use_mut_ref(|| None);
    let wrap = use_node_ref();
    let start = |mode: Mode| {
        let (drag, wrap, local) = (drag.clone(), wrap.clone(), local.clone());
        Callback::from(move |e: PointerEvent| {
            e.stop_propagation(); e.prevent_default();
            let el = wrap.cast::<web_sys::Element>().unwrap();
            let r = el.get_bounding_client_rect();
            let _ = el.set_pointer_capture(e.pointer_id());
            *drag.borrow_mut() = Some(Drag { mode, x0: e.client_x() as f64, y0: e.client_y() as f64, start: *local, scale: w as f64 / r.width() });
        })
    };
    let onmove = {
        let (drag, local) = (drag.clone(), local.clone());
        Callback::from(move |e: PointerEvent| {
            let d = drag.borrow();
            let Some(d) = d.as_ref() else { return };
            let dx = ((e.client_x() as f64 - d.x0) * d.scale) as i64;
            let dy = ((e.client_y() as f64 - d.y0) * d.scale) as i64;
            let s = d.start;
            let (mut x0, mut y0, mut x1, mut y1) = (s.x as i64, s.y as i64, (s.x + s.w) as i64, (s.y + s.h) as i64);
            let min = (w.min(h) as i64 / 20).max(8);
            match d.mode {
                Mode::Move => { let (cw, ch) = (x1 - x0, y1 - y0); x0 = (x0 + dx).clamp(0, w as i64 - cw); y0 = (y0 + dy).clamp(0, h as i64 - ch); x1 = x0 + cw; y1 = y0 + ch; }
                Mode::TL => { x0 = (x0 + dx).clamp(0, x1 - min); y0 = (y0 + dy).clamp(0, y1 - min); }
                Mode::TR => { x1 = (x1 + dx).clamp(x0 + min, w as i64); y0 = (y0 + dy).clamp(0, y1 - min); }
                Mode::BL => { x0 = (x0 + dx).clamp(0, x1 - min); y1 = (y1 + dy).clamp(y0 + min, h as i64); }
                Mode::BR => { x1 = (x1 + dx).clamp(x0 + min, w as i64); y1 = (y1 + dy).clamp(y0 + min, h as i64); }
            }
            local.set(Rect { x: x0 as u32, y: y0 as u32, w: (x1 - x0) as u32, h: (y1 - y0) as u32 });
        })
    };
    let onup = {
        let (drag, local, on) = (drag.clone(), local.clone(), p.on_crop.clone());
        Callback::from(move |_: PointerEvent| {
            if drag.borrow_mut().take().is_some() {
                let r = *local;
                on.emit(if r == full { None } else { Some(r) });
            }
        })
    };
    let c = *local;
    let pct = |v: u32, of: u32| v as f64 / of as f64 * 100.0;
    let style = format!("left:{}%;top:{}%;width:{}%;height:{}%", pct(c.x, w), pct(c.y, h), pct(c.w, w), pct(c.h, h));
    let src = format!("/api/uploads/{}/source?page={}", p.upload.id, p.page.max(1));
    html! {
        <div class="crop-wrap" ref={wrap.clone()} onpointermove={onmove} onpointerup={onup.clone()} onpointercancel={onup}>
            <img src={src} draggable="false" alt="" />
            { if let Some(ct) = p.content { html! {
                <div class="content-box" style={format!("left:{}%;top:{}%;width:{}%;height:{}%", pct(ct.x, w), pct(ct.y, h), pct(ct.w, w), pct(ct.h, h))}>
                    <span class="content-tag">{icon("scan")}{"content · auto-trim"}</span>
                </div> } } else { html!{} } }
            <div class="crop-box" style={style} onpointerdown={start(Mode::Move)}>
                <i class="third v1" /><i class="third v2" /><i class="third h1" /><i class="third h2" />
                <span class="h tl" onpointerdown={start(Mode::TL)} /><span class="h tr" onpointerdown={start(Mode::TR)} />
                <span class="h bl" onpointerdown={start(Mode::BL)} /><span class="h br" onpointerdown={start(Mode::BR)} />
                <span class="crop-tag mono">{format!("{} × {} px", c.w, c.h)}</span>
            </div>
        </div>
    }
}

#[derive(Properties, PartialEq)]
pub struct DropProps {
    pub on_file: Callback<web_sys::File>,
    pub title: AttrValue,
    pub hint: AttrValue,
    #[prop_or_default]
    pub accept: AttrValue,
    #[prop_or_default]
    pub children: Html,
}

#[component]
pub fn DropZone(p: &DropProps) -> Html {
    let over = use_state(|| false);
    let input = use_node_ref();
    let pick = { let input = input.clone(); Callback::from(move |_| { if let Some(i) = input.cast::<web_sys::HtmlInputElement>() { i.click(); } }) };
    let onchange = { let on = p.on_file.clone(); Callback::from(move |e: Event| {
        let i: web_sys::HtmlInputElement = e.target_unchecked_into();
        if let Some(f) = i.files().and_then(|l| l.get(0)) { on.emit(f); }
        i.set_value("");
    }) };
    let ondragover = { let over = over.clone(); Callback::from(move |e: DragEvent| { e.prevent_default(); over.set(true); }) };
    let ondragleave = { let over = over.clone(); Callback::from(move |_: DragEvent| over.set(false)) };
    let ondrop = { let (over, on) = (over.clone(), p.on_file.clone()); Callback::from(move |e: DragEvent| {
        e.prevent_default(); over.set(false);
        if let Some(f) = e.data_transfer().and_then(|d| d.files()).and_then(|l| l.get(0)) { on.emit(f); }
    }) };
    html! {
        <div class={classes!("drop", (*over).then_some("over"))} onclick={pick} {ondragover} {ondragleave} {ondrop}>
            <input type="file" ref={input} accept={p.accept.clone()} {onchange} hidden=true />
            <div class="drop-t">{icon("upload")}<span>{p.title.clone()}</span></div>
            <div class="drop-h">{p.hint.clone()}</div>
            {p.children.clone()}
        </div>
    }
}

#[derive(Properties, PartialEq)]
pub struct EditorProps { pub opts: JobOptions, pub set: Callback<JobOptions> }

#[component]
pub fn TextEditor(p: &EditorProps) -> Html {
    let area = use_node_ref();
    let oninput = { let (o, set) = (p.opts.clone(), p.set.clone()); Callback::from(move |e: InputEvent| {
        let t: web_sys::HtmlTextAreaElement = e.target_unchecked_into();
        let mut n = o.clone(); n.text = t.value(); set.emit(n);
    }) };
    let insert = |snippet: &'static str, at_line_start: bool| {
        let (o, set, area) = (p.opts.clone(), p.set.clone(), area.clone());
        Callback::from(move |_: MouseEvent| {
            let ta = area.cast::<web_sys::HtmlTextAreaElement>();
            let pos = ta.as_ref().and_then(|t| t.selection_start().ok().flatten()).map(|v| v as usize).unwrap_or(o.text.len());
            let chars: Vec<char> = o.text.chars().collect();
            let pos = pos.min(chars.len());
            let mut before: String = chars[..pos].iter().collect();
            let after: String = chars[pos..].iter().collect();
            if at_line_start && !before.is_empty() && !before.ends_with('\n') { before.push('\n'); }
            let snip = if snippet == "DATE" { date_line() } else { snippet.to_string() };
            let mut n = o.clone(); n.text = format!("{before}{snip}{after}"); set.emit(n);
        })
    };
    let template = |text: &'static str, size: f32, align: Align| {
        let (o, set) = (p.opts.clone(), p.set.clone());
        Callback::from(move |_: MouseEvent| { let mut n = o.clone(); n.text = text.replace("DATE", &date_line()); n.size = size; n.align = align; set.emit(n); })
    };
    let chars = p.opts.text.chars().count();
    let lines = p.opts.text.lines().count();
    html! {
        <div class="editor-col">
            <div class="editor card">
                <textarea ref={area.clone()} value={p.opts.text.clone()} {oninput} spellcheck="false"
                    placeholder="Type here…  # Heading   ## Subheading   --- rule   *italic line*" />
                <div class="editor-foot mono">{format!("{chars} chars · {lines} lines · wraps at 384 dots")}</div>
            </div>
            <div class="glass pill tools">
                <button class="tool" title="Heading" onclick={insert("# ", true)}>{"H1"}</button>
                <button class="tool" title="Subheading" onclick={insert("## ", true)}>{"H2"}</button>
                <button class="tool" title="Checkbox" onclick={insert("[ ] ", true)}>{"☐"}</button>
                <button class="tool" title="Divider" onclick={insert("---\n", true)}>{"—"}</button>
                <button class="tool" title="Italic line" onclick={insert("*italic*", true)}><i>{"I"}</i></button>
                <span class="tool-sep" />
                <button class="tool wide" title="Insert date" onclick={insert("DATE", true)}>{"Date"}</button>
            </div>
            <div class="templates">
                <div class="row-between"><h3>{"Templates"}</h3></div>
                <div class="tpl-grid">
                    <button class="tpl card" onclick={template("# Checklist\nDATE\n\n[ ] \n[ ] \n[ ] ", 26.0, Align::Left)}><b>{"Checklist"}</b><small>{"Title, date, boxes"}</small></button>
                    <button class="tpl card" onclick={template("# LABEL", 64.0, Align::Center)}><b>{"Label"}</b><small>{"One big centered line"}</small></button>
                    <button class="tpl card" onclick={template("## Note\nDATE\n---\n", 30.0, Align::Left)}><b>{"Sticky note"}</b><small>{"Heading + rule"}</small></button>
                    <button class="tpl card" onclick={template("## Receipt\nDATE\n---\nItem              1,00\nItem              2,50\n---\n## Total 3,50", 24.0, Align::Left)}><b>{"Receipt"}</b><small>{"Items + total"}</small></button>
                </div>
            </div>
        </div>
    }
}

fn date_line() -> String {
    let d = js_sys::Date::new_0();
    let days = ["dom", "seg", "ter", "qua", "qui", "sex", "sáb"];
    let months = ["jan", "fev", "mar", "abr", "mai", "jun", "jul", "ago", "set", "out", "nov", "dez"];
    format!("{}, {:02} {} · {:02}:{:02}\n", days[d.get_day() as usize], d.get_date(), months[d.get_month() as usize], d.get_hours(), d.get_minutes())
}
