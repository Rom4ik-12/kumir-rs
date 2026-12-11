use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Vec2};
use kumir_actors::{
    draw::{DrawSegment, DrawState},
    grasshopper::GrasshopperState,
    painter::PainterState,
    robot::RobotWorld,
    turtle::TurtleState,
    vodoley::VodoleyState,
};

#[derive(Debug, Clone)]
pub struct CanvasCamera {
    /// Pixels per world unit
    pub scale: f32,
    /// Pan offset in screen pixels from rect.center()
    pub pan: Vec2,
}

impl Default for CanvasCamera {
    fn default() -> Self {
        Self {
            scale: 20.0,
            pan: Vec2::ZERO,
        }
    }
}

impl CanvasCamera {
    pub fn fit_bounds(&mut self, rect: Rect, segments: &[DrawSegment], cur_x: f64, cur_y: f64) {
        let mut min_x = cur_x;
        let mut max_x = cur_x;
        let mut min_y = cur_y;
        let mut max_y = cur_y;
        for s in segments {
            min_x = min_x.min(s.x1).min(s.x2);
            max_x = max_x.max(s.x1).max(s.x2);
            min_y = min_y.min(s.y1).min(s.y2);
            max_y = max_y.max(s.y1).max(s.y2);
        }
        let w = (max_x - min_x).max(2.0) as f32;
        let h = (max_y - min_y).max(2.0) as f32;
        let pad = 0.82;
        self.scale = ((rect.width() * pad) / w)
            .min((rect.height() * pad) / h)
            .clamp(0.2, 500.0);
        let cx = ((min_x + max_x) * 0.5) as f32;
        let cy = ((min_y + max_y) * 0.5) as f32;
        self.pan = Vec2::new(-cx * self.scale, cy * self.scale);
    }

    fn handle_interaction(&mut self, ui: &egui::Ui, rect: Rect, response: &egui::Response) {
        if response.dragged() {
            self.pan += response.drag_delta();
        }
        if response.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll.abs() > 0.0 {
                let factor = (1.0 + scroll * 0.002).clamp(0.7, 1.4);
                let old_scale = self.scale;
                self.scale = (self.scale * factor).clamp(0.2, 500.0);
                let ratio = self.scale / old_scale;
                if let Some(pointer) = ui.input(|i| i.pointer.hover_pos()) {
                    let rel = pointer - rect.center();
                    self.pan = rel - (rel - self.pan) * ratio;
                }
            }
        }
    }

    fn draw_grid(&self, painter: &egui::Painter, rect: Rect) {
        let origin = rect.center() + self.pan;
        // Choose grid step in world units so grid lines are ~30-80px apart
        let raw_step = 45.0 / self.scale;
        let pow10 = 10.0_f32.powf(raw_step.log10().floor());
        let step = if raw_step / pow10 < 2.0 {
            pow10
        } else if raw_step / pow10 < 5.0 {
            pow10 * 2.0
        } else {
            pow10 * 5.0
        };

        let world_min_x = (rect.min.x - origin.x) / self.scale;
        let world_max_x = (rect.max.x - origin.x) / self.scale;
        let world_min_y = (origin.y - rect.max.y) / self.scale;
        let world_max_y = (origin.y - rect.min.y) / self.scale;

        let grid_col = Color32::from_rgb(130, 200, 130);
        let ix0 = (world_min_x / step).floor() as i64;
        let ix1 = (world_max_x / step).ceil() as i64;
        for ix in ix0..=ix1 {
            let sx = origin.x + (ix as f32) * step * self.scale;
            painter.line_segment(
                [Pos2::new(sx, rect.min.y), Pos2::new(sx, rect.max.y)],
                Stroke::new(1.0_f32, grid_col),
            );
        }

        let iy0 = (world_min_y / step).floor() as i64;
        let iy1 = (world_max_y / step).ceil() as i64;
        for iy in iy0..=iy1 {
            let sy = origin.y - (iy as f32) * step * self.scale;
            painter.line_segment(
                [Pos2::new(rect.min.x, sy), Pos2::new(rect.max.x, sy)],
                Stroke::new(1.0_f32, grid_col),
            );
        }

        let axis_col = Color32::from_rgb(120, 120, 0);
        if origin.y >= rect.min.y && origin.y <= rect.max.y {
            painter.line_segment(
                [Pos2::new(rect.min.x, origin.y), Pos2::new(rect.max.x, origin.y)],
                Stroke::new(2.0_f32, axis_col),
            );
        }
        if origin.x >= rect.min.x && origin.x <= rect.max.x {
            painter.line_segment(
                [Pos2::new(origin.x, rect.min.y), Pos2::new(origin.x, rect.max.y)],
                Stroke::new(2.0_f32, axis_col),
            );
        }
    }
}

