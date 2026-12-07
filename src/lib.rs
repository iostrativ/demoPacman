use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use web_sys::{window, HtmlCanvasElement, CanvasRenderingContext2d, KeyboardEvent, Window};
use std::cell::RefCell;
use std::rc::Rc;

#[wasm_bindgen(start)]
pub fn start() -> Result<(), JsValue> {
    // Set panic hook for better error messages
    console_error_panic_hook::set_once();

    let window = window().ok_or("no global `window` exists")?;
        let window_clone = window.clone();
    let document = window.document().ok_or("should have a document on window")?;
    let canvas = document
        .get_element_by_id("game-canvas")
        .ok_or("canvas with id 'game-canvas' not found")?
        .dyn_into::<HtmlCanvasElement>()?;
    let ctx = canvas
        .get_context("2d")?
        .ok_or("2d context not available")?
        .dyn_into::<CanvasRenderingContext2d>()?;

    // Game state
    let state = Rc::new(RefCell::new(GameState::new(canvas.width() as f64, canvas.height() as f64)));
    // Clone for the animation closure
    let state_clone = state.clone();
    let ctx_rc = Rc::new(ctx);
    let ctx_clone = ctx_rc.clone();

    // Keyboard handling
    {
        let state = state.clone();
        let closure = Closure::wrap(Box::new(move |event: KeyboardEvent| {
            state.borrow_mut().handle_key(event.key().as_str());
        }) as Box<dyn FnMut(_)>);
        window
            .add_event_listener_with_callback("keydown", closure.as_ref().unchecked_ref())?;
        closure.forget();
    }

    // Animation loop
    let f: Rc<RefCell<Option<Closure<dyn FnMut()>>>> = Rc::new(RefCell::new(None));
    let g = f.clone();

    *g.borrow_mut() = Some(Closure::wrap(Box::new(move || {
        // Update and render
        state_clone.borrow_mut().update();
        state_clone.borrow().draw(&ctx_clone);
            // Schedule next frame using cloned window
            window_clone
            .request_animation_frame(f.borrow().as_ref().unwrap().as_ref().unchecked_ref())
            .expect("should register `requestAnimationFrame`");
    }) as Box<dyn FnMut()>));

    // Kick off the loop
    window
        .request_animation_frame(g.borrow().as_ref().unwrap().as_ref().unchecked_ref())?;

    Ok(())
}

#[derive(Clone, Copy)]
enum Direction {
    Up,
    Down,
    Left,
    Right,
    None,
}

struct Ghost {
    x: f64,
    y: f64,
    dir: Direction,
    speed: f64,
    color: &'static str,
    // Frames to wait before picking a new direction (avoids jittery turns)
    turn_cooldown: u32,
}

const GHOST_RADIUS: f64 = 14.0;

impl Ghost {
    fn new(x: f64, y: f64, dir: Direction, speed: f64, color: &'static str) -> Self {
        Self { x, y, dir, speed, color, turn_cooldown: 0 }
    }

    fn update(&mut self, width: f64, height: f64) {
        match self.dir {
            Direction::Up => self.y -= self.speed,
            Direction::Down => self.y += self.speed,
            Direction::Left => self.x -= self.speed,
            Direction::Right => self.x += self.speed,
            Direction::None => {}
        }
        // Wrap around edges
        if self.x < 0.0 { self.x = width; }
        if self.x > width { self.x = 0.0; }
        if self.y < 0.0 { self.y = height; }
        if self.y > height { self.y = 0.0; }

        // Bounce off walls and pick a new random-ish direction
        if self.turn_cooldown > 0 {
            self.turn_cooldown -= 1;
            return;
        }
        let mut new_dir = self.dir;
        if self.x <= GHOST_RADIUS || self.x >= width - GHOST_RADIUS {
            new_dir = if self.x <= GHOST_RADIUS { Direction::Right } else { Direction::Left };
        }
        if self.y <= GHOST_RADIUS || self.y >= height - GHOST_RADIUS {
            new_dir = if self.y <= GHOST_RADIUS { Direction::Down } else { Direction::Up };
        }
        // Occasionally change direction randomly for unpredictable movement
        if matches!(new_dir, Direction::None) || (self.x as i64 + self.y as i64) % 97 == 0 {
            new_dir = match (self.x as i64 * 31 + self.y as i64 * 17) % 4 {
                0 => Direction::Up,
                1 => Direction::Down,
                2 => Direction::Left,
                _ => Direction::Right,
            };
        }
        self.dir = new_dir;
        self.turn_cooldown = 30;
    }

