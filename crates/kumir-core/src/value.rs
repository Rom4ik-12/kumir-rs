use crate::token::BaseType;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        let lower = name.trim().to_lowercase();
        Some(match lower.as_str() {
            "белый" | "white" => Self::rgb(255, 255, 255),
            "черный" | "чёрный" | "black" => Self::rgb(0, 0, 0),
            "серый" | "gray" | "grey" => Self::rgb(128, 128, 128),
            "красный" | "red" => Self::rgb(255, 0, 0),
            "зеленый" | "зелёный" | "green" => Self::rgb(0, 128, 0),
            "синий" | "blue" => Self::rgb(0, 0, 255),
            "голубой" | "cyan" | "aqua" => Self::rgb(0, 255, 255),
            "желтый" | "жёлтый" | "yellow" => Self::rgb(255, 255, 0),
            "оранжевый" | "orange" => Self::rgb(255, 165, 0),
            "фиолетовый" | "purple" | "violet" => Self::rgb(128, 0, 128),
            "розовый" | "pink" => Self::rgb(255, 192, 203),
            "коричневый" | "brown" => Self::rgb(165, 42, 42),
            "малиновый" | "magenta" => Self::rgb(255, 0, 255),
            "темно-красный" | "тёмно-красный" | "darkred" => Self::rgb(139, 0, 0),
            "темно-зеленый" | "тёмно-зелёный" | "darkgreen" => Self::rgb(0, 100, 0),
            "темно-синий" | "тёмно-синий" | "darkblue" => Self::rgb(0, 0, 139),
            "светло-серый" | "lightgray" => Self::rgb(211, 211, 211),
            "прозрачный" | "transparent" => Self::rgba(0, 0, 0, 0),
            _ => {
                if let Some(hex) = lower.strip_prefix('#') {
                    if hex.len() == 6 {
                        let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                        let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                        let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                        return Some(Self::rgb(r, g, b));
                    } else if hex.len() == 8 {
                        let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                        let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                        let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                        let a = u8::from_str_radix(&hex[6..8], 16).ok()?;
                        return Some(Self::rgba(r, g, b, a));
                    }
                }
                return None;
            }
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct KumirArray {
    pub base: BaseType,
    pub bounds: Vec<(i64, i64)>,
    pub data: Vec<Value>,
}

impl KumirArray {
    pub fn new(base: BaseType, bounds: Vec<(i64, i64)>) -> Result<Self, String> {
        let mut total: usize = 1;
        for (low, high) in &bounds {
            if high < low {
                return Err(format!("Некорректные границы массива [{low}:{high}]"));
            }
            let len = (high - low + 1) as usize;
            total = total
                .checked_mul(len)
                .ok_or_else(|| "Слишком большой размер массива".to_string())?;
        }
        let default_val = Value::default_for(base);
        Ok(Self {
            base,
            bounds,
            data: vec![default_val; total],
        })
    }

    pub fn flat_index(&self, indices: &[i64]) -> Result<usize, String> {
        if indices.len() != self.bounds.len() {
            return Err(format!(
                "Ожидалось {} индексов, передано {}",
                self.bounds.len(),
                indices.len()
            ));
        }
        let mut offset = 0usize;
        let mut stride = 1usize;
        for (idx, (low, high)) in indices.iter().zip(self.bounds.iter()).rev() {
            if idx < low || idx > high {
                return Err(format!(
                    "Индекс {idx} вне границ массива [{low}:{high}]"
                ));
            }
            let pos = (idx - low) as usize;
            offset += pos * stride;
            stride *= (high - low + 1) as usize;
        }
        Ok(offset)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Int(i64),
    Real(f64),
    Char(char),
    String(String),
    Bool(bool),
    Color(Color),
    Array(KumirArray),
    Void,
}

impl Value {
    pub fn default_for(base: BaseType) -> Self {
        match base {
            BaseType::Int => Value::Int(0),
            BaseType::Real => Value::Real(0.0),
            BaseType::Char => Value::Char(' '),
            BaseType::String => Value::String(String::new()),
            BaseType::Bool => Value::Bool(false),
            BaseType::Color => Value::Color(Color::rgb(0, 0, 0)),
            BaseType::File => Value::Int(0),
        }
    }

    pub fn as_int(&self) -> Result<i64, String> {
        match self {
            Value::Int(i) => Ok(*i),
            _ => Err(format!("Ожидалось целое значение, получено: {self}")),
        }
    }

    pub fn as_real(&self) -> Result<f64, String> {
        match self {
            Value::Real(r) => Ok(*r),
            Value::Int(i) => Ok(*i as f64),
            _ => Err(format!("Ожидалось вещественное значение, получено: {self}")),
        }
    }

    pub fn as_bool(&self) -> Result<bool, String> {
        match self {
            Value::Bool(b) => Ok(*b),
            _ => Err(format!("Ожидалось логическое значение, получено: {self}")),
        }
    }

    pub fn as_string(&self) -> Result<String, String> {
        match self {
            Value::String(s) => Ok(s.clone()),
            Value::Char(c) => Ok(c.to_string()),
            _ => Err(format!("Ожидалась строка, получено: {self}")),
        }
    }

    pub fn as_color(&self) -> Result<Color, String> {
        match self {
            Value::Color(c) => Ok(*c),
            Value::String(s) => Color::from_name(s)
                .ok_or_else(|| format!("Неизвестный цвет: '{s}'")),
            _ => Err(format!("Ожидался цвет, получено: {self}")),
        }
    }

    pub fn convert_to(&self, target: BaseType) -> Result<Value, String> {
        match (self, target) {
            (Value::Int(i), BaseType::Int) => Ok(Value::Int(*i)),
            (Value::Int(i), BaseType::Real) => Ok(Value::Real(*i as f64)),
            (Value::Real(r), BaseType::Real) => Ok(Value::Real(*r)),
            (Value::Char(c), BaseType::Char) => Ok(Value::Char(*c)),
            (Value::Char(c), BaseType::String) => Ok(Value::String(c.to_string())),
            (Value::String(s), BaseType::String) => Ok(Value::String(s.clone())),
            (Value::String(s), BaseType::Char) => {
                let mut chars = s.chars();
                match (chars.next(), chars.next()) {
                    (Some(c), None) => Ok(Value::Char(c)),
                    _ => Err(format!("Невозможно преобразовать строку '{s}' в символ")),
                }
            }
            (Value::Bool(b), BaseType::Bool) => Ok(Value::Bool(*b)),
            (Value::Color(c), BaseType::Color) => Ok(Value::Color(*c)),
            (Value::String(s), BaseType::Color) => {
                let c = Color::from_name(s)
                    .ok_or_else(|| format!("Неизвестный цвет: '{s}'"))?;
                Ok(Value::Color(c))
            }
            _ => Err(format!("Несовместимые типы: нельзя присвоить {self} переменной типа {target}")),
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Int(i) => write!(f, "{i}"),
            Value::Real(r) => {
                if r.fract() == 0.0 && r.abs() < 1e15 {
                    write!(f, "{r}")
                } else {
                    write!(f, "{r}")
                }
            }
            Value::Char(c) => write!(f, "{c}"),
            Value::String(s) => write!(f, "{s}"),
            Value::Bool(b) => write!(f, "{}", if *b { "да" } else { "нет" }),
            Value::Color(c) => write!(f, "#{:02X}{:02X}{:02X}", c.r, c.g, c.b),
            Value::Array(_) => write!(f, "<таблица>"),
            Value::Void => write!(f, "<пусто>"),
        }
    }
}