fn to_color32(c: kumir_core::Color) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a)
}

pub fn draw_robot_view(ui: &mut egui::Ui, world: &mut RobotWorld, editable: bool) {
    ui.horizontal(|ui| {
        if ui.button("Очистить").clicked() && editable {
            let (r, c) = (world.rows, world.cols);
            *world = RobotWorld::new(r, c);
        }
        if ui.button("Размер +").clicked() && editable && world.rows < 20 {
            *world = RobotWorld::new(world.rows + 1, world.cols + 1);
        }
        if ui.button("Размер -").clicked() && editable && world.rows > 3 {
            *world = RobotWorld::new(world.rows - 1, world.cols - 1);
        }
        if ui.button("Загрузить .fil").clicked() && editable {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("Kumir Environment", &["fil"])
                .pick_file()
            {
                if let Ok(content) = std::fs::read_to_string(path) {
                    if let Ok(loaded) = RobotWorld::load_fil(&content) {
                        *world = loaded;
                    }
                }
            }
        }
    });

    if let Some(err) = &world.crashed {
        ui.colored_label(Color32::RED, format!("⚠ {err}"));
    }
    if editable {
        ui.small("ЛКМ — закрасить, ПКМ — переместить Робота, Shift+ЛКМ — стена");
    }

    let avail = ui.available_size();
    let side = avail.x.min(avail.y - 60.0).max(180.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::click());
    let painter = ui.painter_at(rect);

    let cell_w = rect.width() / world.cols as f32;
    let cell_h = rect.height() / world.rows as f32;

    let bg_normal = Color32::from_rgb(40, 150, 40);
    let bg_painted = Color32::from_rgb(147, 112, 219);
    let grid_color = Color32::from_rgb(200, 200, 0);
    let wall_color = Color32::from_rgb(255, 220, 40);

    for r in 0..world.rows {
        for c in 0..world.cols {
            let cell = world.cell(r, c);
            let cr = Rect::from_min_size(
                Pos2::new(rect.min.x + c as f32 * cell_w, rect.min.y + r as f32 * cell_h),
                Vec2::new(cell_w, cell_h),
            );
            painter.rect_filled(cr, 0.0, if cell.painted { bg_painted } else { bg_normal });
            painter.rect_stroke(
                cr,
                0.0,
                Stroke::new(1.0, grid_color),
                egui::StrokeKind::Inside,
            );

            if cell.wall_top {
                painter.line_segment([cr.left_top(), cr.right_top()], Stroke::new(4.0, wall_color));
            }
            if cell.wall_bottom {
                painter.line_segment(
                    [cr.left_bottom(), cr.right_bottom()],
                    Stroke::new(4.0, wall_color),
                );
            }
            if cell.wall_left {
                painter.line_segment(
                    [cr.left_top(), cr.left_bottom()],
                    Stroke::new(4.0, wall_color),
                );
            }
            if cell.wall_right {
                painter.line_segment(
                    [cr.right_top(), cr.right_bottom()],
                    Stroke::new(4.0, wall_color),
                );
            }
        }
    }

    // Draw Robot
    let r_center = Pos2::new(
        rect.min.x + (world.robot_col as f32 + 0.5) * cell_w,
        rect.min.y + (world.robot_row as f32 + 0.5) * cell_h,
    );
    let rad = cell_w.min(cell_h) * 0.3;
    let diamond = vec![
        Pos2::new(r_center.x, r_center.y - rad),
        Pos2::new(r_center.x + rad, r_center.y),
        Pos2::new(r_center.x, r_center.y + rad),
        Pos2::new(r_center.x - rad, r_center.y),
    ];
    painter.add(egui::Shape::convex_polygon(
        diamond,
        if world.crashed.is_some() {
            Color32::RED
        } else {
            Color32::WHITE
        },
        Stroke::new(2.0, Color32::BLACK),
    ));

    // Interactive editing
    if editable && response.clicked() {
        if let Some(pos) = response.interact_pointer_pos() {
            let c = (((pos.x - rect.min.x) / cell_w) as usize).min(world.cols - 1);
            let r = (((pos.y - rect.min.y) / cell_h) as usize).min(world.rows - 1);
            let shift = ui.input(|i| i.modifiers.shift);
            if shift {
                let dx = (pos.x - rect.min.x) / cell_w - c as f32;
                let dy = (pos.y - rect.min.y) / cell_h - r as f32;
                if dx < 0.25 {
                    world.toggle_wall_left(r, c);
                } else if dy < 0.25 {
                    world.toggle_wall_top(r, c);
                } else if dx > 0.75 && c + 1 < world.cols {
                    world.toggle_wall_left(r, c + 1);
                } else if dy > 0.75 && r + 1 < world.rows {
                    world.toggle_wall_top(r + 1, c);
                }
            } else {
                let p = world.cell(r, c).painted;
                world.cell_mut(r, c).painted = !p;
            }
        }
    }
    if editable && response.secondary_clicked() {
        if let Some(pos) = response.interact_pointer_pos() {
            let c = (((pos.x - rect.min.x) / cell_w) as usize).min(world.cols - 1);
            let r = (((pos.y - rect.min.y) / cell_h) as usize).min(world.rows - 1);
            world.robot_row = r;
            world.robot_col = c;
            world.crashed = None;
        }
    }

    // Pult controls
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        if ui.button("⬅").clicked() {
            let _ = world.go_left();
        }
        if ui.button("⬆").clicked() {
            let _ = world.go_up();
        }
        if ui.button("⬇").clicked() {
            let _ = world.go_down();
        }
        if ui.button("➡").clicked() {
            let _ = world.go_right();
        }
        if ui.button("Закрасить").clicked() {
            world.paint();
        }
    });
}