    fn draw(&self, ctx: &CanvasRenderingContext2d) {
        // Ghost body: dome + rectangular skirt
        ctx.set_fill_style(&JsValue::from_str(self.color));
        ctx.begin_path();
        ctx.arc(self.x, self.y, GHOST_RADIUS, std::f64::consts::PI, 0.0).unwrap();
        ctx.line_to(self.x + GHOST_RADIUS, self.y + GHOST_RADIUS);
        ctx.line_to(self.x - GHOST_RADIUS, self.y + GHOST_RADIUS);
        ctx.close_path();
        ctx.fill();
        // Eyes
        ctx.set_fill_style(&"white".into());
        for eye_x in [self.x - 5.0, self.x + 5.0] {
            ctx.begin_path();
            ctx.arc(eye_x, self.y - 3.0, 4.0, 0.0, std::f64::consts::PI * 2.0).unwrap();
            ctx.fill();
        }
        // Pupils, looking in the direction of travel
        let (px, py) = match self.dir {
            Direction::Up => (0.0, -1.5),
            Direction::Down => (0.0, 1.5),
            Direction::Left => (-1.5, 0.0),
            Direction::Right => (1.5, 0.0),
            Direction::None => (0.0, 0.0),
        };
        ctx.set_fill_style(&"navy".into());
        for eye_x in [self.x - 5.0, self.x + 5.0] {
            ctx.begin_path();
            ctx.arc(eye_x + px, self.y - 3.0 + py, 2.0, 0.0, std::f64::consts::PI * 2.0).unwrap();
            ctx.fill();
        }
    }
}

struct GameState {
    width: f64,
    height: f64,
    pac_x: f64,
    pac_y: f64,
    dir: Direction,
    speed: f64,
    ghosts: Vec<Ghost>,
}

impl GameState {
    fn new(width: f64, height: f64) -> Self {
        Self {
            width,
            height,
            pac_x: width / 2.0,
            pac_y: height / 2.0,
            dir: Direction::None,
            speed: 2.0,
            ghosts: vec![
                Ghost::new(width * 0.15, height * 0.2, Direction::Right, 1.6, "red"),
                Ghost::new(width * 0.85, height * 0.2, Direction::Left, 1.4, "cyan"),
                Ghost::new(width * 0.15, height * 0.8, Direction::Down, 1.5, "pink"),
                Ghost::new(width * 0.85, height * 0.8, Direction::Up, 1.7, "orange"),
            ],
        }
    }

    fn handle_key(&mut self, key: &str) {
        self.dir = match key {
            "ArrowUp" => Direction::Up,
            "ArrowDown" => Direction::Down,
            "ArrowLeft" => Direction::Left,
            "ArrowRight" => Direction::Right,
            _ => self.dir,
        };
    }

    fn update(&mut self) {
        match self.dir {
            Direction::Up => self.pac_y -= self.speed,
            Direction::Down => self.pac_y += self.speed,
            Direction::Left => self.pac_x -= self.speed,
            Direction::Right => self.pac_x += self.speed,
            Direction::None => {}
        }
        // Wrap around edges
        if self.pac_x < 0.0 { self.pac_x = self.width; }
        if self.pac_x > self.width { self.pac_x = 0.0; }
        if self.pac_y < 0.0 { self.pac_y = self.height; }
        if self.pac_y > self.height { self.pac_y = 0.0; }

        // Move ghosts
        for ghost in &mut self.ghosts {
            ghost.update(self.width, self.height);
        }
    }

    fn draw(&self, ctx: &CanvasRenderingContext2d) {
        // Clear background
        ctx.set_fill_style(&"black".into());
        ctx.fill_rect(0.0, 0.0, self.width, self.height);
        // Draw Pac‑Man (yellow circle)
        ctx.set_fill_style(&"yellow".into());
        ctx.begin_path();
        ctx.arc(self.pac_x, self.pac_y, 15.0, 0.0, std::f64::consts::PI * 2.0).unwrap();
        ctx.fill();
        // Simple mouth cutout
        ctx.set_fill_style(&"black".into());
        ctx.begin_path();
        let angle = match self.dir {
            Direction::Right => 0.0,
            Direction::Left => std::f64::consts::PI,
            Direction::Up => -std::f64::consts::FRAC_PI_2,
            Direction::Down => std::f64::consts::FRAC_PI_2,
            Direction::None => 0.0,
        };
        let mouth = std::f64::consts::FRAC_PI_4;
        ctx.move_to(self.pac_x, self.pac_y);
        ctx.line_to(
            self.pac_x + 15.0 * (angle - mouth).cos(),
            self.pac_y + 15.0 * (angle - mouth).sin(),
        );
        ctx.line_to(
            self.pac_x + 15.0 * (angle + mouth).cos(),
            self.pac_y + 15.0 * (angle + mouth).sin(),
        );
        ctx.close_path();
        ctx.fill();
        // Draw ghosts
        for ghost in &self.ghosts {
            ghost.draw(ctx);
        }
    }
}
