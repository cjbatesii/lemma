//! The kernel runs on its own thread with a large stack. The window sends
//! cell text over a channel and receives outputs as they are produced, so
//! Print[] inside a long loop shows up while the loop is still running.
//!
//! In the browser there are no threads: the kernel lives in the page and
//! runs one queued cell per frame (see `web` below), and `Link` keeps the
//! same interface so the rest of the notebook doesn't know the difference.

#[cfg(not(target_arch = "wasm32"))]
use eframe::egui;
#[cfg(not(target_arch = "wasm32"))]
use lemma_kernel::Kernel;
use lemma_kernel::Output;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::mpsc::{channel, Receiver, Sender};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::Arc;

pub enum Response {
    Out(u64, Output),
    /// cell id, first and last In[] line numbers used by the cell
    Done(u64, usize, usize),
    /// a Manipulate redraw: request id and the new result (None if it failed)
    Preview(u64, Option<Output>),
}

/// (id, text, notebook folder, preview): a cell to run, or a Manipulate redraw
type Req = (u64, String, Option<std::path::PathBuf>, bool);

#[cfg(not(target_arch = "wasm32"))]
pub struct Link {
    tx: Sender<Req>,
    pub rx: Receiver<Response>,
    abort: Arc<AtomicBool>,
}

#[cfg(not(target_arch = "wasm32"))]
impl Link {
    pub fn start(ctx: egui::Context) -> Link {
        let (tx, req_rx) = channel::<Req>();
        let (resp_tx, rx) = channel::<Response>();
        let abort = Arc::new(AtomicBool::new(false));
        let abort2 = abort.clone();
        std::thread::Builder::new()
            .name("lemma-kernel".into())
            .stack_size(512 << 20)
            .spawn(move || {
                let current = Arc::new(AtomicU64::new(0));
                let cur2 = current.clone();
                let out_tx = resp_tx.clone();
                let ctx2 = ctx.clone();
                let mut k = Kernel::new(Box::new(move |o| {
                    let _ = out_tx.send(Response::Out(cur2.load(Ordering::Relaxed), o));
                    ctx2.request_repaint();
                }));
                k.abort = abort2;
                // relative file names are read from the notebook's folder,
                // unless SetDirectory has chosen another one
                let mut auto_dir: Option<std::path::PathBuf> = None;
                while let Ok((id, src, dir, preview)) = req_rx.recv() {
                    if preview {
                        // messages from a redraw belong to no cell
                        current.store(0, Ordering::Relaxed);
                        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| k.preview(&src)));
                        let _ = resp_tx.send(Response::Preview(id, r.ok()));
                        ctx.request_repaint();
                        continue;
                    }
                    current.store(id, Ordering::Relaxed);
                    if k.dir == auto_dir {
                        k.dir = dir.clone();
                        auto_dir = dir;
                    }
                    let first = k.line + 1;
                    // a panic in one evaluation must not take the kernel down
                    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| k.run_cell(&src)));
                    if r.is_err() {
                        let msg = "Kernel::panic: Internal error while evaluating this cell.".to_string();
                        let _ = resp_tx.send(Response::Out(id, Output::Message(msg)));
                    }
                    let _ = resp_tx.send(Response::Done(id, first, k.line));
                    ctx.request_repaint();
                }
            })
            .expect("could not start kernel thread");
        Link { tx, rx, abort }
    }

    pub fn eval(&self, id: u64, src: String, dir: Option<std::path::PathBuf>) {
        self.abort.store(false, Ordering::Relaxed);
        let _ = self.tx.send((id, src, dir, false));
    }

    /// Evaluate a Manipulate's body with new control values.
    pub fn preview(&self, id: u64, src: String) {
        self.abort.store(false, Ordering::Relaxed);
        let _ = self.tx.send((id, src, None, true));
    }

    pub fn interrupt(&self) {
        self.abort.store(true, Ordering::Relaxed);
    }

    /// Nothing to do: the kernel thread works on its own.
    pub fn step(&self) {}
}

#[cfg(target_arch = "wasm32")]
pub use web::Link;

#[cfg(target_arch = "wasm32")]
mod web {
    use super::Response;
    use eframe::egui;
    use lemma_kernel::{Kernel, Output};
    use std::cell::{Cell, RefCell};
    use std::collections::VecDeque;
    use std::rc::Rc;
    use std::sync::mpsc::{channel, Receiver, Sender};

    pub struct Link {
        kernel: RefCell<Kernel>,
        current: Rc<Cell<u64>>,
        queue: RefCell<VecDeque<(u64, String, bool)>>,
        /// a cell waits one frame before it runs, so its spinner gets drawn
        armed: Cell<bool>,
        tx: Sender<Response>,
        pub rx: Receiver<Response>,
        ctx: egui::Context,
    }

    impl Link {
        pub fn start(ctx: egui::Context) -> Link {
            crate::web::install_files();
            let (tx, rx) = channel::<Response>();
            let current = Rc::new(Cell::new(0u64));
            let cur2 = current.clone();
            let out_tx = tx.clone();
            let kernel = Kernel::new(Box::new(move |o: Output| {
                let _ = out_tx.send(Response::Out(cur2.get(), o));
            }));
            Link { kernel: RefCell::new(kernel), current, queue: RefCell::new(VecDeque::new()), armed: Cell::new(false), tx, rx, ctx }
        }

        pub fn eval(&self, id: u64, src: String, _dir: Option<std::path::PathBuf>) {
            self.queue.borrow_mut().push_back((id, src, false));
            self.ctx.request_repaint();
        }

        pub fn preview(&self, id: u64, src: String) {
            self.queue.borrow_mut().push_back((id, src, true));
            self.ctx.request_repaint();
        }

        /// Cells can't be interrupted in the browser; queued ones are dropped by the caller.
        pub fn interrupt(&self) {}

        /// Run the next queued cell, if it has waited a frame.
        pub fn step(&self) {
            if self.queue.borrow().is_empty() {
                return;
            }
            if !self.armed.get() {
                self.armed.set(true);
                self.ctx.request_repaint();
                return;
            }
            self.armed.set(false);
            let (id, src, preview) = self.queue.borrow_mut().pop_front().unwrap();
            let mut k = self.kernel.borrow_mut();
            if preview {
                self.current.set(0);
                let out = k.preview(&src);
                let _ = self.tx.send(Response::Preview(id, Some(out)));
                self.ctx.request_repaint();
                return;
            }
            self.current.set(id);
            let first = k.line + 1;
            k.run_cell(&src);
            let _ = self.tx.send(Response::Done(id, first, k.line));
            self.ctx.request_repaint();
        }
    }
}
