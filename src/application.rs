use crate::build::algo::klein::generate_klein;
use crate::build::algo::mobius::generate_mobius;
#[cfg(not(target_arch = "wasm32"))]
use crate::build::algo::tensegrity_sphere::generate_sphere;
use crate::build::dsl::fabric_library;
use crate::build::dsl::fabric_plan_executor::ExecutorStage;
use crate::camera::Framing;
use crate::button_bar::{ButtonBar, FAST_FORWARD};
use crate::crucible::Crucible;
use crate::fabric::variant::Variant;
use crate::gallery::Gallery;
use crate::scene::GalleryButton;
use crate::pointer::PointerHandler;
use crate::scene::Scene;
use crate::wgpu::Wgpu;
use crate::{
    Age, ControlState, CrucibleAction, LabEvent, PointerChange, Radio, RunStyle, StateChange,
};
use instant::{Duration, Instant};
use std::sync::Arc;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::window::{WindowAttributes, WindowId};

#[cfg(not(target_arch = "wasm32"))]
use crate::animation_export::AnimationExporter;
use crate::build::dsl::fabric_library::FabricName;
#[cfg(not(target_arch = "wasm32"))]
use crate::physics_gpu::GpuBatch;
use crate::units::Seconds;

/// State that only exists in the native build: animation export, its
/// recording, and the on-demand GPU compute batch. Grouped here so the
/// `Application` struct doesn't sprout three separate `#[cfg]` fields.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Default)]
struct NativeState {
    animation_exporter: Option<AnimationExporter>,
    record_until: Option<Seconds>,
    gpu_batch: Option<GpuBatch>,
}

/// Show-mode state (cycle): walk through every named fabric, pause
/// `CYCLE_DWELL` after each one completes (`FabricBuilt`), then move to
/// the next. Triggered by the native `--cycle` flag; always on in WASM.
struct CycleState {
    names: Vec<FabricName>,
    index: usize,
    advance_at: Option<Instant>,
}

/// Wall-clock time each fabric stays visible in Show mode before
/// advancing to the next.
const CYCLE_DWELL: Duration = Duration::from_secs(5);

/// How often the moving stats are read: each reading holds the extremes
/// since the one before.
const MOTION_INTERVAL: Duration = Duration::from_secs(1);
/// The most time a frame spends on physics beyond its first update, so a
/// frame comes about thirty times a second however much is asked of it.
/// Two fingers spreading on a touch screen: how far a pinch for each pixel.
const TOUCH_PINCH: f32 = 0.004;
/// A pinch given as a scroll with Ctrl held, as browsers give it: how far
/// it spreads for each pixel scrolled.
const SCROLLED_PINCH: f32 = 0.01;
/// The site's home page, about the artist and the work, for the Homepage button.
#[cfg(target_arch = "wasm32")]
const ABOUT: &str = "/";
const PHYSICS_BUDGET: Duration = Duration::from_millis(25);

pub struct Application {
    run_style: RunStyle,
    mobile_device: bool,
    window_attributes: WindowAttributes,
    scene: Option<Scene>,
    button_bar: ButtonBar,
    crucible: Crucible,
    radio: Radio,
    last_update: Instant,
    accumulated_time: Duration,
    frames_count: u32,
    fps_timer: Instant,
    current_fps: f32,
    last_frame_secs: f32,
    /// When the moving stats were last read; they change too fast to read
    /// any more often.
    last_motion: Instant,
    control_state: ControlState,
    pointer_handler: PointerHandler,
    time_scale: f32,
    /// What `time_scale` is easing up to: going faster, it speeds up over
    /// `SPEEDING_UP`, so the camera keeps up with what it shows.
    time_scale_goal: f32,
    variant: Variant,
    cycle: Option<CycleState>,
    /// On a white background instead of the starry sky.
    white: bool,
    /// Showing the fabrics to choose one from.
    choosing: bool,
    /// The gallery, walked through instead of everything else, and where
    /// the pointer last was in it.
    gallery: Option<Gallery>,
    gallery_pointer: Option<(f32, f32)>,
    /// Whether Ctrl is held: a browser gives a trackpad pinch as a scroll
    /// with Ctrl held.
    gallery_ctrl: bool,
    /// Whether Shift is held, for Shift-P.
    gallery_shift: bool,
    /// The fingers on the screen in the gallery, and where.
    gallery_touches: Vec<(u64, (f32, f32))>,
    #[cfg(not(target_arch = "wasm32"))]
    native: NativeState,
}

/// How long going ten times faster takes to get up to speed.
const SPEEDING_UP: Seconds = Seconds(2.0);

impl Application {
    /// What Esc does: leave the parts view, or step out of a selection as
    /// the Back to joint and Deselect buttons do.
    #[cfg(not(target_arch = "wasm32"))]
    fn step_back(&self) {
        if self.scene.as_ref().is_some_and(|scene| scene.parts_view_showing()) {
            LabEvent::UpdateState(StateChange::TogglePartsView).send(&self.radio);
            return;
        }
        let event = match self.control_state {
            ControlState::ShowingInterval(_) => LabEvent::UpdateState(StateChange::BackToJoint),
            ControlState::ShowingJoint(_) => LabEvent::Crucible(CrucibleAction::ClearSelection),
            _ => return,
        };
        event.send(&self.radio);
    }

    //==================================================
    // Construction and Initialization
    //==================================================

