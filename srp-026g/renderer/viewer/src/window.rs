// SPDX-License-Identifier: GPL-3.0-or-later
//! A window with a free camera.

use std::collections::BTreeSet;
use std::f64::consts::FRAC_PI_2;
use std::sync::Arc;
use std::time::Instant;

use anyhow::{Context, Result};
use frame::{Frame, Plan, Shot, Size, Stripes, passes};
use gpu::{Card, Choice, Host, Renderer, Shown};
use host::GameFiles;
use scene::space::World;
use scene::{Built, Changing};
use shaders::show::Show;
use shaders::target::Target;
use shaders::view::Seconds;
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{DeviceEvent, DeviceId, ElementState, KeyEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{CursorGrabMode, Window, WindowId};

use crate::arguments::{Arguments, name};
use crate::prepare;

/// The keys of [`Show::ALL`], in its order.
const SHOWS: [KeyCode; Show::ALL.len()] = [
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
    KeyCode::Digit7,
    KeyCode::Digit8,
    KeyCode::Digit9,
    KeyCode::Digit0,
    KeyCode::Minus,
    KeyCode::Equal,
    KeyCode::BracketLeft,
];

const KEYS: &str = "\
W A S D, Space, C and the mouse move, Shift faster, Ctrl slower; 1 to 0, -, = and [ change what is shown,
and G shows the game's picture again; B switches the stripes; P says where the eye is; Escape ends";

/// In metres a second: a person's run, and the two keys that change it.
const SPEED: f64 = 5.0;
const FASTER: f64 = 6.0;
const SLOWER: f64 = 0.2;
/// Of a turn, for a step of the mouse.
const RADIANS_A_STEP: f64 = 0.0015;

pub fn run(arguments: &Arguments, built: &Built, files: &mut GameFiles) -> Result<()> {
    println!("{KEYS}");
    let events = EventLoop::new()?;
    events.set_control_flow(ControlFlow::Poll);
    let mut viewer = Viewer {
        arguments,
        built,
        load: Some(files),
        open: None,
        failed: None,
    };
    events.run_app(&mut viewer)?;
    viewer.failed.map_or(Ok(()), Err)
}

struct Viewer<'here> {
    arguments: &'here Arguments,
    built: &'here Built,
    /// Taken when the window is there.
    load: Option<&'here mut GameFiles>,
    open: Option<Open<'here>>,
    failed: Option<anyhow::Error>,
}

struct Open<'here> {
    window: Arc<Window>,
    way: gpu::Window,
    card: &'static Card,
    renderer: Renderer<'here>,
    changing: Changing,
    built: &'here Built,
    /// The next picture's, but for the time.
    shot: Shot,
    frame: Frame,
    held: BTreeSet<KeyCode>,
    began: Instant,
    last: Instant,
}

impl<'here> Open<'here> {
    fn new(
        events: &ActiveEventLoop,
        arguments: &Arguments,
        built: &'here Built,
        files: &mut GameFiles,
    ) -> Result<Self> {
        let Size { width, height } = arguments.size;
        let wanted = Window::default_attributes()
            .with_title(&arguments.project)
            .with_inner_size(PhysicalSize::new(width.get(), height.get()));
        let window = Arc::new(events.create_window(wanted)?);
        // A window that does not hold the mouse still turns the eye.
        _ = (window.set_cursor_grab(CursorGrabMode::Locked))
            .or_else(|_| window.set_cursor_grab(CursorGrabMode::Confined));
        window.set_cursor_visible(false);

        let card = (arguments.card.as_deref()).context("a window needs --card <name>")?;
        let given = window.inner_size();
        let size = Size::new(given.width, given.height).unwrap_or(arguments.size);
        let open = gpu::Window::open(window.clone(), size, Choice::Named(card));
        let (card, way) = pollster::block_on(open)?;
        // It is there until the program ends.
        let card: &'static Card = Box::leak(Box::new(card));
        let plan = Plan::of(&passes(), &[Target::Picture])?;
        let renderer = prepare(card, built, files, plan, Host::Shows(&way), size)?;
        let changing = Changing::at_first(&built.map);
        let mut shot = arguments.shot;
        shot.camera.lens = shot.camera.lens.resized(size);
        let frame = Frame::new(&built.map, changing.there(), shot);
        window.request_redraw();
        let now = Instant::now();
        Ok(Self {
            window,
            way,
            card,
            renderer,
            changing,
            built,
            shot,
            frame,
            held: BTreeSet::new(),
            began: now,
            last: now,
        })
    }

