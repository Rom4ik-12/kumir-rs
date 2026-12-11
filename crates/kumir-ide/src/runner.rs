use kumir_actors::{ActorSystem, SharedActorHost};
use kumir_core::{lexer::tokenize, parser::parse, ExecHook, Interpreter, IoHost, RuntimeError};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Condvar, Mutex,
};
use std::thread;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExecStatus {
    Idle,
    Running,
    PausedAt(usize),
    WaitingInput,
    Finished,
    Error(String),
}

pub struct RunnerShared {
    pub status: Mutex<ExecStatus>,
    pub output: Mutex<String>,
    pub input_queue: Mutex<Vec<String>>,
    pub input_cv: Condvar,
    pub step_mode: AtomicBool,
    pub step_cv: Condvar,
    pub step_gate: Mutex<bool>,
    pub stop_flag: AtomicBool,
    pub actor_delay_ms: Mutex<u64>,
}

impl RunnerShared {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            status: Mutex::new(ExecStatus::Idle),
            output: Mutex::new(String::new()),
            input_queue: Mutex::new(Vec::new()),
            input_cv: Condvar::new(),
            step_mode: AtomicBool::new(false),
            step_cv: Condvar::new(),
            step_gate: Mutex::new(false),
            stop_flag: AtomicBool::new(false),
            actor_delay_ms: Mutex::new(40),
        })
    }

    pub fn stop(&self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        self.step_mode.store(false, Ordering::SeqCst);
        *self.step_gate.lock().unwrap() = true;
        self.step_cv.notify_all();
        self.input_cv.notify_all();
    }

    pub fn step_once(&self) {
        self.step_mode.store(true, Ordering::SeqCst);
        *self.step_gate.lock().unwrap() = true;
        self.step_cv.notify_all();
    }

    pub fn resume(&self) {
        self.step_mode.store(false, Ordering::SeqCst);
        *self.step_gate.lock().unwrap() = true;
        self.step_cv.notify_all();
    }

    pub fn send_input(&self, line: String) {
        self.input_queue.lock().unwrap().push(line);
        self.input_cv.notify_all();
    }
}

struct IdeIo {
    shared: Arc<RunnerShared>,
    ctx: egui::Context,
}

impl IoHost for IdeIo {
    fn write(&mut self, text: &str) {
        self.shared.output.lock().unwrap().push_str(text);
        self.ctx.request_repaint();
    }

    fn read_line(&mut self) -> Option<String> {
        let mut q = self.shared.input_queue.lock().unwrap();
        while q.is_empty() {
            if self.shared.stop_flag.load(Ordering::SeqCst) {
                return None;
            }
            *self.shared.status.lock().unwrap() = ExecStatus::WaitingInput;
            self.ctx.request_repaint();
            q = self.shared.input_cv.wait(q).unwrap();
        }
        *self.shared.status.lock().unwrap() = ExecStatus::Running;
        self.ctx.request_repaint();
        Some(q.remove(0))
    }
}

struct IdeHook {
    shared: Arc<RunnerShared>,
    ctx: egui::Context,
}

impl ExecHook for IdeHook {
    fn before_stmt(&mut self, line: usize) -> Result<(), RuntimeError> {
        if self.shared.stop_flag.load(Ordering::SeqCst) {
            return Err(RuntimeError::Stopped);
        }

        if self.shared.step_mode.load(Ordering::SeqCst) {
            *self.shared.status.lock().unwrap() = ExecStatus::PausedAt(line);
            self.ctx.request_repaint();

            let mut gate = self.shared.step_gate.lock().unwrap();
            while !*gate {
                if self.shared.stop_flag.load(Ordering::SeqCst) {
                    return Err(RuntimeError::Stopped);
                }
                gate = self.shared.step_cv.wait(gate).unwrap();
            }
            *gate = false;

            if self.shared.stop_flag.load(Ordering::SeqCst) {
                return Err(RuntimeError::Stopped);
            }
            *self.shared.status.lock().unwrap() = ExecStatus::Running;
            self.ctx.request_repaint();
        } else {
            let delay = *self.shared.actor_delay_ms.lock().unwrap();
            if delay > 0 {
                thread::sleep(std::time::Duration::from_millis(delay));
                self.ctx.request_repaint();
            }
        }
        Ok(())
    }
}

pub fn spawn_execution(
    source: String,
    shared: Arc<RunnerShared>,
    actors_sys: Arc<Mutex<ActorSystem>>,
    ctx: egui::Context,
    step_by_step: bool,
) {
    shared.stop_flag.store(false, Ordering::SeqCst);
    shared.step_mode.store(step_by_step, Ordering::SeqCst);
    *shared.step_gate.lock().unwrap() = false;
    shared.output.lock().unwrap().clear();
    shared.input_queue.lock().unwrap().clear();
    *shared.status.lock().unwrap() = ExecStatus::Running;
    ctx.request_repaint();

    thread::spawn(move || {
        let tokens = match tokenize(&source) {
            Ok(t) => t,
            Err(errs) => {
                let msg = errs
                    .into_iter()
                    .map(|e| e.to_string())
                    .collect::<Vec<_>>()
                    .join("\n");
                *shared.status.lock().unwrap() = ExecStatus::Error(msg);
                ctx.request_repaint();
                return;
            }
        };

        let program = match parse(&tokens) {
            Ok(p) => p,
            Err(errs) => {
                let msg = errs
                    .into_iter()
                    .map(|e| e.to_string())
                    .collect::<Vec<_>>()
                    .join("\n");
                *shared.status.lock().unwrap() = ExecStatus::Error(msg);
                ctx.request_repaint();
                return;
            }
        };

        let mut io = IdeIo {
            shared: shared.clone(),
            ctx: ctx.clone(),
        };
        let mut actors = SharedActorHost::new(actors_sys);
        let mut hook = IdeHook {
            shared: shared.clone(),
            ctx: ctx.clone(),
        };

        let mut interp = Interpreter::new(&program, &mut io, &mut actors, &mut hook);
        match interp.run() {
            Ok(()) => {
                *shared.status.lock().unwrap() = ExecStatus::Finished;
            }
            Err(RuntimeError::Stopped) => {
                *shared.status.lock().unwrap() = ExecStatus::Idle;
            }
            Err(e) => {
                *shared.status.lock().unwrap() = ExecStatus::Error(e.to_string());
            }
        }
        ctx.request_repaint();
    });
}
