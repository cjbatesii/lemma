//! lemma-console: a plain-text front end to the Lemma kernel.
//!
//!   lemma-console              interactive In/Out prompt
//!   lemma-console file.m       evaluate every statement of a file
//!
//! A line ending in an operator or inside open brackets continues on the next line.

use lemma_kernel::{Kernel, Output};
use std::io::{self, BufRead, Write};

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

/// True while brackets are open or the text ends with an operator.
fn incomplete(s: &str) -> bool {
    let mut depth = 0i32;
    let mut in_str = false;
    let mut prev = ' ';
    for ch in s.chars() {
        if in_str {
            if ch == '"' && prev != '\\' {
                in_str = false;
            }
        } else {
            match ch {
                '"' => in_str = true,
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth -= 1,
                _ => {}
            }
        }
        prev = ch;
    }
    let t = s.trim_end();
    depth > 0 || in_str || t.ends_with(['+', '-', '*', '/', '^', '=', ',', '&', '|', '@', '<', '>', ':'])
}

fn main() {
    // deep recursion needs more stack than the main thread gets on Windows
    let t = std::thread::Builder::new().stack_size(512 << 20).spawn(run).expect("could not start thread");
    let _ = t.join();
}

fn run() {
    let args: Vec<String> = std::env::args().collect();
    let mut k = Kernel::new(sink());
    if args.len() > 1 {
        let src = match std::fs::read_to_string(&args[1]) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("cannot read {}: {}", args[1], e);
                std::process::exit(1);
            }
        };
        // evaluate one complete statement at a time so outputs stay in order
        let mut buf = String::new();
        for line in src.lines() {
            buf.push_str(line);
            buf.push('\n');
            if !incomplete(&buf) {
                if !buf.trim().is_empty() {
                    k.run_cell(&buf);
                }
                buf.clear();
            }
        }
        if !buf.trim().is_empty() {
            k.run_cell(&buf);
        }
        return;
    }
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
        if incomplete(&buf) {
            continue;
        }
        if !buf.trim().is_empty() {
            k.run_cell(&buf);
        }
        buf.clear();
    }
}