pub fn draw_draw_view(ui: &mut egui::Ui, state: &DrawState, cam: &mut CanvasCamera) {
    ui.label(format!(
        "Позиция: ({:.2}, {:.2}) | Перо: {}",
        state.x,
        state.y,
        if state.pen_down { "опущено" } else { "поднятo" }
    ));

    let mut do_fit = false;
    ui.horizontal(|ui| {
        if ui.button("−").clicked() {
            cam.scale = (cam.scale / 1.25).max(0.2);
        }
        ui.add(egui::Slider::new(&mut cam.scale, 1.0..=150.0).logarithmic(true).text("px/ед"));
        if ui.button("+").clicked() {
            cam.scale = (cam.scale * 1.25).min(500.0);
        }
        if ui.button("Авто").clicked() {
            do_fit = true;
        }
        if ui.button("1:1").clicked() {
            *cam = CanvasCamera::default();
        }
    });

    let avail = ui.available_size();
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(avail.x.max(200.0), (avail.y - 10.0).max(200.0)),
        Sense::click_and_drag(),
    );
    if do_fit {
        cam.fit_bounds(rect, &state.segments, state.x, state.y);
    }
    cam.handle_interaction(ui, rect, &response);

    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4.0, Color32::from_rgb(180, 250, 180));
    cam.draw_grid(&painter, rect);

    let origin = rect.center() + cam.pan;
    let to_screen = |x: f64, y: f64| -> Pos2 {
        Pos2::new(origin.x + (x as f32) * cam.scale, origin.y - (y as f32) * cam.scale)
    };

    for seg in &state.segments {
        painter.line_segment(
            [to_screen(seg.x1, seg.y1), to_screen(seg.x2, seg.y2)],
            Stroke::new(2.5_f32, to_color32(seg.color)),
        );
    }

    for txt in &state.texts {
        painter.text(
            to_screen(txt.x, txt.y),
            Align2::LEFT_BOTTOM,
            &txt.text,
            FontId::proportional(14.0),
            to_color32(txt.color),
        );
    }

    let cur = to_screen(state.x, state.y);
    if state.pen_down {
        painter.circle_filled(cur, 4.5, to_color32(state.color));
    } else {
        painter.circle_stroke(cur, 4.5, Stroke::new(2.0_f32, to_color32(state.color)));
    }
}

