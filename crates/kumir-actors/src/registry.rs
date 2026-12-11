use crate::{
    draw::DrawState, grasshopper::GrasshopperState, painter::PainterState, robot::RobotWorld,
    turtle::TurtleState, vodoley::VodoleyState,
};
use kumir_core::{ActorHost, Value};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActorKind {
    Robot,
    Draw,
    Turtle,
    Grasshopper,
    Vodoley,
    Painter,
}

impl ActorKind {
    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim().to_lowercase().as_str() {
            "робот" | "robot" => Some(Self::Robot),
            "чертежник" | "чертёжник" | "draw" => Some(Self::Draw),
            "черепаха" | "turtle" => Some(Self::Turtle),
            "кузнечик" | "grasshopper" => Some(Self::Grasshopper),
            "водолей" | "vodoley" => Some(Self::Vodoley),
            "рисовать" | "рисователь" | "painter" => Some(Self::Painter),
            _ => None,
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            Self::Robot => "Робот",
            Self::Draw => "Чертёжник",
            Self::Turtle => "Черепаха",
            Self::Grasshopper => "Кузнечик",
            Self::Vodoley => "Водолей",
            Self::Painter => "Рисователь",
        }
    }
}

#[derive(Debug, Default)]
pub struct ActorSystem {
    pub active: Vec<ActorKind>,
    pub robot: RobotWorld,
    pub draw: DrawState,
    pub turtle: TurtleState,
    pub grasshopper: GrasshopperState,
    pub vodoley: VodoleyState,
    pub painter: PainterState,
}

impl ActorSystem {
    pub fn reset_execution_state(&mut self) {
        self.robot.crashed = None;
        self.draw = DrawState::default();
        self.turtle = TurtleState::default();
        self.grasshopper = GrasshopperState::default();
        self.vodoley.a = 0;
        self.vodoley.b = 0;
        self.vodoley.c = 0;
        self.painter = PainterState::default();
        self.active.clear();
    }
}

pub struct SharedActorHost {
    pub system: Arc<Mutex<ActorSystem>>,
}

impl SharedActorHost {
    pub fn new(system: Arc<Mutex<ActorSystem>>) -> Self {
        Self { system }
    }
}

impl ActorHost for SharedActorHost {
    fn use_module(&mut self, name: &str) -> Result<(), String> {
        if let Some(kind) = ActorKind::from_name(name) {
            let mut sys = self.system.lock().unwrap();
            if !sys.active.contains(&kind) {
                sys.active.push(kind);
            }
            Ok(())
        } else if matches!(name.trim().to_lowercase().as_str(), "_цветник" | "_colorer" | "файлы" | "files" | "строки" | "strings") {
            Ok(())
        } else {
            Err(format!("Неизвестный исполнитель '{name}'"))
        }
    }

    fn has_method(&self, name: &str) -> bool {
        let sys = self.system.lock().unwrap();
        for kind in &sys.active {
            let matched = match kind {
                ActorKind::Robot => RobotWorld::has_method(name),
                ActorKind::Draw => DrawState::has_method(name),
                ActorKind::Turtle => TurtleState::has_method(name),
                ActorKind::Grasshopper => GrasshopperState::has_method(name),
                ActorKind::Vodoley => VodoleyState::has_method(name),
                ActorKind::Painter => PainterState::has_method(name),
            };
            if matched {
                return true;
            }
        }
        // Also allow Painter color helpers globally if Painter is used or as colorer
        PainterState::has_method(name) && matches!(name, "RGB" | "RGBA" | "HSV" | "HSVA" | "HSL" | "HSLA" | "CMYK" | "CMYKA")
    }

    fn call_method(&mut self, name: &str, args: &mut [Value]) -> Result<Value, String> {
        let mut sys = self.system.lock().unwrap();
        // Dispatch to active actors in reverse order (most recently `использовать` wins on name collisions like `вперед`)
        let active = sys.active.clone();
        for kind in active.into_iter().rev() {
            match kind {
                ActorKind::Robot if RobotWorld::has_method(name) => {
                    return sys.robot.call(name, args);
                }
                ActorKind::Draw if DrawState::has_method(name) => {
                    return sys.draw.call(name, args);
                }
                ActorKind::Turtle if TurtleState::has_method(name) => {
                    return sys.turtle.call(name, args);
                }
                ActorKind::Grasshopper if GrasshopperState::has_method(name) => {
                    return sys.grasshopper.call(name, args);
                }
                ActorKind::Vodoley if VodoleyState::has_method(name) => {
                    return sys.vodoley.call(name, args);
                }
                ActorKind::Painter if PainterState::has_method(name) => {
                    return sys.painter.call(name, args);
                }
                _ => {}
            }
        }
        if matches!(name, "RGB" | "RGBA" | "HSV" | "HSVA" | "HSL" | "HSLA" | "CMYK" | "CMYKA") {
            return sys.painter.call(name, args);
        }
        Err(format!("Неизвестный метод исполнителя: '{name}'"))
    }
}
