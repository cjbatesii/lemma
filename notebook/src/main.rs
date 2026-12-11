//! Lemma notebook: input and output cells over the Lemma kernel.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod doc;
mod graphic;
mod highlight;
mod typeset;
mod link;
mod web;

use doc::{Cell, CellState, OutItem, OutKind};
use eframe::egui::{self, Align, Color32, FontId, Id, Key, KeyboardShortcut, Layout, Modifiers, RichText, ViewportCommand};
use lemma_kernel::Output;
use link::{Link, Response};
use std::collections::VecDeque;
use std::path::PathBuf;

const LABEL_W: f32 = 78.0;
const CODE_SIZE: f32 = 15.0;
/// Outputs longer than this are cut in the window (the saved file keeps them whole).
const MAX_SHOWN: usize = 40_000;

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Lemma")
        .with_inner_size([980.0, 760.0])
        .with_min_inner_size([480.0, 320.0]);
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!("../../assets/lemma.png")) {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    let file = std::env::args().nth(1).map(PathBuf::from);
    eframe::run_native("Lemma", options, Box::new(move |cc| Ok(Box::new(App::new(cc, file)))))
}

/// The web version: the same notebook, drawn on a canvas in the page.
#[cfg(target_arch = "wasm32")]
fn main() {
    use wasm_bindgen::JsCast;
    wasm_bindgen_futures::spawn_local(async {
        let doc = web_sys::window().and_then(|w| w.document()).expect("no document");
        let canvas = doc
            .get_element_by_id("lemma_canvas")
            .and_then(|c| c.dyn_into::<web_sys::HtmlCanvasElement>().ok())
            .expect("no canvas");
        let started = eframe::WebRunner::new()
            .start(canvas, eframe::WebOptions::default(), Box::new(|cc| Ok(Box::new(App::new(cc, None)))))
            .await;
        if let Some(loading) = doc.get_element_by_id("loading") {
            match started {
                Ok(()) => loading.remove(),
                Err(e) => loading.set_inner_html(&format!("<p>Lemma could not start in this browser: {:?}</p>", e)),
            }
        }
    });
}

#[derive(Clone, Copy, PartialEq)]
enum Pending {
    New,
    Open,
    Close,
    Example(usize),
}

enum Act {
    Eval(usize, bool),
    EvalAll,
    InsertBelow(usize),
    InsertAbove(usize),
    Delete(usize),
    MoveUp(usize),
    MoveDown(usize),
    Abort,
    ClearOutputs,
    Restart,
    New,
    Open,
    Save,
    SaveAs,
    Quit,
    /// web version: open a bundled example, upload a data file, download a file
    Example(usize),
    Upload,
    DownloadFile(String),
}

