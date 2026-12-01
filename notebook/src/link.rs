//! The kernel runs on its own thread with a large stack. The window sends
//! cell text over a channel and receives outputs as they are produced, so
//! Print[] inside a long loop shows up while the loop is still running.

use eframe::egui;
use lemma_kernel::{Kernel, Output};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

pub enum Response {
    Out(u64, Output),
    /// cell id, first and last In[] line numbers used by the cell
    Done(u64, usize, usize),
}

pub struct Link {
    tx: Sender<(u64, String, Option<std::path::PathBuf>)>,
    pub rx: Receiver<Response>,
    abort: Arc<AtomicBool>,
}

impl Link {
    pub fn start(ctx: egui::Context) -> Link {
        let (tx, req_rx) = channel::<(u64, String, Option<std::path::PathBuf>)>();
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
                while let Ok((id, src, dir)) = req_rx.recv() {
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
        let _ = self.tx.send((id, src, dir));
    }

    pub fn interrupt(&self) {
        self.abort.store(true, Ordering::Relaxed);
    }
}
