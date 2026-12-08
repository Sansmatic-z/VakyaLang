use std::env;
use std::process::ExitCode;

use vakvm_rs::abi::AbiEnvelope;
use vakvm_rs::vm::Vm;

const VM_STACK_SIZE_BYTES: usize = 16 * 1024 * 1024;

fn execute(path: &str) -> ExitCode {
    let envelope = match AbiEnvelope::from_path(path) {
        Ok(envelope) => envelope,
        Err(error) => {
            eprintln!("vakvm_exec: {error}");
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
            eprintln!("vakvm_exec: {error}");
            ExitCode::from(1)
        }
    }
}

fn main() -> ExitCode {
    let Some(path) = env::args().nth(1) else {
        eprintln!("usage: vakvm_exec <program.abi.json>");
        return ExitCode::from(2);
    };

    std::thread::Builder::new()
        .name("vakvm-main".to_string())
        .stack_size(VM_STACK_SIZE_BYTES)
        .spawn(move || execute(&path))
        .map(|handle| handle.join().unwrap_or_else(|_| ExitCode::from(1)))
        .unwrap_or_else(|err| {
            eprintln!("vakvm_exec: failed to spawn VM thread: {err}");
            ExitCode::from(1)
        })
}
