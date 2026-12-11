use kumir_core::{Color, Value};

#[derive(Debug, Clone)]
pub struct DrawSegment {
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
    pub color: Color,
}

#[derive(Debug, Clone)]
pub struct DrawText {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub text: String,
    pub color: Color,
}

#[derive(Debug, Clone)]
pub struct DrawState {
    pub x: f64,
    pub y: f64,
    pub pen_down: bool,
    pub color: Color,
    pub segments: Vec<DrawSegment>,
    pub texts: Vec<DrawText>,
}

impl Default for DrawState {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            pen_down: false,
            color: Color::rgb(0, 0, 0),
            segments: Vec::new(),
            texts: Vec::new(),
        }
    }
}

impl DrawState {
    pub fn has_method(name: &str) -> bool {
        matches!(
            name,
            "опустить перо"
                | "setup pen"
                | "поднять перо"
                | "release pen"
                | "выбрать чернила"
                | "set pen color"
                | "сместиться в точку"
                | "move to"
                | "сместиться на вектор"
                | "move by"
                | "написать"
                | "add caption"
                | "@есть отрезок в области"
                | "@is line at circle"
        )
    }

    pub fn call(&mut self, name: &str, args: &mut [Value]) -> Result<Value, String> {
        match name {
            "опустить перо" | "setup pen" => {
                self.pen_down = true;
                Ok(Value::Void)
            }
            "поднять перо" | "release pen" => {
                self.pen_down = false;
                Ok(Value::Void)
            }
            "выбрать чернила" | "set pen color" => {
                let c = args
                    .first()
                    .ok_or("Ожидался цвет")?
                    .as_color()?;
                self.color = c;
                Ok(Value::Void)
            }
            "сместиться в точку" | "move to" => {
                if args.len() != 2 {
                    return Err("Ожидалось 2 аргумента (x, y)".into());
                }
                let nx = args[0].as_real()?;
                let ny = args[1].as_real()?;
                if self.pen_down {
                    self.segments.push(DrawSegment {
                        x1: self.x,
                        y1: self.y,
                        x2: nx,
                        y2: ny,
                        color: self.color,
                    });
                }
                self.x = nx;
                self.y = ny;
                Ok(Value::Void)
            }
            "сместиться на вектор" | "move by" => {
                if args.len() != 2 {
                    return Err("Ожидалось 2 аргумента (dx, dy)".into());
                }
                let dx = args[0].as_real()?;
                let dy = args[1].as_real()?;
                let nx = self.x + dx;
                let ny = self.y + dy;
                if self.pen_down {
                    self.segments.push(DrawSegment {
                        x1: self.x,
                        y1: self.y,
                        x2: nx,
                        y2: ny,
                        color: self.color,
                    });
                }
                self.x = nx;
                self.y = ny;
                Ok(Value::Void)
            }
            "написать" | "add caption" => {
                if args.len() != 2 {
                    return Err("Ожидалось 2 аргумента (ширина, текст)".into());
                }
                let width = args[0].as_real()?;
                let text = args[1].as_string()?;
                self.texts.push(DrawText {
                    x: self.x,
                    y: self.y,
                    width,
                    text,
                    color: self.color,
                });
                Ok(Value::Void)
            }
            "@есть отрезок в области" | "@is line at circle" => {
                if args.len() != 3 {
                    return Err("Ожидалось 3 аргумента (x, y, radius)".into());
                }
                let cx = args[0].as_real()?;
                let cy = args[1].as_real()?;
                let r = args[2].as_real()?;
                let found = self.segments.iter().any(|s| dist_point_seg(cx, cy, s) <= r);
                Ok(Value::Bool(found))
            }
            _ => Err(format!("Неизвестный метод Чертежника: '{name}'")),
        }
    }
}

fn dist_point_seg(px: f64, py: f64, s: &DrawSegment) -> f64 {
    let dx = s.x2 - s.x1;
    let dy = s.y2 - s.y1;
    let len_sq = dx * dx + dy * dy;
    if len_sq == 0.0 {
        return ((px - s.x1).powi(2) + (py - s.y1).powi(2)).sqrt();
    }
    let t = (((px - s.x1) * dx + (py - s.y1) * dy) / len_sq).clamp(0.0, 1.0);
    let proj_x = s.x1 + t * dx;
    let proj_y = s.y1 + t * dy;
    ((px - proj_x).powi(2) + (py - proj_y).powi(2)).sqrt()
}
