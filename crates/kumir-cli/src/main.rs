use kumir_actors::{ActorSystem, SharedActorHost};
use kumir_core::{lexer::tokenize, parser::parse, Interpreter, NoopHook, StdIoHost};
use std::env;
use std::fs;
use std::process;
use std::sync::{Arc, Mutex};

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        eprintln!("Использование: kumir-cli <файл.kum> [--check] [--robot <обстановка.fil>]");
        process::exit(if args.is_empty() { 1 } else { 0 });
    }

    let mut file_path: Option<String> = None;
    let mut check_only = false;
    let mut robot_fil: Option<String> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--check" => check_only = true,
            "--robot" => {
                i += 1;
                robot_fil = args.get(i).cloned();
            }
            arg => {
                if file_path.is_none() {
                    file_path = Some(arg.to_string());
                }
            }
        }
        i += 1;
    }

    let Some(path) = file_path else {
        eprintln!("Не указан входной файл .kum");
        process::exit(1);
    };

    let source = match fs::read_to_string(&path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Ошибка чтения файла '{path}': {e}");
            process::exit(1);
        }
    };

    let tokens = match tokenize(&source) {
        Ok(t) => t,
        Err(errs) => {
            for e in errs {
                eprintln!("{e}");
            }
            process::exit(1);
        }
    };

    let program = match parse(&tokens) {
        Ok(p) => p,
        Err(errs) => {
            for e in errs {
                eprintln!("{e}");
            }
            process::exit(1);
        }
    };

    if check_only {
        println!("OK");
        return;
    }

    let actor_sys = Arc::new(Mutex::new(ActorSystem::default()));
    if let Some(fil_path) = robot_fil {
        let fil_src = fs::read_to_string(&fil_path).unwrap_or_else(|e| {
            eprintln!("Ошибка чтения обстановки '{fil_path}': {e}");
            process::exit(1);
        });
        let world = kumir_actors::robot::RobotWorld::load_fil(&fil_src).unwrap_or_else(|e| {
            eprintln!("Ошибка разбора обстановки '{fil_path}': {e}");
            process::exit(1);
        });
        actor_sys.lock().unwrap().robot = world;
    }

    let mut io = StdIoHost::new();
    let mut actors = SharedActorHost::new(actor_sys);
    let mut hook = NoopHook;
    let mut interp = Interpreter::new(&program, &mut io, &mut actors, &mut hook);
    if let Err(e) = interp.run() {
        eprintln!("\n{e}");
        process::exit(1);
    }
}
