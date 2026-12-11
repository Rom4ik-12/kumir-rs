use kumir_core::Value;

#[derive(Debug, Clone, Default)]
pub struct RobotCell {
    pub painted: bool,
    pub mark: bool,
    pub radiation: f64,
    pub temperature: i32,
    pub up_char: char,
    pub down_char: char,
    pub wall_top: bool,
    pub wall_bottom: bool,
    pub wall_left: bool,
    pub wall_right: bool,
}

#[derive(Debug, Clone)]
pub struct RobotWorld {
    pub rows: usize,
    pub cols: usize,
    pub robot_row: usize,
    pub robot_col: usize,
    pub cells: Vec<RobotCell>,
    pub crashed: Option<String>,
}

impl Default for RobotWorld {
    fn default() -> Self {
        Self::new(9, 9)
    }
}

impl RobotWorld {
    pub fn new(rows: usize, cols: usize) -> Self {
        let rows = rows.max(1);
        let cols = cols.max(1);
        let mut cells = vec![RobotCell::default(); rows * cols];
        // Outer walls
        for r in 0..rows {
            cells[r * cols].wall_left = true;
            cells[r * cols + (cols - 1)].wall_right = true;
        }
        for c in 0..cols {
            cells[c].wall_top = true;
            cells[(rows - 1) * cols + c].wall_bottom = true;
        }
        Self {
            rows,
            cols,
            robot_row: 0,
            robot_col: 0,
            cells,
            crashed: None,
        }
    }

    pub fn cell(&self, r: usize, c: usize) -> &RobotCell {
        &self.cells[r * self.cols + c]
    }

    pub fn cell_mut(&mut self, r: usize, c: usize) -> &mut RobotCell {
        &mut self.cells[r * self.cols + c]
    }

    pub fn toggle_wall_top(&mut self, r: usize, c: usize) {
        if r == 0 {
            return;
        }
        let val = !self.cell(r, c).wall_top;
        self.cell_mut(r, c).wall_top = val;
        self.cell_mut(r - 1, c).wall_bottom = val;
    }

    pub fn toggle_wall_left(&mut self, r: usize, c: usize) {
        if c == 0 {
            return;
        }
        let val = !self.cell(r, c).wall_left;
        self.cell_mut(r, c).wall_left = val;
        self.cell_mut(r, c - 1).wall_right = val;
    }

    pub fn wall_top(&self) -> bool {
        self.robot_row == 0 || self.cell(self.robot_row, self.robot_col).wall_top
    }

    pub fn wall_bottom(&self) -> bool {
        self.robot_row + 1 >= self.rows || self.cell(self.robot_row, self.robot_col).wall_bottom
    }

    pub fn wall_left(&self) -> bool {
        self.robot_col == 0 || self.cell(self.robot_row, self.robot_col).wall_left
    }

    pub fn wall_right(&self) -> bool {
        self.robot_col + 1 >= self.cols || self.cell(self.robot_row, self.robot_col).wall_right
    }

    pub fn go_up(&mut self) -> Result<(), String> {
        if self.wall_top() {
            let msg = "Робот разбился о верхнюю стену!".to_string();
            self.crashed = Some(msg.clone());
            return Err(msg);
        }
        self.robot_row -= 1;
        Ok(())
    }

    pub fn go_down(&mut self) -> Result<(), String> {
        if self.wall_bottom() {
            let msg = "Робот разбился о нижнюю стену!".to_string();
            self.crashed = Some(msg.clone());
            return Err(msg);
        }
        self.robot_row += 1;
        Ok(())
    }

    pub fn go_left(&mut self) -> Result<(), String> {
        if self.wall_left() {
            let msg = "Робот разбился о левую стену!".to_string();
            self.crashed = Some(msg.clone());
            return Err(msg);
        }
        self.robot_col -= 1;
        Ok(())
    }

    pub fn go_right(&mut self) -> Result<(), String> {
        if self.wall_right() {
            let msg = "Робот разбился о правую стену!".to_string();
            self.crashed = Some(msg.clone());
            return Err(msg);
        }
        self.robot_col += 1;
        Ok(())
    }

    pub fn paint(&mut self) {
        let r = self.robot_row;
        let c = self.robot_col;
        self.cell_mut(r, c).painted = true;
    }

    /// Parse standard Kumir `.fil` environment file
    pub fn load_fil(content: &str) -> Result<Self, String> {
        let mut lines = content
            .lines()
            .map(|l| l.trim())
            .filter(|l| !l.is_empty() && !l.starts_with(';'));

        let size_line = lines.next().ok_or("Пустой файл обстановки")?;
        let dims: Vec<usize> = size_line
            .split_whitespace()
            .filter_map(|s| s.parse().ok())
            .collect();
        if dims.len() < 2 {
            return Err("Некорректный заголовок размеров поля в .fil".into());
        }
        let (cols, rows) = (dims[0], dims[1]);
        let mut world = Self::new(rows, cols);

        let pos_line = lines.next().ok_or("Отсутствует позиция робота в .fil")?;
        let pos: Vec<usize> = pos_line
            .split_whitespace()
            .filter_map(|s| s.parse().ok())
            .collect();
        if pos.len() >= 2 {
            world.robot_col = pos[0].min(cols.saturating_sub(1));
            world.robot_row = pos[1].min(rows.saturating_sub(1));
        }

        for line in lines {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 3 {
                if let (Ok(x), Ok(y), Ok(walls)) = (
                    parts[0].parse::<usize>(),
                    parts[1].parse::<usize>(),
                    parts[2].parse::<u32>(),
                ) {
                    if x < cols && y < rows {
                        let painted = parts.get(3).and_then(|s| s.parse::<i32>().ok()).unwrap_or(0) != 0;
                        let rad = parts.get(4).and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0);
                        let temp = parts.get(5).and_then(|s| s.parse::<i32>().ok()).unwrap_or(0);
                        let cell = world.cell_mut(y, x);
                        cell.painted = painted;
                        cell.radiation = rad;
                        cell.temperature = temp;
                        // Wall bitmask in Kumir .fil: 1=left, 2=right, 4=bottom, 8=top
                        if walls & 1 != 0 {
                            cell.wall_left = true;
                            if x > 0 {
                                world.cell_mut(y, x - 1).wall_right = true;
                            }
                        }
                        if walls & 2 != 0 {
                            world.cell_mut(y, x).wall_right = true;
                            if x + 1 < cols {
                                world.cell_mut(y, x + 1).wall_left = true;
                            }
                        }
                        if walls & 4 != 0 {
                            world.cell_mut(y, x).wall_bottom = true;
                            if y + 1 < rows {
                                world.cell_mut(y + 1, x).wall_top = true;
                            }
                        }
                        if walls & 8 != 0 {
                            world.cell_mut(y, x).wall_top = true;
                            if y > 0 {
                                world.cell_mut(y - 1, x).wall_bottom = true;
                            }
                        }
                    }
                }
            }
        }