struct App {
    cells: Vec<Cell>,
    next_id: u64,
    link: Link,
    queue: VecDeque<u64>,
    running: Option<u64>,
    focus_req: Option<u64>,
    active: Option<u64>,
    path: Option<PathBuf>,
    dirty: bool,
    title: String,
    error: Option<String>,
    pending: Option<Pending>,
    allow_close: bool,
    about: bool,
    gfx: graphic::Graphics,
    next_gid: u64,
    tset: typeset::Typeset,
    /// show results as typeset math (otherwise as text)
    typeset_on: bool,
    /// web version: a notebook and a data file the person uploaded
    nb_inbox: web::Inbox,
    data_inbox: web::Inbox,
    /// Manipulate redraws on their way: request id -> (cell id, output index)
    previews: std::collections::HashMap<u64, (u64, usize)>,
    next_preview: u64,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, file: Option<PathBuf>) -> App {
        let ctx = cc.egui_ctx.clone();
        typeset::install_fonts(&ctx);
        ctx.all_styles_mut(|s| {
            s.text_styles.insert(egui::TextStyle::Body, FontId::proportional(14.5));
            s.text_styles.insert(egui::TextStyle::Button, FontId::proportional(14.0));
            s.text_styles.insert(egui::TextStyle::Monospace, FontId::monospace(CODE_SIZE));
            s.spacing.item_spacing = egui::vec2(8.0, 4.0);
        });
        let mut app = App {
            cells: Vec::new(),
            next_id: 0,
            link: Link::start(ctx),
            queue: VecDeque::new(),
            running: None,
            focus_req: None,
            active: None,
            path: None,
            dirty: false,
            title: String::new(),
            error: None,
            pending: None,
            allow_close: false,
            about: false,
            gfx: graphic::Graphics::default(),
            next_gid: 0,
            tset: typeset::Typeset::default(),
            typeset_on: true,
            nb_inbox: Default::default(),
            data_inbox: Default::default(),
            previews: Default::default(),
            next_preview: 0,
        };
        let first = app.new_cell(String::new());
        app.focus_req = Some(first.id);
        app.cells.push(first);
        if let Some(p) = file {
            app.load_path(p);
        }
        // the web version opens on a notebook in its address (a Try it link
        // in the manual), or else on the worked data analysis
        #[cfg(target_arch = "wasm32")]
        match web::notebook_from_address() {
            Some(text) => app.load_text("example.lnb", &text),
            None => {
                let (name, _, text) = web::EXAMPLES[0];
                app.load_text(name, text);
            }
        }
        app
    }

    fn new_cell(&mut self, input: String) -> Cell {
        self.next_id += 1;
        Cell { id: self.next_id, input, label: String::new(), outputs: Vec::new(), state: CellState::Idle }
    }

    /// Give every graphics output an id for the drawing cache.
    fn assign_gids(&mut self) {
        for c in &mut self.cells {
            for o in &mut c.outputs {
                if o.gid == 0 {
                    self.next_gid += 1;
                    o.gid = self.next_gid;
                }
            }
        }
    }

    fn index_of(&self, id: u64) -> Option<usize> {
        self.cells.iter().position(|c| c.id == id)
    }

    fn active_index(&self) -> usize {
        self.active.and_then(|id| self.index_of(id)).unwrap_or(self.cells.len().saturating_sub(1))
    }

    // ---------------------------------------------------------------
    // Kernel
    // ---------------------------------------------------------------

    fn poll_kernel(&mut self) {
        self.link.step();
        while let Ok(r) = self.link.rx.try_recv() {
            match r {
                Response::Out(id, o) => {
                    if let Some(i) = self.index_of(id) {
                        let item = match o {
                            Output::Print(t) => OutItem::new(OutKind::Print, String::new(), t),
                            Output::Message(t) => OutItem::new(OutKind::Message, String::new(), t),
                            Output::Result { line, text, graphics, boxes, manipulate } => {
                                let mut o = OutItem::new(OutKind::Result, format!("Out[{}]=", line), text);
                                o.graphics = graphics;
                                o.boxes = boxes;
                                if let Some(m) = manipulate {
                                    o.manip_values = m.initial();
                                    o.manip = Some(m);
                                }
                                o
                            }
                        };
                        self.cells[i].outputs.push(item);
                        self.dirty = true;
                        self.assign_gids();
                    }
                }
                Response::Preview(req, out) => {
                    let found = self.previews.remove(&req);
                    if let Some((cell, k)) = found {
                        if let Some(i) = self.index_of(cell) {
                            if let Some(o) = self.cells[i].outputs.get_mut(k) {
                                o.manip_busy = false;
                                if let Some(Output::Result { text, graphics, boxes, .. }) = out {
                                    o.text = text;
                                    o.graphics = graphics;
                                    o.boxes = boxes;
                                    // a new id, so the cached drawing is not reused
                                    self.next_gid += 1;
                                    o.gid = self.next_gid;
                                }
                                if o.manip_again {
                                    o.manip_again = false;
                                    self.redraw_manip(cell, k);
                                }
                            }
                        }
                    }
                }
                Response::Done(id, first, last) => {
                    if let Some(i) = self.index_of(id) {
                        let c = &mut self.cells[i];
                        c.state = CellState::Idle;
                        c.label = if last >= first { format!("In[{}]:=", last) } else { String::new() };
                    }
                    if self.running == Some(id) {
                        self.running = None;
                    }
                    self.pump();
                }
            }
        }
    }

    /// Ask the kernel to redraw a Manipulate with its controls' current values;
    /// while one redraw is out, further moves just mark it to go again.
    fn redraw_manip(&mut self, cell: u64, k: usize) {
        let Some(i) = self.index_of(cell) else { return };
        let Some(o) = self.cells[i].outputs.get_mut(k) else { return };
        let Some(m) = &o.manip else { return };
        if o.manip_busy {
            o.manip_again = true;
            return;
        }
        let src = m.source(&o.manip_values);
        o.manip_busy = true;
        self.next_preview += 1;
        self.previews.insert(self.next_preview, (cell, k));
        self.link.preview(self.next_preview, src);
    }

    /// Send the next queued cell to the kernel if it is idle.
    fn pump(&mut self) {
        if self.running.is_some() {
            return;
        }
        while let Some(id) = self.queue.pop_front() {
            if let Some(i) = self.index_of(id) {
                self.cells[i].state = CellState::Running;
                self.running = Some(id);
                let dir = self.path.as_ref().and_then(|p| p.parent()).map(|d| d.to_path_buf());
                self.link.eval(id, self.cells[i].input.clone(), dir);
                return;
            }
        }
    }

    fn queue_eval(&mut self, i: usize) {
        let c = &mut self.cells[i];
        if c.input.trim().is_empty() || c.state != CellState::Idle {
            return;
        }
        c.outputs.clear();
        c.state = CellState::Queued;
        c.label = "In[*]:=".into();
        self.queue.push_back(c.id);
        self.dirty = true;
        self.pump();
    }

    fn abort(&mut self) {
        self.link.interrupt();
        for id in self.queue.drain(..) {
            if let Some(i) = self.cells.iter().position(|c| c.id == id) {
                self.cells[i].state = CellState::Idle;
                self.cells[i].label.clear();
            }
        }
    }

    fn restart(&mut self, ctx: &egui::Context) {
        // the old kernel thread finishes (or aborts) on its own and is dropped
        self.abort();
        self.link = Link::start(ctx.clone());
        self.running = None;
        for c in &mut self.cells {
            c.state = CellState::Idle;
        }
    }

    // ---------------------------------------------------------------
    // Files
    // ---------------------------------------------------------------

    fn name(&self) -> String {
        self.path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "Untitled".into())
    }

    fn load_path(&mut self, p: PathBuf) {
        let mut next = self.next_id;
        match doc::load(&p, &mut next) {
            Ok(mut cells) => {
                self.next_id = next;
                if cells.is_empty() {
                    cells.push(self.new_cell(String::new()));
                }
                self.focus_req = Some(cells[0].id);
                self.cells = cells;
                self.path = Some(p);
                self.dirty = false;
                self.assign_gids();
            }
            Err(e) => self.error = Some(format!("Could not open {}:\n{}", p.display(), e)),
        }
    }

    /// Open a notebook from its contents (the web version's examples and uploads).
    fn load_text(&mut self, name: &str, text: &str) {
        let mut next = self.next_id;
        match doc::parse(text, &mut next) {
            Ok(mut cells) => {
                self.next_id = next;
                if cells.is_empty() {
                    cells.push(self.new_cell(String::new()));
                }
                self.focus_req = Some(cells[0].id);
                self.cells = cells;
                self.path = Some(PathBuf::from(name));
                self.dirty = false;
                self.assign_gids();
            }
            Err(e) => self.error = Some(format!("Could not open {}:\n{}", name, e)),
        }
    }

    /// The web version saves by downloading the notebook.
    #[cfg(target_arch = "wasm32")]
    fn save(&mut self, _as_new: bool) -> bool {
        let name = format!("{}.lnb", self.name().trim_end_matches(".lnb"));
        match web::download(&name, doc::to_json(&self.cells).as_bytes(), "application/json") {
            Ok(()) => {
                self.path = Some(PathBuf::from(&name));
                self.dirty = false;
                true
            }
            Err(e) => {
                self.error = Some(format!("Could not download {}:\n{}", name, e));
                false
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn save(&mut self, as_new: bool) -> bool {
        let path = if as_new || self.path.is_none() {
            let mut d = rfd::FileDialog::new()
                .add_filter("Lemma notebook", &["lnb"])
                .set_file_name(format!("{}.lnb", self.name().trim_end_matches(".lnb")));
            if let Some(dir) = self.path.as_ref().and_then(|p| p.parent()) {
                d = d.set_directory(dir);
            }
            match d.save_file() {
                Some(mut p) => {
                    if p.extension().is_none() {
                        p.set_extension("lnb");
                    }
                    p
                }
                None => return false,
            }
        } else {
            self.path.clone().unwrap()
        };
        match doc::save(&path, &self.cells) {
            Ok(()) => {
                self.path = Some(path);
                self.dirty = false;
                true
            }
            Err(e) => {
                self.error = Some(format!("Could not save {}:\n{}", path.display(), e));
                false
            }
        }
    }

    fn do_pending(&mut self, p: Pending, ctx: &egui::Context) {
        match p {
            Pending::New => {
                let c = self.new_cell(String::new());
                self.focus_req = Some(c.id);
                self.cells = vec![c];
                self.path = None;
                self.dirty = false;
            }
            Pending::Open => {
                #[cfg(not(target_arch = "wasm32"))]
                if let Some(p) = rfd::FileDialog::new().add_filter("Lemma notebook", &["lnb"]).pick_file() {
                    self.load_path(p);
                }
                #[cfg(target_arch = "wasm32")]
                web::pick_file(self.nb_inbox.clone(), ctx.clone(), "Lemma notebook", &["lnb"]);
            }
            Pending::Close => {
                self.allow_close = true;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            Pending::Example(i) => {
                let (name, _, text) = web::EXAMPLES[i];
                self.load_text(name, text);
            }
        }
    }

    /// Ask about unsaved changes before New, Open or Close.
    fn request(&mut self, p: Pending, ctx: &egui::Context) {
        if self.dirty {
            self.pending = Some(p);
        } else {
            self.do_pending(p, ctx);
        }
    }

    // ---------------------------------------------------------------
    // Actions
    // ---------------------------------------------------------------

    fn apply(&mut self, a: Act, ctx: &egui::Context) {
        match a {
            Act::Eval(i, advance) => {
                if i >= self.cells.len() {
                    return;
                }
                self.queue_eval(i);
                if advance {
                    if i + 1 == self.cells.len() {
                        let c = self.new_cell(String::new());
                        self.cells.push(c);
                    }
                    self.focus_req = Some(self.cells[i + 1].id);
                }
            }
            Act::EvalAll => {
                for i in 0..self.cells.len() {
                    self.queue_eval(i);
                }
            }
            Act::InsertBelow(i) | Act::InsertAbove(i) => {
                let c = self.new_cell(String::new());
                let id = c.id;
                let at = if matches!(a, Act::InsertBelow(_)) { (i + 1).min(self.cells.len()) } else { i };
                self.cells.insert(at, c);
                self.focus_req = Some(id);
                self.dirty = true;
            }
            Act::Delete(i) => {
                if i < self.cells.len() && self.cells[i].state == CellState::Idle {
                    self.cells.remove(i);
                    if self.cells.is_empty() {
                        let c = self.new_cell(String::new());
                        self.cells.push(c);
                    }
                    let j = i.min(self.cells.len() - 1);
                    self.focus_req = Some(self.cells[j].id);
                    self.dirty = true;
                }
            }
            Act::MoveUp(i) => {
                if i > 0 && i < self.cells.len() {
                    self.cells.swap(i, i - 1);
                    self.focus_req = Some(self.cells[i - 1].id);
                    self.dirty = true;
                }
            }
            Act::MoveDown(i) => {
                if i + 1 < self.cells.len() {
                    self.cells.swap(i, i + 1);
                    self.focus_req = Some(self.cells[i + 1].id);
                    self.dirty = true;
                }
            }
            Act::Abort => self.abort(),
            Act::ClearOutputs => {
                for c in &mut self.cells {
                    if c.state == CellState::Idle {
                        c.outputs.clear();
                        c.label.clear();
                    }
                }
                self.dirty = true;
            }
            Act::Restart => self.restart(ctx),
            Act::New => self.request(Pending::New, ctx),
            Act::Open => self.request(Pending::Open, ctx),
            Act::Save => {
                self.save(false);
            }
            Act::SaveAs => {
                self.save(true);
            }
            Act::Quit => ctx.send_viewport_cmd(ViewportCommand::Close),
            Act::Example(i) => {
                if !self.dirty {
                    let (name, _, text) = web::EXAMPLES[i];
                    self.load_text(name, text);
                } else {
                    self.pending = Some(Pending::Example(i));
                }
            }
            Act::Upload => {
                #[cfg(target_arch = "wasm32")]
                web::pick_file(self.data_inbox.clone(), ctx.clone(), "Data or code file", &["csv", "tsv", "txt", "dat", "xlsx", "xls", "ods", "wl", "m"]);
            }
            Act::DownloadFile(_name) => {
                #[cfg(target_arch = "wasm32")]
                if let Some(bytes) = lemma_kernel::vfs::get(&_name) {
                    let base = _name.rsplit('/').next().unwrap_or(&_name).to_string();
                    if let Err(e) = web::download(&base, &bytes, "application/octet-stream") {
                        self.error = Some(e);
                    }
                }
            }
        }
    }

    fn shortcuts(&mut self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        let i = self.active_index();
        let has_cell = self.active.is_some();
        ctx.input_mut(|inp| {
            let sc = |m: Modifiers, k: Key| KeyboardShortcut::new(m, k);
            if inp.consume_shortcut(&sc(Modifiers::SHIFT, Key::Enter)) && has_cell {
                acts.push(Act::Eval(i, true));
            }
            if inp.consume_shortcut(&sc(Modifiers::COMMAND, Key::Enter)) && has_cell {
                acts.push(Act::Eval(i, false));
            }
            if inp.consume_shortcut(&sc(Modifiers::ALT, Key::Enter)) {
                acts.push(Act::InsertBelow(i));
            }
            if inp.consume_shortcut(&sc(Modifiers::ALT, Key::Period)) {
                // the key press also arrives as typed text; drop it so no "." lands in a cell
                inp.events.retain(|e| !matches!(e, egui::Event::Text(t) if t == "."));
                acts.push(Act::Abort);
            }
            if inp.consume_shortcut(&sc(Modifiers::COMMAND | Modifiers::SHIFT, Key::D)) {
                acts.push(Act::Delete(i));
            }
            if inp.consume_shortcut(&sc(Modifiers::COMMAND | Modifiers::SHIFT, Key::S)) {
                acts.push(Act::SaveAs);
            }
            if inp.consume_shortcut(&sc(Modifiers::COMMAND, Key::S)) {
                acts.push(Act::Save);
            }
            if inp.consume_shortcut(&sc(Modifiers::COMMAND, Key::O)) {
                acts.push(Act::Open);
            }
            if inp.consume_shortcut(&sc(Modifiers::COMMAND, Key::N)) {
                acts.push(Act::New);
            }
            if inp.consume_shortcut(&sc(Modifiers::ALT, Key::ArrowUp)) {
                acts.push(Act::MoveUp(i));
            }
            if inp.consume_shortcut(&sc(Modifiers::ALT, Key::ArrowDown)) {
                acts.push(Act::MoveDown(i));
            }
        });
    }

    fn menu(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let i = self.active_index();
        let item = |ui: &mut egui::Ui, label: &str, keys: &str| ui.add(egui::Button::new(label).shortcut_text(keys)).clicked();
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("File", |ui| {
                let web = cfg!(target_arch = "wasm32");
                if item(ui, "New", "Ctrl+N") {
                    acts.push(Act::New);
                }
                if item(ui, if web { "Open from Your Computer..." } else { "Open..." }, "Ctrl+O") {
                    acts.push(Act::Open);
                }
                if web {
                    ui.menu_button("Open Example", |ui| {
                        for (i, (_, title, _)) in web::EXAMPLES.iter().enumerate() {
                            if ui.button(*title).clicked() {
                                acts.push(Act::Example(i));
                            }
                        }
                    });
                    if item(ui, "Download Notebook", "Ctrl+S") {
                        acts.push(Act::Save);
                    }
                    ui.separator();
                    if ui.button("Upload Data File...").clicked() {
                        acts.push(Act::Upload);
                    }
                    let files = lemma_kernel::vfs::names();
                    ui.add_enabled_ui(!files.is_empty(), |ui| {
                        ui.menu_button("Download File", |ui| {
                            for f in files {
                                if ui.button(&f).clicked() {
                                    acts.push(Act::DownloadFile(f));
                                }
                            }
                        });
                    });
                } else {
                    if item(ui, "Save", "Ctrl+S") {
                        acts.push(Act::Save);
                    }
                    if item(ui, "Save As...", "Ctrl+Shift+S") {
                        acts.push(Act::SaveAs);
                    }
                    ui.separator();
                    if ui.button("Exit").clicked() {
                        acts.push(Act::Quit);
                    }
                }
            });
            ui.menu_button("Cell", |ui| {
                if item(ui, "Insert Cell Below", "Alt+Enter") {
                    acts.push(Act::InsertBelow(i));
                }
                if ui.button("Insert Cell Above").clicked() {
                    acts.push(Act::InsertAbove(i));
                }
                if item(ui, "Delete Cell", "Ctrl+Shift+D") {
                    acts.push(Act::Delete(i));
                }
                ui.separator();
                if item(ui, "Move Cell Up", "Alt+Up") {
                    acts.push(Act::MoveUp(i));
                }
                if item(ui, "Move Cell Down", "Alt+Down") {
                    acts.push(Act::MoveDown(i));
                }
            });
            ui.menu_button("Evaluation", |ui| {
                if item(ui, "Evaluate Cell", "Shift+Enter") {
                    acts.push(Act::Eval(i, true));
                }
                if item(ui, "Evaluate in Place", "Ctrl+Enter") {
                    acts.push(Act::Eval(i, false));
                }
                if ui.button("Evaluate Notebook").clicked() {
                    acts.push(Act::EvalAll);
                }
                ui.separator();
                if item(ui, "Abort Evaluation", "Alt+.") {
                    acts.push(Act::Abort);
                }
                if ui.button("Delete All Output").clicked() {
                    acts.push(Act::ClearOutputs);
                }
                ui.checkbox(&mut self.typeset_on, "Typeset Output");
                ui.separator();
                if ui.button("Restart Kernel").clicked() {
                    acts.push(Act::Restart);
                }
            });
            ui.menu_button("Help", |ui| {
                if ui.button("About Lemma").clicked() {
                    self.about = true;
                }
            });
        });
    }

    fn cell_ui(&mut self, ui: &mut egui::Ui, idx: usize, acts: &mut Vec<Act>) {
        let dark = ui.visuals().dark_mode;
        let pal = highlight::palette(dark);
        let label_col = if dark { Color32::from_rgb(120, 140, 175) } else { Color32::from_rgb(70, 90, 130) };
        let msg_col = if dark { Color32::from_rgb(240, 150, 90) } else { Color32::from_rgb(190, 70, 20) };
        let font = FontId::monospace(CODE_SIZE);
        let width = ui.available_width();
        let cell = &mut self.cells[idx];
        let id = cell.id;
        let editable = cell.state == CellState::Idle;

        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(egui::vec2(LABEL_W, CODE_SIZE + 10.0), Layout::right_to_left(Align::Min), |ui| {
                ui.add_space(4.0);
                let t = RichText::new(&cell.label).size(12.5).color(label_col).monospace();
                ui.add(egui::Label::new(t).selectable(false));
                if cell.state != CellState::Idle {
                    ui.add(egui::Spinner::new().size(12.0));
                }
            });
            let mut layouter = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap: f32| {
                let mut job = highlight::layout(buf.as_str(), font.clone(), &pal);
                job.wrap.max_width = wrap;
                ui.fonts_mut(|f| f.layout_job(job))
            };
            let te = egui::TextEdit::multiline(&mut cell.input)
                .id(Id::unique(("cell", id)))
                .font(font.clone())
                .desired_width(width - LABEL_W - 16.0)
                .desired_rows(1)
                .lock_focus(true)
                .interactive(editable)
                .hint_text("Type an expression, then Shift+Enter")
                .layouter(&mut layouter);
            let r = ui.add(te);
            if r.has_focus() {
                self.active = Some(id);
            }
            if r.changed() {
                self.dirty = true;
            }
            if self.focus_req == Some(id) {
                r.request_focus();
                r.scroll_to_me(None);
                self.focus_req = None;
                self.active = Some(id);
            }
            r.context_menu(|ui| {
                if ui.button("Evaluate Cell").clicked() {
                    acts.push(Act::Eval(idx, false));
                    ui.close();
                }
                if ui.button("Insert Cell Below").clicked() {
                    acts.push(Act::InsertBelow(idx));
                    ui.close();
                }
                if ui.button("Delete Cell").clicked() {
                    acts.push(Act::Delete(idx));
                    ui.close();
                }
            });
        });

        let gfx = &mut self.gfx;
        let tset = &mut self.tset;
        let typeset_on = self.typeset_on;
        let mut manip_moves: Vec<(usize, usize, String)> = Vec::new();
        let cell_id = self.cells[idx].id;
        for (k, o) in self.cells[idx].outputs.iter().enumerate() {
            if let Some(m) = &o.manip {
                manip_controls(ui, cell_id, k, m, &o.manip_values, o.manip_busy, &mut manip_moves);
            }
            if let (Some(b), true) = (&o.boxes, typeset_on) {
                let avail = ui.available_width() - LABEL_W - 2.0 * ui.spacing().item_spacing.x - 12.0;
                // a table wider than the window keeps its rows whole and
                // scrolls sideways, rather than wrapping into a jumble
                let fitted = tset.prepare(ui.ctx(), o.gid, b, avail).map(|bl| (bl, false));
                let fitted = fitted.or_else(|| if matches!(**b, lemma_kernel::typeset::B::Grid(_)) { tset.prepare(ui.ctx(), o.gid, b, 100_000.0).map(|bl| (bl, true)) } else { None });
                if let Some((block, wide)) = fitted {
                    ui.horizontal_top(|ui| {
                        ui.allocate_ui_with_layout(egui::vec2(LABEL_W, CODE_SIZE + 6.0), Layout::right_to_left(Align::Min), |ui| {
                            ui.add_space(4.0);
                            ui.add(egui::Label::new(RichText::new(&o.label).size(12.5).color(label_col).monospace()).selectable(false));
                        });
                        ui.add_space(4.0);
                        if wide {
                            egui::ScrollArea::horizontal().id_salt(("wide", cell_id, k)).max_width(avail).show(ui, |ui| {
                                typeset::Typeset::paint(ui, &block, b, &o.text, pal.text);
                            });
                        } else {
                            typeset::Typeset::paint(ui, &block, b, &o.text, pal.text);
                        }
                    });
                    continue;
                }
            }
            if let Some(scene) = &o.graphics {
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(egui::vec2(LABEL_W, CODE_SIZE + 6.0), Layout::right_to_left(Align::Min), |ui| {
                        ui.add_space(4.0);
                        ui.add(egui::Label::new(RichText::new(&o.label).size(12.5).color(label_col).monospace()).selectable(false));
                    });
                    ui.add_space(4.0);
                    gfx.show(ui, o.gid, scene);
                });
                continue;
            }
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(egui::vec2(LABEL_W, CODE_SIZE + 6.0), Layout::right_to_left(Align::Min), |ui| {
                    ui.add_space(4.0);
                    ui.add(egui::Label::new(RichText::new(&o.label).size(12.5).color(label_col).monospace()).selectable(false));
                });
                let shown;
                let text = if o.text.len() > MAX_SHOWN {
                    let cut = o.text.char_indices().nth(MAX_SHOWN).map(|(i, _)| i).unwrap_or(o.text.len());
                    shown = format!("{} ... ({} more characters)", &o.text[..cut], o.text.len() - cut);
                    &shown
                } else {
                    &o.text
                };
                let rt = RichText::new(text).font(font.clone());
                let rt = if o.kind == OutKind::Message { rt.color(msg_col) } else { rt.color(pal.text) };
                ui.add_space(4.0);
                let r = ui.add(egui::Label::new(rt).selectable(true).wrap());
                r.context_menu(|ui| {
                    if ui.button("Copy").clicked() {
                        ui.ctx().copy_text(o.text.clone());
                        ui.close();
                    }
                });
            });
        }
        let cell = self.cells[idx].id;
        for (k, c, v) in manip_moves {
            if let Some(o) = self.cells[idx].outputs.get_mut(k) {
                if let Some(slot) = o.manip_values.get_mut(c) {
                    *slot = v;
                    self.dirty = true;
                }
            }
            self.redraw_manip(cell, k);
        }
    }

    /// A small modal with a heading, a message and buttons; returns the clicked index.
    fn dialog(ctx: &egui::Context, id: &str, heading: &str, body: &str, buttons: &[&str]) -> Option<usize> {
        let mut choice = None;
        egui::Modal::new(Id::unique(id)).show(ctx, |ui| {
            ui.set_width(360.0);
            ui.heading(heading);
            ui.add_space(6.0);
            ui.label(body);
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                for (i, b) in buttons.iter().enumerate() {
                    if ui.button(*b).clicked() {
                        choice = Some(i);
                    }
                }
            });
        });
        choice
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll_kernel();

        // web version: files the person picked arrive here
        let picked = self.nb_inbox.borrow_mut().take();
        if let Some((name, bytes)) = picked {
            self.load_text(&name, &String::from_utf8_lossy(&bytes));
        }
        let picked = self.data_inbox.borrow_mut().take();
        if let Some((name, bytes)) = picked {
            lemma_kernel::vfs::put(&name, bytes);
            self.error = Some(format!("{} is ready. Read it with Import[\"{}\"] or Import[\"{}\", \"Dataset\"].", name, name, name));
        }

        // closing the window asks about unsaved changes
        if ctx.input(|i| i.viewport().close_requested()) && self.dirty && !self.allow_close {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.pending = Some(Pending::Close);
        }

        let title = format!("{}{} - Lemma", self.name(), if self.dirty { " *" } else { "" });
        if title != self.title {
            ctx.send_viewport_cmd(ViewportCommand::Title(title.clone()));
            self.title = title;
        }

        let mut acts = Vec::new();
        if self.pending.is_none() && self.error.is_none() && !self.about {
            self.shortcuts(&ctx, &mut acts);
        }

        egui::Panel::top("menu").show(ui, |ui| self.menu(ui, &mut acts));

        egui::Panel::bottom("status").show(ui, |ui| {
            ui.horizontal(|ui| {
                let status = match self.running {
                    Some(_) if cfg!(target_arch = "wasm32") => format!("Running... ({} queued)", self.queue.len()),
                    Some(_) if self.queue.is_empty() => "Running...   Alt+. aborts".to_string(),
                    Some(_) => format!("Running... ({} queued)   Alt+. aborts", self.queue.len()),
                    None => "Ready".to_string(),
                };
                ui.label(RichText::new(status).size(12.5));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let path = self.path.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "Untitled (not saved)".into());
                    ui.label(RichText::new(path).size(12.5).weak());
                });
            });
        });

        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.add_space(6.0);
                for idx in 0..self.cells.len() {
                    self.cell_ui(ui, idx, &mut acts);
                    ui.add_space(10.0);
                }
                ui.horizontal(|ui| {
                    ui.add_space(LABEL_W + 8.0);
                    if ui.add(egui::Button::new(RichText::new("+ New cell").size(13.0)).frame(false)).clicked() {
                        acts.push(Act::InsertBelow(self.cells.len() - 1));
                    }
                });
                ui.add_space(40.0);
            });
        });

        for a in acts {
            self.apply(a, &ctx);
        }

        if let Some(p) = self.pending {
            let body = format!("Save changes to {} first?", self.name());
            match Self::dialog(&ctx, "unsaved", "Unsaved changes", &body, &["Save", "Don't Save", "Cancel"]) {
                Some(0) => {
                    self.pending = None;
                    if self.save(false) {
                        self.do_pending(p, &ctx);
                    }
                }
                Some(1) => {
                    self.pending = None;
                    self.dirty = false;
                    self.do_pending(p, &ctx);
                }
                Some(_) => self.pending = None,
                None => {}
            }
        }

        if let Some(e) = self.gfx.error.take() {
            self.error = Some(e);
        }
        if ui.ctx().cumulative_frame_nr().is_multiple_of(120) {
            let live: std::collections::HashSet<u64> = self.cells.iter().flat_map(|c| c.outputs.iter().map(|o| o.gid)).collect();
            self.gfx.retain(&live);
            self.tset.retain(&live);
        }

        if let Some(msg) = self.error.clone() {
            if Self::dialog(&ctx, "error", "Lemma", &msg, &["OK"]).is_some() {
                self.error = None;
            }
        }

        if self.about {
            let body = if cfg!(target_arch = "wasm32") {
                "A mathematics and data-analysis system with a Wolfram-style language, \
                 running entirely in your browser: nothing is sent to a server.\n\n\
                 Shift+Enter evaluates, Alt+Enter adds a cell. The desktop version for Windows \
                 can also abort long evaluations and read files from your disk.\n\n\
                 github.com/cjbatesii/lemma"
            } else {
                "A mathematics and data-analysis system with a Wolfram-style language.\n\n\
                 Shift+Enter evaluates, Alt+. aborts, Alt+Enter adds a cell."
            };
            if Self::dialog(&ctx, "about", &format!("Lemma {}", env!("CARGO_PKG_VERSION")), body, &["OK"]).is_some() {
                self.about = false;
            }
        }
    }
}

