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

struct GameState {
    width: f64,
    height: f64,
    pac_x: f64,
    pac_y: f64,
    dir: Direction,
    speed: f64,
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
    }
}