pub fn draw_turtle_view(ui: &mut egui::Ui, state: &TurtleState, cam: &mut CanvasCamera) {
    ui.label(format!(
        "Позиция: ({:.2}, {:.2}) | Угол: {:.1}° | Хвост: {}",
        state.x,
        state.y,
        state.angle_deg,
        if state.tail_down { "опущен" } else { "поднят" }
    ));

    let mut do_fit = false;
    ui.horizontal(|ui| {
        if ui.button("−").clicked() {
            cam.scale = (cam.scale / 1.25).max(0.2);
        }
        ui.add(egui::Slider::new(&mut cam.scale, 1.0..=150.0).logarithmic(true).text("px/ед"));
        if ui.button("+").clicked() {
            cam.scale = (cam.scale * 1.25).min(500.0);
        }
        if ui.button("Авто").clicked() {
            do_fit = true;
        }
        if ui.button("1:1").clicked() {
            *cam = CanvasCamera::default();
        }
    });

    let avail = ui.available_size();
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(avail.x.max(200.0), (avail.y - 10.0).max(200.0)),
        Sense::click_and_drag(),
    );
    if do_fit {
        cam.fit_bounds(rect, &state.segments, state.x, state.y);
    }
    cam.handle_interaction(ui, rect, &response);

    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4.0, Color32::from_rgb(180, 250, 180));
    cam.draw_grid(&painter, rect);

    let origin = rect.center() + cam.pan;
    let to_screen = |x: f64, y: f64| -> Pos2 {
        Pos2::new(origin.x + (x as f32) * cam.scale, origin.y - (y as f32) * cam.scale)
    };

    for seg in &state.segments {
        painter.line_segment(
            [to_screen(seg.x1, seg.y1), to_screen(seg.x2, seg.y2)],
            Stroke::new(2.5_f32, to_color32(seg.color)),
        );
    }

    // Turtle triangle
    let cur = to_screen(state.x, state.y);
    let rad = (state.angle_deg as f32).to_radians();
    let dir = Vec2::new(rad.sin(), -rad.cos());
    let perp = Vec2::new(-dir.y, dir.x);
    let tri = vec![
        cur + dir * 12.0,
        cur - dir * 8.0 + perp * 7.0,
        cur - dir * 8.0 - perp * 7.0,
    ];
    painter.add(egui::Shape::convex_polygon(
        tri,
        Color32::from_rgb(30, 130, 60),
        Stroke::new(1.5_f32, Color32::BLACK),
    ));
}

pub fn draw_grasshopper_view(ui: &mut egui::Ui, state: &mut GrasshopperState) {
    ui.label(format!("Позиция Кузнечика: {}", state.pos));

    let avail = ui.available_size();
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(avail.x.max(200.0), (avail.y - 50.0).max(160.0)),
        Sense::hover(),
    );
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4.0, Color32::from_rgb(35, 130, 55));

    let center_y = rect.center().y + 20.0;
    let step_px = 28.0;
    let center_x = rect.center().x;
    let to_x = |pos: i64| -> f32 { center_x + (pos - state.pos) as f32 * step_px };

    // Ruler
    painter.line_segment(
        [Pos2::new(rect.min.x, center_y), Pos2::new(rect.max.x, center_y)],
        Stroke::new(2.0, Color32::WHITE),
    );

    for p in (state.pos - 12)..=(state.pos + 12) {
        let x = to_x(p);
        if x < rect.min.x || x > rect.max.x {
            continue;
        }
        let is_painted = state.painted.contains(&p);
        if is_painted {
            painter.circle_filled(Pos2::new(x, center_y), 7.0, Color32::from_rgb(160, 110, 230));
        }
        painter.line_segment(
            [Pos2::new(x, center_y - 6.0), Pos2::new(x, center_y + 6.0)],
            Stroke::new(2.0, Color32::WHITE),
        );
        painter.text(
            Pos2::new(x, center_y + 18.0),
            Align2::CENTER_CENTER,
            format!("{p}"),
            FontId::monospace(12.0),
            Color32::WHITE,
        );
    }

    // History arcs
    for (from, to) in &state.history {
        let x1 = to_x(*from);
        let x2 = to_x(*to);
        let mid_x = (x1 + x2) * 0.5;
        let arc_h = ((x2 - x1).abs() * 0.35).clamp(15.0, 70.0);
        let pts = [
            Pos2::new(x1, center_y),
            Pos2::new((x1 + mid_x) * 0.5, center_y - arc_h),
            Pos2::new(mid_x, center_y - arc_h * 1.1),
            Pos2::new((mid_x + x2) * 0.5, center_y - arc_h),
            Pos2::new(x2, center_y),
        ];
        painter.add(egui::Shape::line(
            pts.to_vec(),
            Stroke::new(1.5, Color32::from_rgba_unmultiplied(255, 255, 255, 160)),
        ));
    }

    // Grasshopper marker
    let gx = to_x(state.pos);
    painter.circle_filled(Pos2::new(gx, center_y - 14.0), 8.0, Color32::YELLOW);
    painter.circle_stroke(Pos2::new(gx, center_y - 14.0), 8.0, Stroke::new(1.5, Color32::BLACK));

    ui.horizontal(|ui| {
        if ui.button(format!("Вперед {}", state.step_fwd)).clicked() {
            let _ = state.call("вперед", &mut []);
        }
        if ui.button(format!("Назад {}", state.step_back)).clicked() {
            let _ = state.call("назад", &mut []);
        }
        if ui.button("Перекрасить").clicked() {
            let _ = state.call("перекрасить", &mut []);
        }
    });
}