    pub fn new(
        window_attributes: WindowAttributes,
        radio: Radio,
        time_scale: f32,
        variant: Variant,
    ) -> Application {
        Application {
            run_style: RunStyle::Unknown,
            mobile_device: false,
            window_attributes,
            radio: radio.clone(),
            scene: None,
            button_bar: ButtonBar::new(&variant),
            crucible: Crucible::new(radio.clone()),
            last_update: Instant::now(),
            accumulated_time: Duration::default(),
            pointer_handler: PointerHandler::new(radio.clone()),
            frames_count: 0,
            fps_timer: Instant::now(),
            current_fps: 60.0,
            last_frame_secs: 0.016,
            last_motion: Instant::now(),
            control_state: ControlState::Waiting,
            time_scale,
            time_scale_goal: time_scale,
            variant,
            cycle: None,
            white: false,
            choosing: false,
            gallery: None,
            gallery_pointer: None,
            gallery_ctrl: false,
            gallery_shift: false,
            gallery_touches: Vec::new(),
            #[cfg(not(target_arch = "wasm32"))]
            native: NativeState::default(),
        }
    }

    /// Show the fabric on a white background instead of the starry sky.
    pub fn set_white(&mut self) {
        self.white = true;
    }

    /// Enable Show mode: after each fabric finishes, wait `CYCLE_DWELL`
    /// and advance to the next one (loops forever). Triggered by the
    /// native `--cycle` flag; always on in WASM.
    pub fn set_cycle(&mut self, names: Vec<FabricName>) {
        self.cycle = Some(CycleState {
            names,
            index: 0,
            advance_at: None,
        });
    }

    //==================================================
    // Private Helper Methods
    //==================================================

    /// Access the scene if it exists, executing the provided closure
    /// Returns Some(R) if the scene exists and the closure was executed
    /// Returns None if the scene doesn't exist
    fn with_scene<F, R>(&mut self, f: F) -> Option<R>
    where
        F: FnOnce(&mut Scene) -> R,
    {
        self.scene.as_mut().map(f)
    }

    fn redraw(&mut self) {
        let quaking = self.crucible.fabric.quake.as_ref().is_some_and(|quake| quake.running());
        let buttons = self.button_bar.buttons(&self.control_state, quaking, self.choosing);
        self.with_scene(|scene| scene.set_buttons(buttons));

        if self.last_motion.elapsed() >= MOTION_INTERVAL {
            self.last_motion = Instant::now();
            if let Some(motion) = self.crucible.fabric.take_motion() {
                StateChange::SetFabricMotion(motion).send(&self.radio);
            }
        }

        let has_surface = self.crucible.physics.surface.is_some();
        let delta = self.last_frame_secs;
        if let Some(scene) = &mut self.scene {
            if let Err(error) = scene.redraw(&self.crucible.fabric, has_surface, delta) {
                eprintln!("Error redrawing scene: {:?}", error);
            }
        }
    }

    /// The mouse button or a finger pressed or let go in the gallery, where
    /// the pointer is: a button pressed, or a look round begun or ended,
    /// or a click on a piece. A mouse presses a button going down; a finger
    /// as it lifts, as a browser lets only a lifting finger start sound.
    fn gallery_press(&mut self, pressed: bool, finger: bool) {
        let Some(gallery) = self.gallery.as_mut() else {
            return;
        };
        gallery.hear();
        let pointer = self.gallery_pointer;
        let scene = self.scene.as_mut();
        let on_button = pointer.zip(scene).and_then(|(at, scene)| scene.gallery_button(at));
        if on_button.is_some() && finger == pressed {
            // A finger pressing a button, or the mouse letting go of one.
            return;
        }
        if let Some(button) = on_button {
            match button {
                GalleryButton::Enter { sound } => gallery.enter(sound),
                GalleryButton::Tour => gallery.toggle_tour(),
                GalleryButton::Sound => gallery.toggle_sound(),
                GalleryButton::About => {
                    #[cfg(target_arch = "wasm32")]
                    let _ = web_sys::window().map(|window| window.location().set_href(ABOUT));
                }
            }
            return;
        }
        if let Some(click) = gallery.walker.press(pressed, pointer) {
            if let Some(scene) = &self.scene {
                gallery.clicked(click, scene.wgpu.size());
            }
        }
    }

    //==================================================
    // Initialization Helpers
    //==================================================

    #[cfg(target_arch = "wasm32")]
    fn initialize_wgpu_when_ready(&self, window: Arc<winit::window::Window>, radio: Radio) {
        use std::cell::RefCell;
        use std::rc::Rc;
        use wasm_bindgen::prelude::*;
        use web_sys::console;

        // Create a recursive frame checking closure
        struct FrameChecker {
            window: Arc<winit::window::Window>,
            radio: Radio,
            closure: Option<Closure<dyn FnMut()>>,
        }

        let checker = Rc::new(RefCell::new(FrameChecker {
            window,
            radio,
            closure: None,
        }));

        // Create the closure that will check window size on each frame
        let checker_clone = checker.clone();
        let closure = Closure::wrap(Box::new(move || {
            let checker_ref = checker_clone.borrow();
            let size = checker_ref.window.inner_size();

            if size.width > 0 && size.height > 0 {
                // Window is ready, initialize WGPU
                console::log_1(&"Window initialized with valid dimensions, starting WGPU".into());
                let mobile_device = size.height > size.width;
                Wgpu::create_and_send(
                    mobile_device,
                    checker_ref.window.clone(),
                    checker_ref.radio.clone(),
                );
            } else {
                // Window not ready, check again next frame
                console::log_1(&"Window not ready yet, checking again...".into());
                let window = web_sys::window().expect("no global window");

                if let Some(closure_ref) = &checker_ref.closure {
                    let _ = window.request_animation_frame(closure_ref.as_ref().unchecked_ref());
                }
            }
        }) as Box<dyn FnMut()>);

        // Store the closure in the checker
        checker.borrow_mut().closure = Some(closure);

        // Start the checking process
        let window = web_sys::window().expect("no global window");

        let borrow = checker.borrow();

        if let Some(closure_ref) = &borrow.closure {
            let _ = window.request_animation_frame(closure_ref.as_ref().unchecked_ref());
        }
    }
}

