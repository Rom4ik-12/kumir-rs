use kumir_actors::{ActorSystem, SharedActorHost};
use kumir_core::{lexer::tokenize, parser::parse, Interpreter, IoHost, NoopHook};
use std::sync::{Arc, Mutex};

struct BufIo(String);
impl IoHost for BufIo {
    fn write(&mut self, text: &str) {
        self.0.push_str(text);
    }
    fn read_line(&mut self) -> Option<String> {
        None
    }
}

fn run_with_actors(src: &str) -> (String, Arc<Mutex<ActorSystem>>) {
    let tokens = tokenize(src).unwrap();
    let prog = parse(&tokens).unwrap();
    let sys = Arc::new(Mutex::new(ActorSystem::default()));
    let mut actors = SharedActorHost::new(sys.clone());
    let mut io = BufIo(String::new());
    let mut hook = NoopHook;
    let mut interp = Interpreter::new(&prog, &mut io, &mut actors, &mut hook);
    interp.run().unwrap();
    (io.0, sys)
}

#[test]
fn test_robot_actor() {
    let src = r#"
использовать Робот
алг ТестРобот
нач
    закрасить
    вправо
    вниз
    закрасить
    вывод клетка закрашена
кон
"#;
    let (out, sys) = run_with_actors(src);
    assert_eq!(out, "да");
    let guard = sys.lock().unwrap();
    assert_eq!(guard.robot.robot_row, 1);
    assert_eq!(guard.robot.robot_col, 1);
    assert!(guard.robot.cell(0, 0).painted);
    assert!(guard.robot.cell(1, 1).painted);
}

#[test]
fn test_vodoley_actor() {
    let src = r#"
использовать Водолей
алг ТестВодолей
нач
    наполни A
    перелей из A в B
    вылей B
    перелей из A в B
    наполни A
    перелей из A в B
    вывод в сосуде A, " ", @решено
кон
"#;
    let (out, _) = run_with_actors(src);
    assert_eq!(out, "4 да");
}

#[test]
fn test_draw_and_turtle_and_painter() {
    let src = r#"
использовать Чертежник
алг ТестЧертежник
нач
    опустить перо
    сместиться в точку(3, 4)
    вывод @есть отрезок в области(1.5, 2.0, 0.1)
кон
"#;
    let (out, sys) = run_with_actors(src);
    assert_eq!(out, "да");
    assert_eq!(sys.lock().unwrap().draw.segments.len(), 1);
}
