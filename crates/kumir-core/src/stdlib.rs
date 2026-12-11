use crate::value::Value;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static RNG_STATE: AtomicU64 = AtomicU64::new(0);

fn next_rand_u64() -> u64 {
    let mut s = RNG_STATE.load(Ordering::Relaxed);
    if s == 0 {
        s = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E3779B97F4A7C15);
        if s == 0 {
            s = 0x9E3779B97F4A7C15;
        }
    }
    s ^= s << 13;
    s ^= s >> 7;
    s ^= s << 17;
    RNG_STATE.store(s, Ordering::Relaxed);
    s
}

fn next_rand_f64() -> f64 {
    (next_rand_u64() >> 11) as f64 / ((1u64 << 53) as f64)
}

pub fn call_stdlib(name: &str, args: &mut [Value]) -> Option<Result<Value, String>> {
    match eval_stdlib_inner(name, args) {
        Err(e) if e == "__NOT_FOUND__" => None,
        other => Some(other),
    }
}

fn eval_stdlib_inner(name: &str, args: &mut [Value]) -> Result<Value, String> {
    match name {
        // Constants (0-arg)
        "МАКСЦЕЛ" | "MAXINT" => Ok(Value::Int(i32::MAX as i64)),
        "МАКСВЕЩ" | "MAXREAL" => Ok(Value::Real(f64::MAX)),
        "время" | "time" => {
            let secs = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_millis() as i64)
                .unwrap_or(0);
            Ok(Value::Int(secs))
        }

        // Math
        "abs" => match args.first() {
            Some(Value::Int(i)) => Ok(Value::Real((*i as f64).abs())),
            Some(v) => v.as_real().map(|x| Value::Real(x.abs())),
            None => Err("Ожидался 1 аргумент для abs".into()),
        },
        "iabs" => one_int(args, "iabs", |x| Ok(Value::Int(x.abs()))),
        "sign" => one_real(args, "sign", |x| {
            Ok(Value::Int(if x > 0.0 {
                1
            } else if x < 0.0 {
                -1
            } else {
                0
            }))
        }),
        "int" => one_real(args, "int", |x| Ok(Value::Int(x.floor() as i64))),
        "sin" => one_real(args, "sin", |x| Ok(Value::Real(x.sin()))),
        "cos" => one_real(args, "cos", |x| Ok(Value::Real(x.cos()))),
        "tg" => one_real(args, "tg", |x| Ok(Value::Real(x.tan()))),
        "ctg" => one_real(args, "ctg", |x| {
            let t = x.tan();
            if t == 0.0 {
                Err("Деление на ноль в ctg".into())
            } else {
                Ok(Value::Real(1.0 / t))
            }
        }),
        "arcsin" => one_real(args, "arcsin", |x| {
            if !(-1.0..=1.0).contains(&x) {
                Err("Аргумент arcsin вне диапазона [-1; 1]".into())
            } else {
                Ok(Value::Real(x.asin()))
            }
        }),
        "arccos" => one_real(args, "arccos", |x| {
            if !(-1.0..=1.0).contains(&x) {
                Err("Аргумент arccos вне диапазона [-1; 1]".into())
            } else {
                Ok(Value::Real(x.acos()))
            }
        }),
        "arctg" => one_real(args, "arctg", |x| Ok(Value::Real(x.atan()))),
        "arcctg" => one_real(args, "arcctg", |x| {
            Ok(Value::Real(std::f64::consts::FRAC_PI_2 - x.atan()))
        }),
        "exp" => one_real(args, "exp", |x| Ok(Value::Real(x.exp()))),
        "ln" => one_real(args, "ln", |x| {
            if x <= 0.0 {
                Err("Аргумент ln должен быть > 0".into())
            } else {
                Ok(Value::Real(x.ln()))
            }
        }),
        "lg" => one_real(args, "lg", |x| {
            if x <= 0.0 {
                Err("Аргумент lg должен быть > 0".into())
            } else {
                Ok(Value::Real(x.log10()))
            }
        }),
        "sqrt" => one_real(args, "sqrt", |x| {
            if x < 0.0 {
                Err("Корень из отрицательного числа".into())
            } else {
                Ok(Value::Real(x.sqrt()))
            }
        }),
        "div" => two_int(args, "div", |a, b| {
            if b == 0 {
                Err("Деление на ноль в div".into())
            } else {
                Ok(Value::Int(a.div_euclid(b)))
            }
        }),
        "mod" => two_int(args, "mod", |a, b| {
            if b == 0 {
                Err("Деление на ноль в mod".into())
            } else {
                Ok(Value::Int(a.rem_euclid(b)))
            }
        }),
        "min" => two_real(args, "min", |a, b| Ok(Value::Real(a.min(b)))),
        "max" => two_real(args, "max", |a, b| Ok(Value::Real(a.max(b)))),
        "imin" => two_int(args, "imin", |a, b| Ok(Value::Int(a.min(b)))),
        "imax" => two_int(args, "imax", |a, b| Ok(Value::Int(a.max(b)))),
        "rnd" => one_real(args, "rnd", |x| Ok(Value::Real(next_rand_f64() * x))),
        "rand" => two_real(args, "rand", |a, b| {
            Ok(Value::Real(a + next_rand_f64() * (b - a)))
        }),
        "irnd" => one_int(args, "irnd", |x| {
            if x <= 0 {
                Err("Аргумент irnd должен быть > 0".into())
            } else {
                Ok(Value::Int(1 + (next_rand_u64() % (x as u64)) as i64))
            }
        }),
        "irand" => two_int(args, "irand", |a, b| {
            if b < a {
                Err("В irand(a, b) должно быть a <= b".into())
            } else {
                let span = (b - a + 1) as u64;
                Ok(Value::Int(a + (next_rand_u64() % span) as i64))
            }
        }),
        "ждать" | "wait" => one_int(args, "ждать", |ms| {
            if ms > 0 {
                std::thread::sleep(std::time::Duration::from_millis(ms as u64));
            }
            Ok(Value::Void)
        }),

        // Strings & Conversions
        "длин" | "length" => {
            if args.len() != 1 {
                Err("Ожидался 1 аргумент для длин".into())
            } else {
                args[0]
                    .as_string()
                    .map(|s| Value::Int(s.chars().count() as i64))
            }
        }
        "юникод" | "unicode" => {
            if args.len() != 1 {
                Err("Ожидался 1 аргумент для юникод".into())
            } else {
                match &args[0] {
                    Value::Char(c) => Ok(Value::Int(*c as i64)),
                    Value::String(s) => s
                        .chars()
                        .next()
                        .map(|c| Value::Int(c as i64))
                        .ok_or_else(|| "Пустая строка в юникод".into()),
                    _ => Err("Ожидался символ".into()),
                }
            }
        }
        "код" | "code" => {
            if args.len() != 1 {
                Err("Ожидался 1 аргумент для код".into())
            } else {
                match &args[0] {
                    Value::Char(c) => Ok(Value::Int(*c as i64)),
                    Value::String(s) => s
                        .chars()
                        .next()
                        .map(|c| Value::Int(c as i64))
                        .ok_or_else(|| "Пустая строка в код".into()),
                    _ => Err("Ожидался символ".into()),
                }
            }
        }
        "символ" | "symbol" | "юнисимвол" | "unisymbol" => {
            one_int(args, name, |n| {
                char::from_u32(n as u32)
                    .map(Value::Char)
                    .ok_or_else(|| format!("Некорректный код символа: {n}"))
            })
        }
        "цел_в_лит" | "string_of_int" => {
            one_int(args, name, |n| Ok(Value::String(n.to_string())))
        }
        "вещ_в_лит" | "string_of_real" => {
            one_real(args, name, |r| Ok(Value::String(r.to_string())))
        }
        "лит_в_цел" | "string_to_int" => {
            if args.len() != 2 {
                Err("Ожидалось 2 аргумента для лит_в_цел(строка, успех)".into())
            } else {
                let s = args[0].as_string();
                match s {
                    Ok(str_val) => match str_val.trim().parse::<i64>() {
                        Ok(v) => {
                            args[1] = Value::Bool(true);
                            Ok(Value::Int(v))
                        }
                        Err(_) => {
                            args[1] = Value::Bool(false);
                            Ok(Value::Int(0))
                        }
                    },
                    Err(e) => Err(e),
                }
            }
        }
        "лит_в_вещ" | "string_to_real" => {
            if args.len() != 2 {
                Err("Ожидалось 2 аргумента для лит_в_вещ(строка, успех)".into())
            } else {
                let s = args[0].as_string();
                match s {
                    Ok(str_val) => match str_val.trim().parse::<f64>() {
                        Ok(v) => {
                            args[1] = Value::Bool(true);
                            Ok(Value::Real(v))
                        }
                        Err(_) => {
                            args[1] = Value::Bool(false);
                            Ok(Value::Real(0.0))
                        }
                    },
                    Err(e) => Err(e),
                }
            }
        }
        "Цел" | "Integer" => {
            if args.len() != 2 {
                Err("Ожидалось 2 аргумента: Цел(строка, значение_по_умолчанию)".into())
            } else {
                let s = args[0].as_string()?;
                let def = args[1].as_int()?;
                Ok(Value::Int(s.trim().parse::<i64>().unwrap_or(def)))
            }
        }
        "Вещ" | "Real" => {
            if args.len() != 2 {
                Err("Ожидалось 2 аргумента: Вещ(строка, значение_по_умолчанию)".into())
            } else {
                let s = args[0].as_string()?;
                let def = args[1].as_real()?;
                Ok(Value::Real(s.trim().parse::<f64>().unwrap_or(def)))
            }
        }
        "Лог" | "Boolean" => {
            if args.len() != 2 {
                Err("Ожидалось 2 аргумента: Лог(строка, значение_по_умолчанию)".into())
            } else {
                let s = args[0].as_string()?.trim().to_lowercase();
                let def = args[1].as_bool()?;
                let val = match s.as_str() {
                    "да" | "true" | "1" => true,
                    "нет" | "false" | "0" => false,
                    _ => def,
                };
                Ok(Value::Bool(val))
            }
        }
        "верхний регистр" | "uppercase" => {
            if args.len() != 1 {
                Err("Ожидался 1 аргумент".into())
            } else {
                args[0].as_string().map(|s| Value::String(s.to_uppercase()))
            }
        }
        "нижний регистр" | "lowercase" => {
            if args.len() != 1 {
                Err("Ожидался 1 аргумент".into())
            } else {
                args[0].as_string().map(|s| Value::String(s.to_lowercase()))
            }
        }
        "поз" | "позиция" | "index" => {
            if args.len() != 2 {
                Err("Ожидалось 2 аргумента: поз(подстрока, строка)".into())
            } else {
                let sub = args[0].as_string()?;
                let s = args[1].as_string()?;
                let idx = s
                    .find(&sub)
                    .map(|byte_idx| s[..byte_idx].chars().count() as i64 + 1)
                    .unwrap_or(0);
                Ok(Value::Int(idx))
            }
        }
        "поз после" | "позиция после" | "index after" => {
            if args.len() != 3 {
                Err("Ожидалось 3 аргумента: поз после(от, подстрока, строка)".into())
            } else {
                let from = args[0].as_int()?.max(1) as usize;
                let sub = args[1].as_string()?;
                let s = args[2].as_string()?;
                let skip_bytes = s
                    .char_indices()
                    .nth(from - 1)
                    .map(|(b, _)| b)
                    .unwrap_or(s.len());
                let idx = s[skip_bytes..]
                    .find(&sub)
                    .map(|rel| s[..skip_bytes + rel].chars().count() as i64 + 1)
                    .unwrap_or(0);
                Ok(Value::Int(idx))
            }
        }
        "вставить" | "insert" => {
            if args.len() != 3 {
                Err("Ожидалось 3 аргумента: вставить(фрагмент, строка, позиция)".into())
            } else {
                let data = args[0].as_string()?;
                let mut s = args[1].as_string()?;
                let pos = args[2].as_int()?.max(1) as usize;
                let byte_idx = s
                    .char_indices()
                    .nth(pos - 1)
                    .map(|(b, _)| b)
                    .unwrap_or(s.len());
                s.insert_str(byte_idx, &data);
                args[1] = Value::String(s);
                Ok(Value::Void)
            }
        }
        "удалить" | "remove" => {
            if args.len() != 3 {
                Err("Ожидалось 3 аргумента: удалить(строка, начало, количество)".into())
            } else {
                let s = args[0].as_string()?;
                let start = args[1].as_int()?.max(1) as usize;
                let count = args[2].as_int()?.max(0) as usize;
                let chars: Vec<char> = s.chars().collect();
                let s_idx = (start - 1).min(chars.len());
                let e_idx = (s_idx + count).min(chars.len());
                let mut out = String::new();
                out.extend(&chars[..s_idx]);
                out.extend(&chars[e_idx..]);
                args[0] = Value::String(out);
                Ok(Value::Void)
            }
        }
        "заменить" | "replace" => {
            if args.len() != 4 {
                Err("Ожидалось 4 аргумента: заменить(строка, что, чем, все)".into())
            } else {
                let s = args[0].as_string()?;
                let pat = args[1].as_string()?;
                let data = args[2].as_string()?;
                let each = args[3].as_bool()?;
                let out = if each {
                    s.replace(&pat, &data)
                } else {
                    s.replacen(&pat, &data, 1)
                };
                args[0] = Value::String(out);
                Ok(Value::Void)
            }
        }

        _ => Err("__NOT_FOUND__".to_string()),
    }
}

fn one_int(args: &[Value], name: &str, f: impl FnOnce(i64) -> Result<Value, String>) -> Result<Value, String> {
    if args.len() != 1 {
        return Err(format!("Ожидался 1 аргумент для '{name}'"));
    }
    f(args[0].as_int()?)
}

fn one_real(args: &[Value], name: &str, f: impl FnOnce(f64) -> Result<Value, String>) -> Result<Value, String> {
    if args.len() != 1 {
        return Err(format!("Ожидался 1 аргумент для '{name}'"));
    }
    f(args[0].as_real()?)
}

fn two_int(args: &[Value], name: &str, f: impl FnOnce(i64, i64) -> Result<Value, String>) -> Result<Value, String> {
    if args.len() != 2 {
        return Err(format!("Ожидалось 2 аргумента для '{name}'"));
    }
    f(args[0].as_int()?, args[1].as_int()?)
}

fn two_real(args: &[Value], name: &str, f: impl FnOnce(f64, f64) -> Result<Value, String>) -> Result<Value, String> {
    if args.len() != 2 {
        return Err(format!("Ожидалось 2 аргумента для '{name}'"));
    }
    f(args[0].as_real()?, args[1].as_real()?)
}