    fn resize(&mut self, size: PhysicalSize<u32>) -> Result<()> {
        // Hidden, it has no size, and nothing is drawn.
        if let Some(size) = Size::new(size.width, size.height) {
            self.way.resize(self.card, size);
            self.renderer.resize(size)?;
            self.shot.camera.lens = self.shot.camera.lens.resized(size);
        }
        Ok(())
    }

    fn draw(&mut self) -> Result<()> {
        let now = Instant::now();
        let passed = (now - self.last).as_secs_f64();
        self.last = now;
        self.shot.time = Seconds((now - self.began).as_secs_f32());

        let held = |key| f64::from(u8::from(self.held.contains(&key)));
        let along = [
            held(KeyCode::KeyD) - held(KeyCode::KeyA),
            held(KeyCode::Space) - held(KeyCode::KeyC),
            held(KeyCode::KeyW) - held(KeyCode::KeyS),
        ];
        let speed =
            SPEED * FASTER.powf(held(KeyCode::ShiftLeft)) * SLOWER.powf(held(KeyCode::ControlLeft));
        let axes = self.shot.camera.eye.axes();
        let World(at) = &mut self.shot.camera.eye.at;
        for (i, number) in at.iter_mut().enumerate() {
            let step: f64 = (0..3).map(|axis| axes[axis][i] * along[axis]).sum();
            *number += (step * speed * passed) as f32;
        }

        let there = self.changing.there();
        self.frame.next(&self.built.map, there, self.shot);
        self.renderer.draw(&self.frame);
        if self.way.show(&self.renderer)? == Shown::NotNow {
            self.last = Instant::now();
        }
        self.window.request_redraw();
        Ok(())
    }

    fn press(&mut self, key: KeyCode) {
        let shot = &mut self.shot;
        if let Some(number) = SHOWS.iter().position(|show| *show == key) {
            shot.show = Some(Show::ALL[number]);
            self.window.set_title(&name(shot.show));
        }
        match key {
            KeyCode::KeyG => {
                shot.show = None;
                self.window.set_title(&name(shot.show));
            }
            KeyCode::KeyB => {
                shot.stripes = match shot.stripes {
                    Stripes::Drawn => Stripes::Off,
                    Stripes::Off => Stripes::Drawn,
                }
            }
            KeyCode::KeyP => {
                let World([x, y, z]) = shot.camera.eye.at;
                let [_, _, [ax, ay, az]] = shot.camera.eye.axes();
                println!("--at {x:.3},{y:.3},{z:.3} --look {ax:.4},{ay:.4},{az:.4}");
            }
            _ => {}
        }
    }

    fn turn(&mut self, (right, down): (f64, f64)) {
        let eye = &mut self.shot.camera.eye;
        eye.yaw.0 += right * RADIANS_A_STEP;
        eye.pitch.0 = (eye.pitch.0 - down * RADIANS_A_STEP).clamp(-FRAC_PI_2, FRAC_PI_2);
    }
}

impl Viewer<'_> {
    fn end(&mut self, events: &ActiveEventLoop, came: Result<()>) {
        if let Err(why) = came {
            self.failed = Some(why);
            events.exit();
        }
    }
}

impl ApplicationHandler for Viewer<'_> {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        let Some(files) = self.load.take() else {
            return;
        };
        match Open::new(events, self.arguments, self.built, files) {
            Ok(open) => self.open = Some(open),
            Err(why) => self.end(events, Err(why)),
        }
    }

    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(open) = &mut self.open else {
            return;
        };
        let came = match event {
            WindowEvent::CloseRequested => {
                events.exit();
                Ok(())
            }
            WindowEvent::Resized(size) => open.resize(size),
            WindowEvent::RedrawRequested => open.draw(),
            WindowEvent::Focused(false) => {
                open.held.clear();
                Ok(())
            }
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        physical_key: PhysicalKey::Code(key),
                        state,
                        repeat: false,
                        ..
                    },
                ..
            } => {
                match state {
                    ElementState::Pressed if key == KeyCode::Escape => events.exit(),
                    ElementState::Pressed => {
                        open.held.insert(key);
                        open.press(key);
                    }
                    ElementState::Released => {
                        open.held.remove(&key);
                    }
                }
                Ok(())
            }
            _ => Ok(()),
        };
        self.end(events, came);
    }

    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, event: DeviceEvent) {
        if let (Some(open), DeviceEvent::MouseMotion { delta }) = (&mut self.open, event) {
            open.turn(delta);
        }
    }
}
