use kumir_core::{Color, Value};
use std::collections::VecDeque;

#[derive(Debug, Clone)]
pub struct PainterState {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>,
    pub cursor_x: i64,
    pub cursor_y: i64,
    pub pen_width: i32,
    pub pen_color: Color,
    pub brush_color: Option<Color>,
    pub version: u64,
}

impl Default for PainterState {
    fn default() -> Self {
        Self::new_page(400, 300, Color::rgb(255, 255, 255))
    }
}

impl PainterState {
    pub fn new_page(width: usize, height: usize, bg: Color) -> Self {
        let w = width.clamp(1, 2048);
        let h = height.clamp(1, 2048);
        let mut pixels = vec![0u8; w * h * 4];
        for chunk in pixels.chunks_exact_mut(4) {
            chunk[0] = bg.r;
            chunk[1] = bg.g;
            chunk[2] = bg.b;
            chunk[3] = bg.a;
        }
        Self {
            width: w,
            height: h,
            pixels,
            cursor_x: 0,
            cursor_y: 0,
            pen_width: 1,
            pen_color: Color::rgb(0, 0, 0),
            brush_color: None,
            version: 1,
        }
    }

    pub fn set_pixel(&mut self, x: i64, y: i64, c: Color) {
        if x < 0 || y < 0 || (x as usize) >= self.width || (y as usize) >= self.height {
            return;
        }
        let idx = ((y as usize) * self.width + (x as usize)) * 4;
        if c.a == 255 {
            self.pixels[idx] = c.r;
            self.pixels[idx + 1] = c.g;
            self.pixels[idx + 2] = c.b;
            self.pixels[idx + 3] = 255;
        } else if c.a > 0 {
            let a = c.a as f32 / 255.0;
            let inv = 1.0 - a;
            self.pixels[idx] = (c.r as f32 * a + self.pixels[idx] as f32 * inv) as u8;
            self.pixels[idx + 1] = (c.g as f32 * a + self.pixels[idx + 1] as f32 * inv) as u8;
            self.pixels[idx + 2] = (c.b as f32 * a + self.pixels[idx + 2] as f32 * inv) as u8;
            self.pixels[idx + 3] = 255;
        }
    }

    pub fn get_pixel(&self, x: i64, y: i64) -> Color {
        if x < 0 || y < 0 || (x as usize) >= self.width || (y as usize) >= self.height {
            return Color::rgba(0, 0, 0, 0);
        }
        let idx = ((y as usize) * self.width + (x as usize)) * 4;
        Color::rgba(
            self.pixels[idx],
            self.pixels[idx + 1],
            self.pixels[idx + 2],
            self.pixels[idx + 3],
        )
    }

    fn draw_thick_point(&mut self, x: i64, y: i64, c: Color) {
        let r = (self.pen_width - 1) / 2;
        if r <= 0 {
            self.set_pixel(x, y, c);
            return;
        }
        for dy in -r..=r {
            for dx in -r..=r {
                if dx * dx + dy * dy <= r * r + r {
                    self.set_pixel(x + dx as i64, y + dy as i64, c);
                }
            }
        }
    }

    pub fn draw_line(&mut self, x0: i64, y0: i64, x1: i64, y1: i64) {
        let mut x = x0;
        let mut y = y0;
        let dx = (x1 - x0).abs();
        let dy = -(y1 - y0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;

        loop {
            self.draw_thick_point(x, y, self.pen_color);
            if x == x1 && y == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x += sx;
            }
            if e2 <= dx {
                err += dx;
                y += sy;
            }
        }
        self.version += 1;
    }

    pub fn draw_rect(&mut self, x0: i64, y0: i64, x1: i64, y1: i64) {
        let min_x = x0.min(x1);
        let max_x = x0.max(x1);
        let min_y = y0.min(y1);
        let max_y = y0.max(y1);
        if let Some(brush) = self.brush_color {
            for y in min_y..=max_y {
                for x in min_x..=max_x {
                    self.set_pixel(x, y, brush);
                }
            }
        }
        if self.pen_width > 0 {
            self.draw_line(min_x, min_y, max_x, min_y);
            self.draw_line(max_x, min_y, max_x, max_y);
            self.draw_line(max_x, max_y, min_x, max_y);
            self.draw_line(min_x, max_y, min_x, min_y);
        }
        self.version += 1;
    }

