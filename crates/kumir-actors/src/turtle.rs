use crate::draw::DrawSegment;
use kumir_core::{Color, Value};

#[derive(Debug, Clone)]
pub struct TurtleState {
    pub x: f64,
    pub y: f64,
    /// Angle in degrees: 0 = up (+Y), 90 = right (+X)
    pub angle_deg: f64,
    pub tail_down: bool,
    pub color: Color,
    pub segments: Vec<DrawSegment>,
}

impl Default for TurtleState {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            angle_deg: 0.0,
            tail_down: false,
            color: Color::rgb(0, 0, 0),
            segments: Vec::new(),
        }
    }
}

impl TurtleState {
    pub fn has_method(name: &str) -> bool {
        matches!(
            name,
            "поднять хвост"
                | "tailUp"
                | "опустить хвост"
                | "tailDown"
                | "вперед"
                | "forward"
                | "назад"
                | "back"
                | "влево"
                | "left"
                | "вправо"
                | "right"
                | "выбрать чернила"
                | "set pen color"
        )
    }

    pub fn call(&mut self, name: &str, args: &mut [Value]) -> Result<Value, String> {
        match name {
            "поднять хвост" | "tailUp" => {
                self.tail_down = false;
                Ok(Value::Void)
            }
            "опустить хвост" | "tailDown" => {
                self.tail_down = true;
                Ok(Value::Void)
            }
            "вперед" | "forward" => {
                let d = args.first().ok_or("Ожидалось расстояние")?.as_real()?;
                self.move_dist(d);
                Ok(Value::Void)
            }
            "назад" | "back" => {
                let d = args.first().ok_or("Ожидалось расстояние")?.as_real()?;
                self.move_dist(-d);
                Ok(Value::Void)
            }
            "влево" | "left" => {
                let a = args.first().ok_or("Ожидался угол")?.as_real()?;
                self.angle_deg = (self.angle_deg - a).rem_euclid(360.0);
                Ok(Value::Void)
            }
            "вправо" | "right" => {
                let a = args.first().ok_or("Ожидался угол")?.as_real()?;
                self.angle_deg = (self.angle_deg + a).rem_euclid(360.0);
                Ok(Value::Void)
            }
            "выбрать чернила" | "set pen color" => {
                let c = args.first().ok_or("Ожидался цвет")?.as_color()?;
                self.color = c;
                Ok(Value::Void)
            }
            _ => Err(format!("Неизвестный метод Черепахи: '{name}'")),
        }
    }

    fn move_dist(&mut self, dist: f64) {
        let rad = self.angle_deg.to_radians();
        let nx = self.x + dist * rad.sin();
        let ny = self.y + dist * rad.cos();
        if self.tail_down {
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
    }
}
