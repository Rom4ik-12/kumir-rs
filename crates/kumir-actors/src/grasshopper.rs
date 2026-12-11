use kumir_core::Value;
use std::collections::BTreeSet;

#[derive(Debug, Clone)]
pub struct GrasshopperState {
    pub pos: i64,
    pub step_fwd: i64,
    pub step_back: i64,
    pub painted: BTreeSet<i64>,
    pub history: Vec<(i64, i64)>,
}

impl Default for GrasshopperState {
    fn default() -> Self {
        Self {
            pos: 0,
            step_fwd: 3,
            step_back: 5,
            painted: BTreeSet::new(),
            history: Vec::new(),
        }
    }
}

impl GrasshopperState {
    pub fn has_method(name: &str) -> bool {
        matches!(
            name,
            "вперед" | "go forward" | "назад" | "go backward" | "перекрасить" | "do repaint"
        )
    }

    pub fn call(&mut self, name: &str, args: &mut [Value]) -> Result<Value, String> {
        match name {
            "вперед" | "go forward" => {
                let d = args
                    .first()
                    .map(|v| v.as_int())
                    .transpose()?
                    .unwrap_or(self.step_fwd);
                let next = self.pos + d;
                self.history.push((self.pos, next));
                self.pos = next;
                Ok(Value::Void)
            }
            "назад" | "go backward" => {
                let d = args
                    .first()
                    .map(|v| v.as_int())
                    .transpose()?
                    .unwrap_or(self.step_back);
                let next = self.pos - d;
                self.history.push((self.pos, next));
                self.pos = next;
                Ok(Value::Void)
            }
            "перекрасить" | "do repaint" => {
                if !self.painted.remove(&self.pos) {
                    self.painted.insert(self.pos);
                }
                Ok(Value::Void)
            }
            _ => Err(format!("Неизвестный метод Кузнечика: '{name}'")),
        }
    }
}
