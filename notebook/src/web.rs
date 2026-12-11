//! What the browser version does differently: bundled examples and data,
//! downloads instead of saving to disk, and file uploads.

/// Example notebooks built into the web version: (file name, title, contents).
pub const EXAMPLES: &[(&str, &str, &str)] = &[
    ("data-analysis.lnb", "Data analysis: diabetes progression", include_str!("../../examples/data-analysis.lnb")),
    ("co2-analysis.lnb", "Data analysis: Mauna Loa CO2", include_str!("../../examples/co2-analysis.lnb")),
    ("tour.lnb", "A short tour", include_str!("../../examples/tour.lnb")),
    ("programming.lnb", "Programming", include_str!("../../examples/programming.lnb")),
    ("algebra.lnb", "Algebra", include_str!("../../examples/algebra.lnb")),
    ("calculus.lnb", "Calculus", include_str!("../../examples/calculus.lnb")),
    ("odes.lnb", "Differential equations", include_str!("../../examples/odes.lnb")),
    ("linalg.lnb", "Linear algebra", include_str!("../../examples/linalg.lnb")),
    ("plotting.lnb", "Plotting", include_str!("../../examples/plotting.lnb")),
    ("typeset.lnb", "Typeset output", include_str!("../../examples/typeset.lnb")),
];

/// Data files the example notebooks read, in the kernel's in-memory files.
#[cfg(target_arch = "wasm32")]
pub fn install_files() {
    lemma_kernel::vfs::put("data/co2.csv", include_bytes!("../../examples/data/co2.csv").to_vec());
    lemma_kernel::vfs::put("data/diabetes.csv", include_bytes!("../../examples/data/diabetes.csv").to_vec());
    lemma_kernel::vfs::put("scripts/Stats/Tools.wl", include_bytes!("../../examples/scripts/Stats/Tools.wl").to_vec());
    lemma_kernel::vfs::put("scripts/analyze.wl", include_bytes!("../../examples/scripts/analyze.wl").to_vec());
}

/// A notebook given in the page address, `#lnb=` followed by the URL-encoded
/// contents of a .lnb file: the manual's Try it links open examples this way.
#[cfg(target_arch = "wasm32")]
pub fn notebook_from_address() -> Option<String> {
    let hash = web_sys::window()?.location().hash().ok()?;
    let encoded = hash.strip_prefix("#lnb=")?;
    js_sys::decode_uri_component(encoded).ok().map(String::from)
}

/// Hand the browser a file to save.
#[cfg(target_arch = "wasm32")]
pub fn download(name: &str, bytes: &[u8], mime: &str) -> Result<(), String> {
    use wasm_bindgen::JsCast;
    let err = |e: wasm_bindgen::JsValue| format!("{:?}", e);
    let array = js_sys::Uint8Array::from(bytes);
    let parts = js_sys::Array::new();
    parts.push(&array.buffer());
    let opts = web_sys::BlobPropertyBag::new();
    opts.set_type(mime);
    let blob = web_sys::Blob::new_with_buffer_source_sequence_and_options(&parts, &opts).map_err(err)?;
    let url = web_sys::Url::create_object_url_with_blob(&blob).map_err(err)?;
    let doc = web_sys::window().and_then(|w| w.document()).ok_or("no document")?;
    let a: web_sys::HtmlAnchorElement = doc.create_element("a").map_err(err)?.dyn_into().map_err(|_| "no anchor".to_string())?;
    a.set_href(&url);
    a.set_download(name);
    a.click();
    web_sys::Url::revoke_object_url(&url).map_err(err)?;
    Ok(())
}

/// A file the person picked in the browser, delivered to the next frame.
pub type Inbox = std::rc::Rc<std::cell::RefCell<Option<(String, Vec<u8>)>>>;

/// Ask the browser for a file; it lands in `inbox` when the person has chosen one.
#[cfg(target_arch = "wasm32")]
pub fn pick_file(inbox: Inbox, ctx: eframe::egui::Context, what: &str, exts: &[&str]) {
    let dialog = rfd::AsyncFileDialog::new().add_filter(what, exts);
    wasm_bindgen_futures::spawn_local(async move {
        if let Some(f) = dialog.pick_file().await {
            let bytes = f.read().await;
            *inbox.borrow_mut() = Some((f.file_name(), bytes));
            ctx.request_repaint();
        }
    });
}
