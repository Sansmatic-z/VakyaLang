//! B10: `vak` CLI — the native distribution entry point.
//!
//! `vak run program.vakc` (or `vak program.vakc`) executes a compiled
//! JSON-ABI artifact on the native VM: no Python, no source, no stdlib on
//! disk required (the 60 stdlib modules are embedded).

use std::env;
use std::process::ExitCode;

use vakvm_rs::abi::AbiEnvelope;
use vakvm_rs::vm::Vm;

const VM_STACK_SIZE_BYTES: usize = 16 * 1024 * 1024;

fn usage() -> ExitCode {
    eprintln!("usage: vak run <program.vakc>");
    eprintln!("       vak <program.vakc>");
    ExitCode::from(2)
}

fn execute(path: &str) -> ExitCode {
    let envelope = match AbiEnvelope::from_path(path) {
        Ok(envelope) => envelope,
        Err(error) => {
            eprintln!("vak: {error}");
            return ExitCode::from(1);
        }
    };
    let mut vm = Vm::new();
    let bytecode = std::rc::Rc::new(envelope.bytecode);
    match vm.run(bytecode) {
        Ok(result) => {
            print!("{}", result.output);
            ExitCode::SUCCESS
        }
        Err(error) => {
            // Mirror the Python VM: emit whatever the program printed before
            // the error, then report the failure on stderr.
            print!("{}", vm.output());
            eprintln!("vak: {error}");
            ExitCode::from(1)
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let path = match args.first().map(String::as_str) {
        Some("run") => match args.get(1) {
            Some(p) => p.clone(),
            None => return usage(),
        },
        Some(p) => p.to_string(),
        None => return usage(),
    };
    std::thread::Builder::new()
        .name("vak-main".to_string())
        .stack_size(VM_STACK_SIZE_BYTES)
        .spawn(move || execute(&path))
        .map(|handle| handle.join().unwrap_or_else(|_| ExitCode::from(1)))
        .unwrap_or_else(|err| {
            eprintln!("vak: failed to spawn VM thread: {err}");
            ExitCode::from(1)
        })
}