    pub fn draw_ellipse(&mut self, cx: i64, cy: i64, rx: i64, ry: i64) {
        let rx = rx.abs();
        let ry = ry.abs();
        if let Some(brush) = self.brush_color {
            if rx > 0 && ry > 0 {
                let rx2 = (rx * rx) as f64;
                let ry2 = (ry * ry) as f64;
                for dy in -ry..=ry {
                    for dx in -rx..=rx {
                        if (dx as f64).powi(2) / rx2 + (dy as f64).powi(2) / ry2 <= 1.0 {
                            self.set_pixel(cx + dx, cy + dy, brush);
                        }
                    }
                }
            }
        }
        if self.pen_width > 0 && rx > 0 && ry > 0 {
            let steps = ((rx.max(ry) as f64) * 6.5).max(32.0) as usize;
            let mut px = cx + rx;
            let mut py = cy;
            for i in 1..=steps {
                let ang = (i as f64) * std::f64::consts::TAU / (steps as f64);
                let nx = cx + (rx as f64 * ang.cos()).round() as i64;
                let ny = cy + (ry as f64 * ang.sin()).round() as i64;
                self.draw_line(px, py, nx, ny);
                px = nx;
                py = ny;
            }
        }
        self.version += 1;
    }

    pub fn flood_fill(&mut self, sx: i64, sy: i64) {
        let Some(fill) = self.brush_color else {
            return;
        };
        if sx < 0 || sy < 0 || (sx as usize) >= self.width || (sy as usize) >= self.height {
            return;
        }
        let target = self.get_pixel(sx, sy);
        if target == fill {
            return;
        }
        let mut q = VecDeque::new();
        q.push_back((sx, sy));
        while let Some((x, y)) = q.pop_front() {
            if x < 0 || y < 0 || (x as usize) >= self.width || (y as usize) >= self.height {
                continue;
            }
            if self.get_pixel(x, y) != target {
                continue;
            }
            self.set_pixel(x, y, fill);
            q.push_back((x + 1, y));
            q.push_back((x - 1, y));
            q.push_back((x, y + 1));
            q.push_back((x, y - 1));
        }
        self.version += 1;
    }

    pub fn has_method(name: &str) -> bool {
        matches!(
            name,
            "новый лист"
                | "new page"
                | "ширина листа"
                | "page width"
                | "высота листа"
                | "page height"
                | "центр x"
                | "center x"
                | "центр y"
                | "center y"
                | "в точку"
                | "move to"
                | "линия"
                | "line"
                | "линия в точку"
                | "line to"
                | "прямоугольник"
                | "rectangle"
                | "окружность"
                | "circle"
                | "эллипс"
                | "ellipse"
                | "пиксель"
                | "point"
                | "залить"
                | "fill"
                | "перо"
                | "set pen"
                | "кисть"
                | "set brush"
                | "убрать кисть"
                | "unset brush"
                | "значение в точке"
                | "point sample"
                | "RGB"
                | "RGBA"
                | "HSV"
                | "HSVA"
                | "HSL"
                | "HSLA"
                | "CMYK"
                | "CMYKA"
                | "разложить в RGB"
                | "split to RGB"
        )
    }

