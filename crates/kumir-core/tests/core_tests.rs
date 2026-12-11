use kumir_core::{
    lexer::tokenize, parser::parse, Interpreter, IoHost, NoopActors, NoopHook,
};

struct BufIo {
    input: Vec<String>,
    output: String,
}

impl BufIo {
    fn new(lines: &[&str]) -> Self {
        Self {
            input: lines.iter().map(|s| s.to_string()).collect(),
            output: String::new(),
        }
    }
}

impl IoHost for BufIo {
    fn write(&mut self, text: &str) {
        self.output.push_str(text);
    }
    fn read_line(&mut self) -> Option<String> {
        if self.input.is_empty() {
            None
        } else {
            Some(self.input.remove(0))
        }
    }
}

fn run_kumir(src: &str, input: &[&str]) -> String {
    let tokens = tokenize(src).expect("lex failed");
    let prog = parse(&tokens).expect("parse failed");
    let mut io = BufIo::new(input);
    let mut actors = NoopActors;
    let mut hook = NoopHook;
    let mut interp = Interpreter::new(&prog, &mut io, &mut actors, &mut hook);
    interp.run().expect("runtime failed");
    io.output
}

#[test]
fn test_primes() {
    let src = r#"
алг Простые числа
нач
цел n, k, M=15, count
нц для n от 2 до M
    count:= 0
    k:= 2
    нц пока k*k <= n
        если mod(n,k) = 0 то
            count:= count + 1
        все
        k:= k + 1
    кц
    если count = 0 то
        вывод n, ' '
    все
кц
кон
"#;
    assert_eq!(run_kumir(src, &[]), "2 3 5 7 11 13 ");
}

#[test]
fn test_switch() {
    let src = r#"
алг Оператор выбора
нач
цел m
m := 3
выбор
при m = 1: вывод 'январь'
при m = 2: вывод 'февраль'
при m = 3: вывод 'март'
иначе вывод 'ошибка'
все
кон
"#;
    assert_eq!(run_kumir(src, &[]), "март");
}

#[test]
fn test_recursion_and_pre_post() {
    let src = r#"
алг Главный
нач
    вывод Факт(5)
кон

алг цел Факт(арг цел n)
дано n >= 0
надо знач >= 1
нач
    если n <= 1 то
        знач := 1
    иначе
        знач := n * Факт(n - 1)
    все
кон
"#;
    assert_eq!(run_kumir(src, &[]), "120");
}

#[test]
fn test_arg_res_params() {
    let src = r#"
алг Тест
нач
    цел a = 10, b = 20
    Обмен(a, b)
    вывод a, ' ', b
кон

алг Обмен(арг рез цел x, арг рез цел y)
нач
    цел t = x
    x := y
    y := t
кон
"#;
    assert_eq!(run_kumir(src, &[]), "20 10");
}

#[test]
fn test_arrays_and_strings() {
    let src = r#"
алг Таблицы
нач
    цел таб A[1:4]
    цел i, sum = 0
    нц для i от 1 до 4
        A[i] := i * i
        sum := sum + A[i]
    кц
    лит s = 'Привет'
    вывод sum, ' ', длин(s), ' ', s[1:3]
кон
"#;
    assert_eq!(run_kumir(src, &[]), "30 6 При");
}

#[test]
fn test_input_and_format() {
    let src = r#"
алг ВводВывод
нач
    цел a, b
    ввод a, b
    вывод (a + b) / 2 : 0 : 2
кон
"#;
    assert_eq!(run_kumir(src, &["3 4"]), "3.50");
}