/// A Manipulate's controls: a slider or a row of choices for each variable.
/// Moves are collected as (output index, control index, new value as input text).
fn manip_controls(ui: &mut egui::Ui, cell: u64, k: usize, m: &lemma_kernel::builtins::program::Manip, values: &[String], busy: bool, moves: &mut Vec<(usize, usize, String)>) {
    use lemma_kernel::builtins::program::{slider_text, Control};
    ui.horizontal_top(|ui| {
        ui.add_space(LABEL_W + ui.spacing().item_spacing.x + 4.0);
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.spacing_mut().slider_width = 280.0;
            egui::Grid::new(("manip", cell, k)).num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                for (c, ctl) in m.controls.iter().enumerate() {
                    let cur = values.get(c).cloned().unwrap_or_default();
                    match ctl {
                        Control::Slider { label, min, max, step, integer, .. } => {
                            ui.label(label);
                            let mut v: f64 = cur.parse().unwrap_or(*min);
                            let mut s = egui::Slider::new(&mut v, *min..=*max).clamping(egui::SliderClamping::Always);
                            if *integer {
                                s = s.integer();
                            }
                            if *step > 0.0 {
                                s = s.step_by(*step);
                            }
                            if ui.add(s).changed() {
                                let t = slider_text(v, *integer);
                                if t != cur {
                                    moves.push((k, c, t));
                                }
                            }
                        }
                        Control::Choice { label, choices, .. } => {
                            ui.label(label);
                            ui.horizontal_wrapped(|ui| {
                                for (val, lab) in choices {
                                    if ui.selectable_label(*val == cur, lab).clicked() && *val != cur {
                                        moves.push((k, c, val.clone()));
                                    }
                                }
                            });
                        }
                    }
                    ui.end_row();
                }
            });
            if busy {
                ui.add(egui::Spinner::new().size(12.0));
            }
        });
    });
}