    pub fn call(&mut self, name: &str, args: &mut [Value]) -> Result<Value, String> {
        match name {
            "новый лист" | "new page" => {
                if args.len() != 3 {
                    return Err("Ожидалось 3 аргумента: ширина, высота, фон".into());
                }
                let w = args[0].as_int()?.max(1) as usize;
                let h = args[1].as_int()?.max(1) as usize;
                let bg = args[2].as_color()?;
                *self = Self::new_page(w, h, bg);
                Ok(Value::Void)
            }
            "ширина листа" | "page width" => Ok(Value::Int(self.width as i64)),
            "высота листа" | "page height" => Ok(Value::Int(self.height as i64)),
            "центр x" | "center x" => Ok(Value::Int((self.width / 2) as i64)),
            "центр y" | "center y" => Ok(Value::Int((self.height / 2) as i64)),
            "в точку" | "move to" => {
                if args.len() != 2 {
                    return Err("Ожидалось 2 аргумента (x, y)".into());
                }
                self.cursor_x = args[0].as_int()?;
                self.cursor_y = args[1].as_int()?;
                Ok(Value::Void)
            }
            "линия" | "line" => {
                if args.len() != 4 {
                    return Err("Ожидалось 4 аргумента (x0, y0, x, y)".into());
                }
                let x0 = args[0].as_int()?;
                let y0 = args[1].as_int()?;
                let x1 = args[2].as_int()?;
                let y1 = args[3].as_int()?;
                self.draw_line(x0, y0, x1, y1);
                self.cursor_x = x1;
                self.cursor_y = y1;
                Ok(Value::Void)
            }
            "линия в точку" | "line to" => {
                if args.len() != 2 {
                    return Err("Ожидалось 2 аргумента (x, y)".into());
                }
                let x1 = args[0].as_int()?;
                let y1 = args[1].as_int()?;
                self.draw_line(self.cursor_x, self.cursor_y, x1, y1);
                self.cursor_x = x1;
                self.cursor_y = y1;
                Ok(Value::Void)
            }
            "прямоугольник" | "rectangle" => {
                if args.len() != 4 {
                    return Err("Ожидалось 4 аргумента (x0, y0, x, y)".into());
                }
                self.draw_rect(
                    args[0].as_int()?,
                    args[1].as_int()?,
                    args[2].as_int()?,
                    args[3].as_int()?,
                );
                Ok(Value::Void)
            }
            "окружность" | "circle" => {
                if args.len() != 3 {
                    return Err("Ожидалось 3 аргумента (x, y, r)".into());
                }
                let r = args[2].as_int()?;
                self.draw_ellipse(args[0].as_int()?, args[1].as_int()?, r, r);
                Ok(Value::Void)
            }
            "эллипс" | "ellipse" => {
                if args.len() != 4 {
                    return Err("Ожидалось 4 аргумента (x, y, r1, r2)".into());
                }
                self.draw_ellipse(
                    args[0].as_int()?,
                    args[1].as_int()?,
                    args[2].as_int()?,
                    args[3].as_int()?,
                );
                Ok(Value::Void)
            }
            "пиксель" | "point" => {
                if args.len() != 3 {
                    return Err("Ожидалось 3 аргумента (x, y, цвет)".into());
                }
                let x = args[0].as_int()?;
                let y = args[1].as_int()?;
                let c = args[2].as_color()?;
                self.set_pixel(x, y, c);
                self.version += 1;
                Ok(Value::Void)
            }
            "залить" | "fill" => {
                if args.len() != 2 {
                    return Err("Ожидалось 2 аргумента (x, y)".into());
                }
                self.flood_fill(args[0].as_int()?, args[1].as_int()?);
                Ok(Value::Void)
            }
            "перо" | "set pen" => {
                if args.len() != 2 {
                    return Err("Ожидалось 2 аргумента (толщина, цвет)".into());
                }
                self.pen_width = args[0].as_int()?.max(0) as i32;
                self.pen_color = args[1].as_color()?;
                Ok(Value::Void)
            }
            "кисть" | "set brush" => {
                self.brush_color = Some(args.first().ok_or("Ожидался цвет")?.as_color()?);
                Ok(Value::Void)
            }
            "убрать кисть" | "unset brush" => {
                self.brush_color = None;
                Ok(Value::Void)
            }
            "значение в точке" | "point sample" => {
                if args.len() != 2 {
                    return Err("Ожидалось 2 аргумента (x, y)".into());
                }
                Ok(Value::Color(
                    self.get_pixel(args[0].as_int()?, args[1].as_int()?),
                ))
            }
            "RGB" => {
                if args.len() != 3 {
                    return Err("RGB(r, g, b)".into());
                }
                Ok(Value::Color(Color::rgb(
                    args[0].as_int()?.clamp(0, 255) as u8,
                    args[1].as_int()?.clamp(0, 255) as u8,
                    args[2].as_int()?.clamp(0, 255) as u8,
                )))
            }
            "RGBA" => {
                if args.len() != 4 {
                    return Err("RGBA(r, g, b, a)".into());
                }
                Ok(Value::Color(Color::rgba(
                    args[0].as_int()?.clamp(0, 255) as u8,
                    args[1].as_int()?.clamp(0, 255) as u8,
                    args[2].as_int()?.clamp(0, 255) as u8,
                    args[3].as_int()?.clamp(0, 255) as u8,
                )))
            }
            "разложить в RGB" | "split to RGB" => {
                if args.len() != 4 {
                    return Err("разложить в RGB(цвет, r, g, b)".into());
                }
                let c = args[0].as_color()?;
                args[1] = Value::Int(c.r as i64);
                args[2] = Value::Int(c.g as i64);
                args[3] = Value::Int(c.b as i64);
                Ok(Value::Void)
            }
            "HSV" | "HSVA" => {
                let h = args.first().ok_or("H")?.as_int()?.rem_euclid(360) as f64;
                let s = args.get(1).ok_or("S")?.as_int()?.clamp(0, 100) as f64 / 100.0;
                let v = args.get(2).ok_or("V")?.as_int()?.clamp(0, 100) as f64 / 100.0;
                let a = args.get(3).and_then(|x| x.as_int().ok()).unwrap_or(255).clamp(0, 255) as u8;
                let (r, g, b) = hsv_to_rgb(h, s, v);
                Ok(Value::Color(Color::rgba(r, g, b, a)))
            }
            "HSL" | "HSLA" => {
                let h = args.first().ok_or("H")?.as_int()?.rem_euclid(360) as f64;
                let s = args.get(1).ok_or("S")?.as_int()?.clamp(0, 100) as f64 / 100.0;
                let l = args.get(2).ok_or("L")?.as_int()?.clamp(0, 100) as f64 / 100.0;
                let a = args.get(3).and_then(|x| x.as_int().ok()).unwrap_or(255).clamp(0, 255) as u8;
                let (r, g, b) = hsl_to_rgb(h, s, l);
                Ok(Value::Color(Color::rgba(r, g, b, a)))
            }
            "CMYK" | "CMYKA" => {
                let c = args.first().ok_or("C")?.as_int()?.clamp(0, 100) as f64 / 100.0;
                let m = args.get(1).ok_or("M")?.as_int()?.clamp(0, 100) as f64 / 100.0;
                let y = args.get(2).ok_or("Y")?.as_int()?.clamp(0, 100) as f64 / 100.0;
                let k = args.get(3).ok_or("K")?.as_int()?.clamp(0, 100) as f64 / 100.0;
                let a = args.get(4).and_then(|x| x.as_int().ok()).unwrap_or(255).clamp(0, 255) as u8;
                let r = ((1.0 - c) * (1.0 - k) * 255.0).round() as u8;
                let g = ((1.0 - m) * (1.0 - k) * 255.0).round() as u8;
                let b = ((1.0 - y) * (1.0 - k) * 255.0).round() as u8;
                Ok(Value::Color(Color::rgba(r, g, b, a)))
            }
            _ => Err(format!("Неизвестный метод Рисователя: '{name}'")),
        }
    }
}

fn hsv_to_rgb(h: f64, s: f64, v: f64) -> (u8, u8, u8) {
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let (r, g, b) = if h < 60.0 {
        (c, x, 0.0)
    } else if h < 120.0 {
        (x, c, 0.0)
    } else if h < 180.0 {
        (0.0, c, x)
    } else if h < 240.0 {
        (0.0, x, c)
    } else if h < 300.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };
    (
        ((r + m) * 255.0).round() as u8,
        ((g + m) * 255.0).round() as u8,
        ((b + m) * 255.0).round() as u8,
    )
}

fn hsl_to_rgb(h: f64, s: f64, l: f64) -> (u8, u8, u8) {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = l - c / 2.0;
    let (r, g, b) = if h < 60.0 {
        (c, x, 0.0)
    } else if h < 120.0 {
        (x, c, 0.0)
    } else if h < 180.0 {
        (0.0, c, x)
    } else if h < 240.0 {
        (0.0, x, c)
    } else if h < 300.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };
    (
        ((r + m) * 255.0).round() as u8,
        ((g + m) * 255.0).round() as u8,
        ((b + m) * 255.0).round() as u8,
    )
}
