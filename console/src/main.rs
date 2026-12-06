//! lemma-console: a plain-text front end to the Lemma kernel.
//!
//!   lemma-console                      interactive In/Out prompt
//!   lemma-console script.wl [args...]  run a script: only Print output and
//!                                      messages are shown; Exit[n] sets the exit code
//!   lemma-console -code "expr"         evaluate one expression and print its value
//!
//! A line ending in an operator or inside open brackets continues on the next line.

use lemma_kernel::{parse, Expr, Kernel, Output};
use std::io::{self, BufRead, Write};

const HELP: &str = "\
Usage:
  lemma-console                      interactive prompt
  lemma-console script.wl [args...]  run a script ($ScriptCommandLine holds its name and args)
  lemma-console -code \"expr\"         evaluate one expression and print the result
  lemma-console -help                this text
";

/// Interactive use: every result is shown with its Out[n] label.
fn sink() -> Box<dyn FnMut(Output)> {
    Box::new(|o| match o {
        Output::Print(s) | Output::Message(s) => println!("{}", s),
        Output::Result { line, text, .. } => {
            let label = format!("Out[{}]= ", line);
            let pad = " ".repeat(label.len());
            for (i, l) in text.lines().enumerate() {
                println!("{}{}", if i == 0 { &label } else { &pad }, l);
            }
            println!();
        }
    })
}

/// Scripts: Print goes to standard output, messages to standard error.
fn script_sink() -> Box<dyn FnMut(Output)> {
    Box::new(|o| match o {
        Output::Print(s) => println!("{}", s),
        Output::Message(s) => eprintln!("{}", s),
        Output::Result { .. } => {}
    })
}

fn main() {
    // deep recursion needs more stack than the main thread gets on Windows
    let t = std::thread::Builder::new().stack_size(512 << 20).spawn(run).expect("could not start thread");
    let code = t.join().unwrap_or(1);
    std::process::exit(code);
}

fn run() -> i32 {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("-help") | Some("--help") | Some("-h") => {
            print!("{}", HELP);
            0
        }
        Some("-code") | Some("-c") => {
            let src = args[2..].join(" ");
            let mut k = Kernel::new(script_sink());
            k.script = true;
            let r = match parse::parse_one(&src) {
                Ok(e) => k.eval_top(&e),
                Err(e) => {
                    eprintln!("Syntax::sntx: {}", e.msg);
                    return 1;
                }
            };
            if !r.is_null() && k.exit_code.is_none() {
                println!("{}", lemma_kernel::format::output(&r));
            }
            k.exit_code.unwrap_or(0)
        }
        Some(file) => {
            let file = if file == "-file" || file == "-script" { args.get(2).cloned().unwrap_or_default() } else { file.to_string() };
            let rest: Vec<String> = args.iter().skip_while(|a| **a != file).cloned().collect();
            let src = match std::fs::read_to_string(&file) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("cannot read {}: {}", file, e);
                    return 1;
                }
            };
            let mut k = Kernel::new(script_sink());
            k.script = true;
            if let Some(dir) = std::path::Path::new(&file).parent() {
                if !dir.as_os_str().is_empty() {
                    k.dir = Some(dir.to_path_buf());
                }
            }
            let cl = Expr::list(rest.iter().map(|a| Expr::Str(a.as_str().into())).collect());
            k.defs.entry(lemma_kernel::expr::intern("$ScriptCommandLine")).or_default().own = Some((cl, false));
            let name = std::path::Path::new(&file).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or(file.clone());
            let _ = lemma_kernel::builtins::program::run_code(&mut k, &name, &src);
            k.exit_code.unwrap_or(0)
        }
        None => {
            interactive();
            0
        }
    }
}

fn interactive() {
    let mut k = Kernel::new(sink());
    println!("Lemma {} console. Ctrl+Z then Enter (Windows) or Ctrl+D quits.\n", env!("CARGO_PKG_VERSION"));
    let stdin = io::stdin();
    let mut buf = String::new();
    loop {
        if buf.is_empty() {
            print!("In[{}]:= ", k.line + 1);
        } else {
            print!("        ");
        }
        io::stdout().flush().ok();
        let mut line = String::new();
        if stdin.lock().read_line(&mut line).unwrap_or(0) == 0 {
            println!();
            break;
        }
        buf.push_str(&line);
        if parse::incomplete(&buf) {
            continue;
        }
        if !buf.trim().is_empty() {
            k.run_cell(&buf);
        }
        buf.clear();
    }
}