        Ok(world)
    }

    pub fn has_method(name: &str) -> bool {
        matches!(
            name,
            "вверх"
                | "go up"
                | "вниз"
                | "go down"
                | "влево"
                | "go left"
                | "вправо"
                | "go right"
                | "закрасить"
                | "do paint"
                | "сверху стена"
                | "is wall at top"
                | "снизу стена"
                | "is wall at bottom"
                | "слева стена"
                | "is wall at left"
                | "справа стена"
                | "is wall at right"
                | "сверху свободно"
                | "is free at top"
                | "снизу свободно"
                | "is free at bottom"
                | "слева свободно"
                | "is free at left"
                | "справа свободно"
                | "is free at right"
                | "клетка закрашена"
                | "is Color"
                | "клетка чистая"
                | "is Clear"
                | "радиация"
                | "radiation"
                | "температура"
                | "temperature"
                | "@@размер поля"
                | "field size"
                | "@@робот"
                | "robot pos"
                | "@@закрашена"
                | "colored"
                | "@@метка"
                | "mark"
        )
    }

    pub fn call(&mut self, name: &str, args: &mut [Value]) -> Result<Value, String> {
        match name {
            "вверх" | "go up" => {
                self.go_up()?;
                Ok(Value::Void)
            }
            "вниз" | "go down" => {
                self.go_down()?;
                Ok(Value::Void)
            }
            "влево" | "go left" => {
                self.go_left()?;
                Ok(Value::Void)
            }
            "вправо" | "go right" => {
                self.go_right()?;
                Ok(Value::Void)
            }
            "закрасить" | "do paint" => {
                self.paint();
                Ok(Value::Void)
            }
            "сверху стена" | "is wall at top" => Ok(Value::Bool(self.wall_top())),
            "снизу стена" | "is wall at bottom" => Ok(Value::Bool(self.wall_bottom())),
            "слева стена" | "is wall at left" => Ok(Value::Bool(self.wall_left())),
            "справа стена" | "is wall at right" => Ok(Value::Bool(self.wall_right())),
            "сверху свободно" | "is free at top" => Ok(Value::Bool(!self.wall_top())),
            "снизу свободно" | "is free at bottom" => Ok(Value::Bool(!self.wall_bottom())),
            "слева свободно" | "is free at left" => Ok(Value::Bool(!self.wall_left())),
            "справа свободно" | "is free at right" => Ok(Value::Bool(!self.wall_right())),
            "клетка закрашена" | "is Color" => {
                Ok(Value::Bool(self.cell(self.robot_row, self.robot_col).painted))
            }
            "клетка чистая" | "is Clear" => {
                Ok(Value::Bool(!self.cell(self.robot_row, self.robot_col).painted))
            }
            "радиация" | "radiation" => {
                Ok(Value::Real(self.cell(self.robot_row, self.robot_col).radiation))
            }
            "температура" | "temperature" => {
                Ok(Value::Int(self.cell(self.robot_row, self.robot_col).temperature as i64))
            }
            "@@размер поля" | "field size" => {
                if args.len() == 2 {
                    args[0] = Value::Int(self.rows as i64);
                    args[1] = Value::Int(self.cols as i64);
                }
                Ok(Value::Void)
            }
            "@@робот" | "robot pos" => {
                if args.len() == 2 {
                    args[0] = Value::Int(self.robot_row as i64);
                    args[1] = Value::Int(self.robot_col as i64);
                }
                Ok(Value::Void)
            }
            "@@закрашена" | "colored" => {
                let r = args.first().and_then(|v| v.as_int().ok()).unwrap_or(0) as usize;
                let c = args.get(1).and_then(|v| v.as_int().ok()).unwrap_or(0) as usize;
                let ok = r < self.rows && c < self.cols && self.cell(r, c).painted;
                Ok(Value::Bool(ok))
            }
            "@@метка" | "mark" => {
                let r = args.first().and_then(|v| v.as_int().ok()).unwrap_or(0) as usize;
                let c = args.get(1).and_then(|v| v.as_int().ok()).unwrap_or(0) as usize;
                let ok = r < self.rows && c < self.cols && self.cell(r, c).mark;
                Ok(Value::Bool(ok))
            }
            _ => Err(format!("Неизвестный метод Робота: '{name}'")),
        }
    }
}
