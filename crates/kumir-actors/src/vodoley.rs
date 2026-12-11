use kumir_core::Value;

#[derive(Debug, Clone)]
pub struct VodoleyState {
    pub cap_a: i64,
    pub cap_b: i64,
    pub cap_c: i64,
    pub a: i64,
    pub b: i64,
    pub c: i64,
    pub target: i64,
}

impl Default for VodoleyState {
    fn default() -> Self {
        Self {
            cap_a: 5,
            cap_b: 3,
            cap_c: 0,
            a: 0,
            b: 0,
            c: 0,
            target: 4,
        }
    }
}

impl VodoleyState {
    pub fn is_solved(&self) -> bool {
        self.a == self.target || self.b == self.target || (self.cap_c > 0 && self.c == self.target)
    }

    pub fn has_method(name: &str) -> bool {
        matches!(
            name,
            "наполни A"
                | "fill A"
                | "наполни B"
                | "fill B"
                | "наполни C"
                | "fill C"
                | "вылей A"
                | "empty A"
                | "вылей B"
                | "empty B"
                | "вылей C"
                | "empty C"
                | "перелей из A в B"
                | "from A to B"
                | "перелей из A в C"
                | "from A to C"
                | "перелей из B в A"
                | "from B to A"
                | "перелей из B в C"
                | "from B to C"
                | "перелей из C в A"
                | "from C to A"
                | "перелей из C в B"
                | "from C to B"
                | "размер A"
                | "size A"
                | "размер B"
                | "size B"
                | "размер C"
                | "size C"
                | "в сосуде A"
                | "in A"
                | "в сосуде B"
                | "in B"
                | "в сосуде C"
                | "in C"
                | "@решено"
                | "task complited"
        )
    }

    pub fn call(&mut self, name: &str, _args: &mut [Value]) -> Result<Value, String> {
        match name {
            "наполни A" | "fill A" => {
                self.a = self.cap_a;
                Ok(Value::Void)
            }
            "наполни B" | "fill B" => {
                self.b = self.cap_b;
                Ok(Value::Void)
            }
            "наполни C" | "fill C" => {
                self.c = self.cap_c;
                Ok(Value::Void)
            }
            "вылей A" | "empty A" => {
                self.a = 0;
                Ok(Value::Void)
            }
            "вылей B" | "empty B" => {
                self.b = 0;
                Ok(Value::Void)
            }
            "вылей C" | "empty C" => {
                self.c = 0;
                Ok(Value::Void)
            }
            "перелей из A в B" | "from A to B" => {
                let d = self.a.min(self.cap_b - self.b);
                self.a -= d;
                self.b += d;
                Ok(Value::Void)
            }
            "перелей из A в C" | "from A to C" => {
                let d = self.a.min(self.cap_c - self.c);
                self.a -= d;
                self.c += d;
                Ok(Value::Void)
            }
            "перелей из B в A" | "from B to A" => {
                let d = self.b.min(self.cap_a - self.a);
                self.b -= d;
                self.a += d;
                Ok(Value::Void)
            }
            "перелей из B в C" | "from B to C" => {
                let d = self.b.min(self.cap_c - self.c);
                self.b -= d;
                self.c += d;
                Ok(Value::Void)
            }
            "перелей из C в A" | "from C to A" => {
                let d = self.c.min(self.cap_a - self.a);
                self.c -= d;
                self.a += d;
                Ok(Value::Void)
            }
            "перелей из C в B" | "from C to B" => {
                let d = self.c.min(self.cap_b - self.b);
                self.c -= d;
                self.b += d;
                Ok(Value::Void)
            }
            "размер A" | "size A" => Ok(Value::Int(self.cap_a)),
            "размер B" | "size B" => Ok(Value::Int(self.cap_b)),
            "размер C" | "size C" => Ok(Value::Int(self.cap_c)),
            "в сосуде A" | "in A" => Ok(Value::Int(self.a)),
            "в сосуде B" | "in B" => Ok(Value::Int(self.b)),
            "в сосуде C" | "in C" => Ok(Value::Int(self.c)),
            "@решено" | "task complited" => Ok(Value::Bool(self.is_solved())),
            _ => Err(format!("Неизвестный метод Водолея: '{name}'")),
        }
    }
}