pub fn draw_vodoley_view(ui: &mut egui::Ui, state: &mut VodoleyState) {
    ui.horizontal(|ui| {
        ui.label(format!("Цель: {} л", state.target));
        if state.is_solved() {
            ui.colored_label(Color32::from_rgb(0, 180, 0), "✓ Задача решена!");
        }
    });

    let avail = ui.available_size();
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(avail.x.max(200.0), (avail.y - 70.0).max(160.0)),
        Sense::hover(),
    );
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4.0, Color32::from_rgb(240, 245, 250));

    let max_cap = state.cap_a.max(state.cap_b).max(state.cap_c).max(1) as f32;
    let vessels = [
        ("A", state.cap_a, state.a),
        ("B", state.cap_b, state.b),
        ("C", state.cap_c, state.c),
    ];

    let active_count = vessels.iter().filter(|v| v.1 > 0).count().max(1) as f32;
    let slot_w = rect.width() / active_count;
    let max_h = (rect.height() - 50.0).max(60.0);
    let base_y = rect.max.y - 25.0;

    let mut idx = 0.0;
    for (name, cap, cur) in vessels {
        if cap <= 0 {
            continue;
        }
        let cx = rect.min.x + (idx + 0.5) * slot_w;
        idx += 1.0;
        let vh = max_h * (cap as f32 / max_cap);
        let vw = (slot_w * 0.55).min(70.0);
        let vrect = Rect::from_min_max(
            Pos2::new(cx - vw * 0.5, base_y - vh),
            Pos2::new(cx + vw * 0.5, base_y),
        );

        if cur > 0 {
            let wh = vh * (cur as f32 / cap as f32);
            let wrect = Rect::from_min_max(
                Pos2::new(vrect.min.x + 2.0, base_y - wh),
                Pos2::new(vrect.max.x - 2.0, base_y),
            );
            painter.rect_filled(wrect, 0.0, Color32::from_rgb(70, 160, 240));
        }

        painter.rect_stroke(vrect, 2.0, Stroke::new(2.0, Color32::DARK_GRAY), egui::StrokeKind::Outside);
        painter.text(
            Pos2::new(cx, base_y + 12.0),
            Align2::CENTER_CENTER,
            format!("{name}: {cur}/{cap} л"),
            FontId::proportional(13.0),
            Color32::BLACK,
        );
    }

    ui.horizontal_wrapped(|ui| {
        if ui.button("Наполни A").clicked() {
            let _ = state.call("наполни A", &mut []);
        }
        if ui.button("Наполни B").clicked() {
            let _ = state.call("наполни B", &mut []);
        }
        if ui.button("Вылей A").clicked() {
            let _ = state.call("вылей A", &mut []);
        }
        if ui.button("Вылей B").clicked() {
            let _ = state.call("вылей B", &mut []);
        }
        if ui.button("A → B").clicked() {
            let _ = state.call("перелей из A в B", &mut []);
        }
        if ui.button("B → A").clicked() {
            let _ = state.call("перелей из B в A", &mut []);
        }
    });
}

pub fn draw_painter_view(
    ui: &mut egui::Ui,
    state: &PainterState,
    texture: &mut Option<egui::TextureHandle>,
    last_version: &mut u64,
) {
    ui.label(format!("Лист: {} × {}", state.width, state.height));
    if texture.is_none() || *last_version != state.version {
        let img = egui::ColorImage::from_rgba_unmultiplied(
            [state.width, state.height],
            &state.pixels,
        );
        let handle = ui.ctx().load_texture(
            "kumir_painter_canvas",
            img,
            egui::TextureOptions::NEAREST,
        );
        *texture = Some(handle);
        *last_version = state.version;
    }

    if let Some(tex) = texture {
        let avail = ui.available_size();
        let scale = (avail.x / state.width as f32)
            .min(avail.y / state.height as f32)
            .min(1.5)
            .max(0.1);
        let size = Vec2::new(state.width as f32 * scale, state.height as f32 * scale);
        egui::ScrollArea::both().show(ui, |ui| {
            ui.image((tex.id(), size));
        });
    }
}