impl ApplicationHandler<LabEvent> for Application {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let window = Arc::new(
            event_loop
                .create_window(self.window_attributes.clone())
                .unwrap(),
        );

        #[cfg(target_arch = "wasm32")]
        self.initialize_wgpu_when_ready(window, self.radio.clone());

        #[cfg(not(target_arch = "wasm32"))]
        Wgpu::create_and_send(false, window, self.radio.clone());
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, event: LabEvent) {
        use LabEvent::*;
        match event {
            ContextCreated {
                wgpu,
                mobile_device,
            } => {
                self.mobile_device = mobile_device;
                self.scene = Some(Scene::new(
                    self.mobile_device,
                    wgpu,
                    self.radio.clone(),
                    self.variant.model,
                ));
                // A `Run(Sphere)` queued from main.rs fires before this
                // event, so the Sphere handler saw scene=None and bailed.
                // Retry now that the scene (and its wgpu device/queue) is
                // available. Sphere is GPU-only and cannot run otherwise.
                if let RunStyle::Sphere { .. } = &self.run_style {
                    LabEvent::Run(self.run_style.clone()).send(&self.radio);
                }
                if self.cycle.is_some() {
                    StateChange::SetShowMode(true).send(&self.radio);
                }
                if self.white {
                    StateChange::ToggleBackground.send(&self.radio);
                }
            }
            Run(run_style) => {
                self.run_style = run_style;
                self.choosing = false;
                // Use the new with_scene method to handle the scene existence check
                self.with_scene(|scene| {
                    scene.normal_rendering();
                    scene.resume_camera_following();
                });
                match &self.run_style {
                    RunStyle::Unknown => {
                        unreachable!()
                    }
                    RunStyle::Fabric {
                        fabric_name,
                        #[cfg(not(target_arch = "wasm32"))]
                        record,
                        #[cfg(not(target_arch = "wasm32"))]
                        export_fps,
                        ..
                    } => {
                        #[cfg(not(target_arch = "wasm32"))]
                        if let Some(duration) = record {
                            self.native.record_until = Some(*duration);
                            let mut exporter =
                                AnimationExporter::new("animation_export", *export_fps);
                            exporter.start();
                            self.native.animation_exporter = Some(exporter);
                        }
                        let fabric_plan = fabric_library::get_fabric_plan(*fabric_name).at(&self.variant);
                        CrucibleAction::BuildFabric(fabric_plan).send(&self.radio);
                        // Small and Medium are built in fast-forward, Large
                        // never: it is watched growing.
                        if self.variant.fast_build {
                            SetTimeScale(FAST_FORWARD).send(&self.radio);
                        }
                    }
                    RunStyle::Gallery => self.gallery = Some(Gallery::new()),
                    RunStyle::BakeBricks => {
                        StateChange::SetStageLabel("Baking".to_string()).send(&self.radio);
                        ControlState::Baking.send(&self.radio);
                        self.crucible.action(CrucibleAction::StartBaking);
                    }
                    RunStyle::Evolution(seed) => {
                        self.crucible.action(CrucibleAction::ToEvolving(*seed));
                    }
                    RunStyle::ArticulationEvolution(seed) => {
                        self.crucible.action(CrucibleAction::ToArticulating(*seed));
                    }
                    #[cfg(target_arch = "wasm32")]
                    RunStyle::Sphere { .. } => {
                        StateChange::SetStageLabel(
                            "Sphere fabric needs native GPU compute".to_string(),
                        )
                        .send(&self.radio);
                    }
                    #[cfg(not(target_arch = "wasm32"))]
                    RunStyle::Sphere { frequency, radius } => {
                        use crate::fabric::interval::{Role, Span};
                        use crate::fabric::physics::{presets, Surface, SurfaceCharacter};
                        use crate::fabric::physics_tester::PhysicsTester;
                        use crate::crucible::Stage;
                        use crate::units::{Grams, GramsPerMeter, Meters, Seconds, Unit};

                        // GPU-only algorithmic sphere: no CPU iteration anywhere.
                        // CPU path freezes at frequency ≥ 10 when MAX_SPEED_SQUARED
                        // is exceeded; GPU handles much higher frequencies with a
                        // 1/√f pretension scaling law.
                        let Some(scene) = &mut self.scene else {
                            eprintln!("[sphere] scene not yet initialised; skipping");
                            return;
                        };
                        let device = scene.wgpu.device.clone();
                        let queue = scene.wgpu.queue.clone();

                        let mut fabric = generate_sphere(*frequency, *radius);
                        fabric.dimensions = fabric
                            .dimensions
                            .with_joint_mass(Grams(2.0))
                            .with_push_density(GramsPerMeter(3.0));
                        println!(
                            "[sphere-gpu] freq={} joints={} intervals={} bound_r(initial)={:.3}",
                            frequency,
                            fabric.joints.len(),
                            fabric.intervals.len(),
                            fabric.bounding_radius()
                        );

                        // 1/√f pretension scaling — keeps per-joint strain energy
                        // roughly constant as frequency rises.
                        let f = *frequency as f32;
                        let push_pretension = 1.0 + 0.10 / f.sqrt();
                        let pull_pretension = 1.0 - 0.05 / f.sqrt();
                        let approach_duration = Seconds(2.0);
                        let settle_duration = Seconds(1.0);

                        let cable_actuals: Vec<(crate::fabric::IntervalKey, f32)> = fabric
                            .intervals
                            .iter()
                            .filter(|(_, i)| i.role != Role::Pushing)
                            .map(|(k, i)| {
                                let a = fabric.joints[i.alpha_key].location;
                                let o = fabric.joints[i.omega_key].location;
                                (k, (o - a).length())
                            })
                            .collect();
                        let age = fabric.age;
                        for interval in fabric.intervals.values_mut() {
                            if interval.role == Role::Pushing {
                                if let Span::Fixed { length } = interval.span {
                                    interval.span = Span::Approaching {
                                        start_length: length,
                                        target_length: Meters(length.f32() * push_pretension),
                                        start_age: age,
                                        duration: approach_duration,
                                    };
                                }
                            }
                        }
                        for (key, actual) in cable_actuals {
                            if let Some(interval) = fabric.intervals.get_mut(key) {
                                if let Span::Fixed { length } = interval.span {
                                    interval.span = Span::Approaching {
                                        start_length: length,
                                        target_length: Meters(actual * pull_pretension),
                                        start_age: age,
                                        duration: approach_duration,
                                    };
                                }
                            }
                        }

                        // Material stiffness is k_at_1m / L. Edge length shrinks
                        // as 1/f, so effective stiffness grows as f; natural
                        // frequency ω ∝ √f; Verlet needs dt·ω < 2 for stability.
                        // Scaling rigidity_multiplier as 1/f cancels the f term,
                        // keeping the integrator in the same stability regime at
                        // every frequency (and also softening the spheres
                        // visibly, which is what we want for the drop demo).
                        let rigidity_scale = 1.0 / f;
                        let mut build_physics = presets::CONSTRUCTION;
                        build_physics.tweak.rigidity_multiplier = rigidity_scale;
                        let build_batch = GpuBatch::parallelize(
                            &device,
                            &queue,
                            &[&fabric],
                            &build_physics,
                        );
                        let dt = Age::iteration_duration();
                        let approach_iters = (approach_duration / dt) as u32;
                        let settle_iters = (settle_duration / dt) as u32;
                        let rounds = 40u32;
                        let chunk = (approach_iters / rounds).max(1);
                        for _ in 0..rounds {
                            fabric.age = fabric.age.advanced(chunk as usize);
                            build_batch.update_ideals(&queue, &[&fabric], &build_physics);
                            build_batch.step(&device, &queue, chunk);
                        }
                        if settle_iters > 0 {
                            build_batch.step(&device, &queue, settle_iters);
                        }

                        // Check whether the approach survived on GPU.
                        let frozen_flags = build_batch.read_frozen(&device, &queue);
                        let approach_frozen = frozen_flags.first().copied().unwrap_or(false);
                        if approach_frozen {
                            eprintln!(
                                "[sphere-gpu] freq={} APPROACH FROZE on GPU (speed > {} m/s)",
                                frequency,
                                crate::physics_gpu::params::GpuPhysicsConfig::from_fabric(
                                    &fabric,
                                    &build_physics,
                                )
                                .speed_limit
                            );
                        }

                        // Read settled positions back into the fabric.
                        let settled = build_batch.read_positions(&device, &queue);
                        for (joint, pos) in fabric.joints.values_mut().zip(settled.iter()) {
                            joint.location = *pos;
                            joint.velocity = glam::Vec3::ZERO;
                        }
                        fabric.update_bounding_radius();

                        // Convert Approaching spans to Fixed so the renderer
                        // stops drawing intervals in red (the "approaching"
                        // highlight) and so any future CPU logic sees a
                        // settled fabric.
                        for interval in fabric.intervals.values_mut() {
                            if let Span::Approaching { target_length, .. } = interval.span {
                                interval.span = Span::Fixed { length: target_length };
                            }
                        }
                        println!(
                            "[sphere-gpu] after settle: bound_r={:.3} centroid={:?}",
                            fabric.bounding_radius(),
                            fabric.centroid()
                        );

                        // Raise to drop altitude and switch to falling physics.
                        let r = *radius;
                        let translation = fabric.centralize_translation(Some(r));
                        fabric.apply_translation(translation);
                        fabric.update_bounding_radius();

                        let mut drop_physics = presets::FALLING;
                        drop_physics.surface = Some(Surface::new(SurfaceCharacter::Bouncy, 1.0));
                        drop_physics.tweak.rigidity_multiplier = rigidity_scale;

                        // Fresh GpuBatch for the drop phase (positions changed;
                        // physics preset changed). Store as the live-GPU batch.
                        let drop_batch = GpuBatch::parallelize(
                            &device,
                            &queue,
                            &[&fabric],
                            &drop_physics,
                        );
                        self.native.gpu_batch = Some(drop_batch);

                        let tester = PhysicsTester::new(
                            fabric.clone(),
                            drop_physics.clone(),
                            self.radio.clone(),
                        );
                        self.crucible.fabric = fabric;
                        self.crucible.physics = drop_physics;
                        self.crucible.stage = Stage::PhysicsTesting(tester);
                        self.control_state = ControlState::PhysicsTesting;
                        StateChange::SetControlState(ControlState::PhysicsTesting)
                            .send(&self.radio);
                        let initial_label = if approach_frozen {
                            "Sphere Drop (GPU — APPROACH FROZE)"
                        } else {
                            "Sphere Drop (GPU)"
                        };
                        StateChange::SetStageLabel(initial_label.to_string())
                            .send(&self.radio);
                        if let Some(scene) = &mut self.scene {
                            scene.position_camera_for_drop(r);
                        }
                    }
                    RunStyle::Mobius { segments } => {
                        let fabric = generate_mobius(*segments);
                        self.crucible.action(CrucibleAction::LoadAlgoFabric(fabric));
                    }
                    RunStyle::Klein { width, height, shift } => {
                        let fabric = generate_klein(*width, *height, *shift);
                        self.crucible.action(CrucibleAction::LoadAlgoFabric(fabric));
                    }
                };
            }
            FabricBuilt(fabric_stats) => {
                // Reset time scale to normal when construction completes
                (self.time_scale, self.time_scale_goal) = (1.0, 1.0);
                StateChange::SetFabricName(self.variant.title(&fabric_stats.name)).send(&self.radio);
                StateChange::SetFabricStats(Some(fabric_stats)).send(&self.radio);
                StateChange::SetControlState(self.crucible.viewing_state()).send(&self.radio);
                StateChange::SetStageLabel("Viewing".to_string()).send(&self.radio);
                let connectors_showing =
                    self.with_scene(|scene| scene.render_style_shows_attachment_points()).unwrap_or(true);
                // Connectors show at real scale, never on a model.
                if self.variant.model.is_none() && !connectors_showing {
                    StateChange::ToggleAttachmentPoints.send(&self.radio);
                }
                // A model's lengths are measured from it once it has
                // settled, for hours, so it need not go on moving.
                if self.variant.model.is_some() {
                    self.crucible.fabric.frozen = true;
                }
                if self.mobile_device && self.crucible.animation_available() {
                    // Auto-start animation on mobile devices with actuators
                    CrucibleAction::ToAnimating.send(&self.radio);
                } else {
                    self.crucible.viewing_state().send(&self.radio);
                }
                if let Some(cycle) = &mut self.cycle {
                    cycle.advance_at = Some(Instant::now() + CYCLE_DWELL);
                    // No explicit refit needed — about_to_wait re-tends
                    // the camera every frame to the current fabric.
                }
            }
            Crucible(crucible_action) => {
                self.crucible.action(crucible_action);
            }
            ToggleChoosing => {
                self.choosing = !self.choosing;
                RequestRedraw.send(&self.radio);
            }
            NextBrick => {
                if let RunStyle::BakeBricks = &self.run_style {
                    self.crucible.action(CrucibleAction::CycleBrick);
                    if let Some(scene) = &mut self.scene {
                        scene.jump_to_fabric(&self.crucible.fabric);
                    }
                }
            }
            RequestRedraw => {
                // Force a redraw to update the visualization immediately
                if let Some(_) = &self.scene {
                    self.redraw();
                }
            }
            SetTimeScale(scale) => {
                self.time_scale_goal = scale.clamp(0.1, 100.0);
                self.time_scale = self.time_scale.min(self.time_scale_goal);
                if let ControlState::Assembling { fast } | ControlState::Animating { fast } = &mut self.control_state {
                    *fast = self.time_scale_goal > 1.0;
                }
            }
            UpdateState(app_change) => {
                // In Show mode, ignore RestartApproach so the crucible's
                // mid-construction stage transitions (Pretensing/Falling)
                // don't yank the orbiting camera back to the default angle.
                if self.cycle.is_some()
                    && matches!(app_change, StateChange::RestartApproach)
                {
                    return;
                }
                match &app_change {
                    StateChange::SetControlState(control_state) => {
                        self.control_state = control_state.clone();
                        // Viewing never runs fast; an animation keeps the
                        // speed it had, a selection in it notwithstanding.
                        match &mut self.control_state {
                            ControlState::Viewing { .. } => (self.time_scale, self.time_scale_goal) = (1.0, 1.0),
                            ControlState::Animating { fast } => *fast = self.time_scale_goal > 1.0,
                            _ => {}
                        }
                    }
                    _ => {}
                }
                if let StateChange::JumpToFabric = &app_change {
                    if let Some(scene) = &mut self.scene {
                        scene.jump_to_fabric(&self.crucible.fabric);
                    }
                } else if let StateChange::BackToJoint = &app_change {
                    if let Some(scene) = &mut self.scene {
                        scene.back_to_joint(&self.crucible.fabric);
                    }
                } else if let StateChange::ToggleBackground = &app_change {
                    self.with_scene(|scene| scene.update_state(app_change.clone()));
                    RequestRedraw.send(&self.radio);
                } else if let StateChange::TogglePartsView = &app_change {
                    if let Some(scene) = &mut self.scene {
                        scene.toggle_parts_view(&self.crucible.fabric);
                    }
                    RequestRedraw.send(&self.radio);
                } else if let StateChange::ToggleAttachmentPoints = &app_change {
                    // Connector-less fabrics have no attachment points to show
                    if self.crucible.fabric.connector.is_some() {
                        // First toggle the state
                        self.with_scene(|scene| {
                            scene.update_state(app_change.clone());
                        });

                        // Then check if we toggled ON (not OFF)
                        let is_now_on = self
                            .with_scene(|scene| scene.render_style_shows_attachment_points())
                            .unwrap_or(false);

                        // The hardware was committed when the build ended;
                        // only its collisions depend on the current pose.
                        if is_now_on {
                            self.crucible.fabric.mark_connector_culprits();
                        }

                        RequestRedraw.send(&self.radio);
                    }
                } else {
                    self.with_scene(|scene| scene.update_state(app_change.clone()));
                }
            }
            PointerChanged(pointer_change) => {
                // Presses, releases and zooms restart the Show-mode dwell;
                // a held drag is covered in about_to_wait.
                let interaction =
                    !matches!(pointer_change, PointerChange::NoChange | PointerChange::Moved(_));
                if interaction {
                    if let Some(when) = self.cycle.as_mut().and_then(|c| c.advance_at.as_mut()) {
                        *when = Instant::now() + CYCLE_DWELL;
                    }
                }
                let pressed = self
                    .scene
                    .as_mut()
                    .and_then(|scene| scene.pointer_changed(pointer_change, &self.crucible.fabric));
                if let Some(event) = pressed {
                    // A button pressed in Show mode stays on this fabric.
                    if self.cycle.take().is_some() {
                        StateChange::SetShowMode(false).send(&self.radio);
                    }
                    event.send(&self.radio);
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            ToGpuPhysics => {
                if self.native.gpu_batch.is_none() {
                    if let Some(scene) = &self.scene {
                        let physics = self.crucible.physics.clone();
                        let batch = GpuBatch::parallelize(
                            &scene.wgpu.device,
                            &scene.wgpu.queue,
                            &[&self.crucible.fabric],
                            &physics,
                        );
                        self.native.gpu_batch = Some(batch);
                        StateChange::SetStageLabel("GPU Physics".to_string()).send(&self.radio);
                    }
                }
            }
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        // Handle events that don't need scene access
        match event {
            WindowEvent::CloseRequested => {
                event_loop.exit();
                return;
            }
            // Esc steps back: out of the parts view, or out of a selection,
            // a cable to its joint and a joint to nothing. Every other
            // control is a button; the web build and the show cycle take no keys.
            // In the gallery the arrows walk, Shift-P skirts the tables
            // or shows their machinery and Esc leaves; nothing else.
            WindowEvent::KeyboardInput { event: key, .. } if self.gallery.is_some() => {
                use winit::keyboard::{KeyCode, PhysicalKey};
                let gallery = self.gallery.as_mut().unwrap();
                gallery.hear();
                let arrows = &mut gallery.walker.arrows;
                let held = key.state.is_pressed();
                match key.physical_key {
                    #[cfg(not(target_arch = "wasm32"))]
                    PhysicalKey::Code(KeyCode::Escape) => event_loop.exit(),
                    PhysicalKey::Code(KeyCode::ArrowUp) => arrows.forward = held,
                    PhysicalKey::Code(KeyCode::ArrowDown) => arrows.back = held,
                    PhysicalKey::Code(KeyCode::ArrowLeft) => arrows.left = held,
                    PhysicalKey::Code(KeyCode::ArrowRight) => arrows.right = held,
                    PhysicalKey::Code(KeyCode::KeyP) if held && !key.repeat && self.gallery_shift => gallery.machinery = !gallery.machinery,
                    _ => {}
                }
                return;
            }
            // A two-finger swipe walks and turns; dragging looks round.
            WindowEvent::ModifiersChanged(modifiers) if self.gallery.is_some() => {
                self.gallery_ctrl = modifiers.state().control_key();
                self.gallery_shift = modifiers.state().shift_key();
                return;
            }
            WindowEvent::MouseWheel { delta, .. } if self.gallery.is_some() => {
                let walker = &mut self.gallery.as_mut().unwrap().walker;
                if self.gallery_ctrl {
                    let spread = match delta {
                        winit::event::MouseScrollDelta::PixelDelta(pixels) => -pixels.y as f32 * SCROLLED_PINCH,
                        winit::event::MouseScrollDelta::LineDelta(_, y) => -y * SCROLLED_PINCH * 30.0,
                    };
                    walker.pinch(spread);
                    return;
                }
                match delta {
                    winit::event::MouseScrollDelta::PixelDelta(pixels) => walker.swipe(pixels.x as f32, pixels.y as f32, false),
                    winit::event::MouseScrollDelta::LineDelta(x, y) => walker.swipe(x, y, true),
                }
                return;
            }
            WindowEvent::PinchGesture { delta, .. } if self.gallery.is_some() => {
                self.gallery.as_mut().unwrap().walker.pinch(delta as f32);
                return;
            }
            WindowEvent::MouseInput { state, button: winit::event::MouseButton::Left, .. } if self.gallery.is_some() => {
                self.gallery_press(state.is_pressed(), false);
                return;
            }
            // A finger: one taps and looks round as the mouse does, two
            // pinch to rise and sink.
            WindowEvent::Touch(touch) if self.gallery.is_some() => {
                use winit::event::TouchPhase::*;
                let at = (touch.location.x as f32, touch.location.y as f32);
                let spread = |touches: &[(u64, (f32, f32))]| match touches {
                    [(_, a), (_, b)] => Some((a.0 - b.0).hypot(a.1 - b.1)),
                    _ => None,
                };
                match touch.phase {
                    Started => {
                        self.gallery_touches.push((touch.id, at));
                        if self.gallery_touches.len() == 1 {
                            self.gallery_pointer = Some(at);
                            self.gallery_press(true, true);
                        } else {
                            self.gallery.as_mut().unwrap().walker.press(false, None);
                        }
                    }
                    Moved => {
                        let before = spread(&self.gallery_touches);
                        if let Some(finger) = self.gallery_touches.iter_mut().find(|(id, _)| *id == touch.id) {
                            finger.1 = at;
                        }
                        let walker = &mut self.gallery.as_mut().unwrap().walker;
                        match (self.gallery_touches.len(), before, spread(&self.gallery_touches)) {
                            (1, _, _) => {
                                self.gallery_pointer = Some(at);
                                walker.pointer_moved(at.0, at.1);
                            }
                            (_, Some(before), Some(after)) => walker.pinch((after - before) * TOUCH_PINCH),
                            _ => {}
                        }
                    }
                    Ended | Cancelled => {
                        let alone = self.gallery_touches.len() == 1;
                        self.gallery_touches.retain(|(id, _)| *id != touch.id);
                        if alone {
                            self.gallery_pointer = Some(at);
                            self.gallery_press(false, true);
                        }
                    }
                }
                return;
            }
            WindowEvent::CursorMoved { position, .. } if self.gallery.is_some() => {
                let pointer = (position.x as f32, position.y as f32);
                self.gallery_pointer = Some(pointer);
                self.gallery.as_mut().unwrap().walker.pointer_moved(pointer.0, pointer.1);
                return;
            }
            WindowEvent::Resized(physical_size) if self.gallery.is_some() => {
                self.with_scene(|scene| scene.resize(physical_size));
                return;
            }
            _ if self.gallery.is_some() => return,
            #[cfg(not(target_arch = "wasm32"))]
            WindowEvent::KeyboardInput { event: key, .. } => {
                let escape = key.physical_key == winit::keyboard::PhysicalKey::Code(winit::keyboard::KeyCode::Escape);
                if escape && key.state.is_pressed() && !key.repeat && self.cycle.is_none() {
                    self.step_back();
                }
                return;
            }
            _ => {}
        }

        // Early return if no scene
        if self.scene.is_none() {
            return;
        }

        // Let the pointer handler process the event first
        if self.pointer_handler.process_window_event(&event) {
            return; // Event was handled by the pointer handler
        }

        // Handle other window events that need scene access
        self.with_scene(|scene| match event {
            WindowEvent::Resized(physical_size) => scene.resize(physical_size),
            _ => {}
        });
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        // Process time-related updates regardless of scene existence
        let now = Instant::now();
        if let Some(gallery) = &mut self.gallery {
            // Real time, a long frame dropped rather than caught up.
            let seconds = now.duration_since(self.last_update).as_secs_f32().min(0.1);
            self.last_update = now;
            let iterations = (seconds * Age::iterations_per_second()).round() as usize;
            gallery.advance(seconds, iterations);
            if let Some(scene) = &mut self.scene {
                if let Err(error) = scene.redraw_gallery(gallery, seconds) {
                    eprintln!("Error redrawing gallery: {:?}", error);
                }
            }
            event_loop.set_control_flow(ControlFlow::wait_duration(Duration::from_millis(16)));
            return;
        }

        // FPS calculation with platform-specific adjustments
        self.frames_count += 1;
        let fps_elapsed = now.duration_since(self.fps_timer);

        // Only update FPS display once per second
        if fps_elapsed >= Duration::from_secs(1) {
            // Calculate frames per second with platform-specific adjustments
            #[cfg(target_arch = "wasm32")]
            let raw_frames_per_second = {
                // In WASM, we need to cap the reported FPS to avoid absurd values
                // This happens because the browser's requestAnimationFrame timing can be inconsistent
                let raw_fps = self.frames_count as f32 / fps_elapsed.as_secs_f32();
                f32::min(raw_fps, 120.0) // Cap at 120 FPS for display purposes
            };

            #[cfg(not(target_arch = "wasm32"))]
            let raw_frames_per_second = self.frames_count as f32 / fps_elapsed.as_secs_f32();

            // Store current FPS for dynamic iteration calculation with exponential smoothing
            // This prevents oscillation by gradually adapting to FPS changes
            let alpha = 0.15; // Smoothing factor (lower = more gradual, 0.1-0.2 works well)
            self.current_fps = alpha * raw_frames_per_second + (1.0 - alpha) * self.current_fps;

            // For display purposes, use the smoothed value
            let frames_per_second = self.current_fps;

            // Get fabric age and time scale
            let age = self.crucible.fabric.age;

            // Send the FPS update event
            StateChange::Time {
                frames_per_second,
                age,
                time_scale: self.time_scale,
            }
            .send(&self.radio);

            // Reset counters
            self.frames_count = 0;
            self.fps_timer = now;
        }

        // The camera's one step per frame. Show mode keeps the growing
        // structure framed while orbiting it; a plan run, or the assembly,
        // follows the build.
        // Once the user turns or zooms the view, the camera is theirs until
        // the next run.
        let running_plan = match &self.crucible.stage {
            crate::crucible::Stage::RunningPlan(executor) => Some(executor.stage()),
            _ => None,
        };
        let assembling = matches!(self.crucible.stage, crate::crucible::Stage::Assembling(_));
        let framing = if self.cycle.is_some() {
            Framing::Show { constructing: running_plan.is_some() }
        } else if let Some(stage) = running_plan {
            Framing::Construction { building: *stage == ExecutorStage::Building }
        } else if assembling {
            // Taken apart and put together on the crane: keep it framed, hook and all.
            Framing::Construction { building: false }
        } else {
            Framing::Still
        };
        let frame_secs = now.duration_since(self.last_update).as_secs_f32();
        let camera_animating = self
            .scene
            .as_mut()
            .map(|scene| scene.update_camera(frame_secs, &self.crucible.fabric, framing))
            .unwrap_or(false);

        // Show mode: when the dwell timer fires, send Run() for the next
        // fabric. The dwell only counts down after the user lets go.
        if let Some(cycle) = &mut self.cycle {
            if self.scene.as_ref().is_some_and(|scene| scene.camera_dragging()) {
                if let Some(when) = &mut cycle.advance_at {
                    *when = now + CYCLE_DWELL;
                }
            }
            if cycle.advance_at.map_or(false, |when| now >= when) {
                cycle.advance_at = None;
                cycle.index = (cycle.index + 1) % cycle.names.len();
                let next = cycle.names[cycle.index];
                LabEvent::Run(RunStyle::Fabric {
                    fabric_name: next,
                    record: None,
                    export_fps: 100.0,
                })
                .send(&self.radio);
            }
        }

        // Handle elapsed time since last update
        let elapsed = now.duration_since(self.last_update);

        // If too much time has passed, reset accumulated time to avoid spiral of death
        if elapsed > Duration::from_millis(100) {
            self.last_update = now;
            self.accumulated_time = Duration::from_secs(0);
            self.last_frame_secs = 0.016; // Reset to nominal
            return;
        }

        self.last_frame_secs = elapsed.as_secs_f32();
        self.last_update = now;

        // Cap elapsed time to avoid large time steps
        #[cfg(target_arch = "wasm32")]
        let capped_elapsed = std::cmp::min(elapsed, Duration::from_millis(16)); // ~60 FPS cap for WASM

        #[cfg(not(target_arch = "wasm32"))]
        let capped_elapsed = std::cmp::min(elapsed, Duration::from_millis(33)); // ~30 FPS cap for native

        self.accumulated_time += capped_elapsed;
        if self.time_scale < self.time_scale_goal {
            let speeding = FAST_FORWARD.powf(capped_elapsed.as_secs_f32() / SPEEDING_UP.0);
            self.time_scale = (self.time_scale * speeding).min(self.time_scale_goal);
        }

        // Define update interval (how often physics steps are taken)
        let update_interval = Duration::from_millis(10);

        // Check if animation/physics should be active
        let animate = !matches!(
            self.control_state,
            ControlState::Waiting | ControlState::Baking
        ) || camera_animating;

        // Limit updates per frame, and the time they take: fast-forward runs
        // as fast as the physics allows, and the picture keeps moving.
        let mut updates_this_frame = 0;
        let max_updates_per_frame = 3;
        let physics_started = Instant::now();

        while self.accumulated_time >= update_interval && updates_this_frame < max_updates_per_frame
        {
            if updates_this_frame > 0 && physics_started.elapsed() > PHYSICS_BUDGET {
                // What there was no time for is dropped, not caught up later.
                self.accumulated_time = Duration::ZERO;
                break;
            }
            self.accumulated_time -= update_interval;
            updates_this_frame += 1;

            // Real time: each update moves the fabric on by the update
            // interval, however many frames a second there are.
            let iterations_per_update = if animate {
                let seconds = update_interval.as_secs_f32();
                (self.time_scale * Age::iterations_per_second() * seconds).round() as usize
            } else {
                0
            };

            if iterations_per_update > 0 {
                #[cfg(not(target_arch = "wasm32"))]
                if let Some(batch) = &self.native.gpu_batch {
                    if let Some(scene) = &self.scene {
                        batch.step(&scene.wgpu.device, &scene.wgpu.queue, iterations_per_update as u32);
                        let positions = batch.read_positions(&scene.wgpu.device, &scene.wgpu.queue);
                        // Periodically check the GPU's frozen flag; if set, surface
                        // it once as a stage label so the user can tell "frozen"
                        // apart from "slow". Also print a y-range once per second
                        // so we can see whether the sphere is actually moving.
                        use std::sync::atomic::{AtomicU32, AtomicBool, Ordering};
                        static FRAME_COUNT: AtomicU32 = AtomicU32::new(0);
                        static FROZEN_REPORTED: AtomicBool = AtomicBool::new(false);
                        let n = FRAME_COUNT.fetch_add(1, Ordering::Relaxed);
                        if n % 60 == 0 {
                            if !FROZEN_REPORTED.load(Ordering::Relaxed) {
                                let frozen = batch.read_frozen(&scene.wgpu.device, &scene.wgpu.queue);
                                if frozen.iter().any(|&f| f) {
                                    FROZEN_REPORTED.store(true, Ordering::Relaxed);
                                    StateChange::SetStageLabel(
                                        "GPU Frozen (speed limit)".to_string(),
                                    )
                                    .send(&self.radio);
                                }
                            }
                            if !positions.is_empty() {
                                let y_max = positions.iter().map(|p| p.y).fold(f32::NEG_INFINITY, f32::max);
                                let y_min = positions.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
                                eprintln!(
                                    "[gpu-live] frame={} iters={} joints={} y=[{:.3},{:.3}]",
                                    n, iterations_per_update, positions.len(), y_min, y_max,
                                );
                            }
                        }
                        for (joint, pos) in self.crucible.fabric.joints.values_mut().zip(positions.iter()) {
                            joint.location = *pos;
                        }
                    }
                } else {
                    self.crucible.iterate(iterations_per_update);
                }
                #[cfg(target_arch = "wasm32")]
                self.crucible.iterate(iterations_per_update);
            }

            // Capture frame for animation export if enabled (works in all states)
            #[cfg(not(target_arch = "wasm32"))]
            if let Some(exporter) = &mut self.native.animation_exporter {
                let dominated = self.native.record_until.is_some_and(|Seconds(limit)| {
                    self.crucible.fabric.age.as_duration().as_secs_f32() >= limit
                });
                if dominated {
                    let frame_count = exporter.frame_count();
                    match exporter.stop() {
                        Ok(_) => eprintln!("Recording complete: {} frames", frame_count),
                        Err(e) => eprintln!("Error stopping animation export: {}", e),
                    }
                    self.native.record_until = None;
                    self.native.animation_exporter = None;
                } else {
                    exporter.tick(&self.crucible.fabric, iterations_per_update);
                }
            }
        }

        if updates_this_frame > 0 {
            let _ = self.redraw();
        }

        // Set platform-specific control flow
        #[cfg(target_arch = "wasm32")]
        event_loop.set_control_flow(ControlFlow::Poll);

        #[cfg(not(target_arch = "wasm32"))]
        event_loop.set_control_flow(if animate {
            ControlFlow::wait_duration(Duration::from_millis(16)) // ~60 FPS when animating
        } else {
            ControlFlow::Wait // Wait for events when not animating
        });
    }
}
