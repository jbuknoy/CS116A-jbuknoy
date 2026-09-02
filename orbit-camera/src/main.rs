// CS116A -- Orbit-camera demo: the spinning/orbiting cube, seen through an
// interactive Maya-style camera.
// =========================================================================
// The SCENE is the finished orbit exercise: a cube that orbits the origin
// while spinning on its own axis (model = orbit_rot * trans * spin_rot).
//
// The new part is the CAMERA. From the camera lecture, a camera is just the
// look-at triple (eye, target, up). Here the eye is never stored directly --
// instead we store three numbers and rebuild the triple every frame:
//
//   yaw   -- azimuth angle around the world Y axis (radians)
//   pitch -- elevation angle above the ground plane (radians)
//   dist  -- how far the eye sits from the pivot (the "boom length")
//
//   eye = pivot + dist * direction(yaw, pitch),      up hint = (0, 1, 0)
//
// The mouse edits those numbers (Maya-style):
//
//   Left mouse drag    TUMBLE -- orbit the camera around the pivot
//   Middle mouse drag  TRACK  -- pan the pivot in the camera's u-v plane
//   Scroll wheel       DOLLY  -- move the eye toward / away from the pivot
//
// Coordinate convention (matches the lecture decks): right-handed, y-up.
// =========================================================================

use macroquad::prelude::*;
// NOTE: Vec3 / Mat4 / vec3() above are the `glam` types, re-exported by
// macroquad. Same API as the `glam` examples in the lecture slides.

const ORBIT_RADIUS: f32 = 3.0; // how far the cube sits from the center
const ORBIT_CENTER: Vec3 = vec3(0.0, 0.0, 0.0); // the point the CUBE orbits

// -------------------------------------------------------------------------
// The interactive camera. `pivot` is the camera lecture's `target`; tumbling
// swings the eye around it on a sphere of radius `dist`, panning slides the
// pivot itself, and the dolly changes `dist`.
// -------------------------------------------------------------------------
struct OrbitCamera {
    pivot: Vec3, // what the camera looks at (and tumbles around)
    yaw: f32,    // radians around world Y; 0 puts the eye on +z
    pitch: f32,  // radians above the ground plane; + is up
    dist: f32,   // eye-to-pivot distance, world units
}

impl OrbitCamera {
    /// The home view -- same vantage point the orbit exercise hard-coded.
    fn home() -> Self {
        Self {
            pivot: vec3(0.0, 0.0, 0.0),
            yaw: 0.0,
            pitch: 0.57,
            dist: 13.0,
        }
    }

    /// Rebuild the eye point from (yaw, pitch, dist) -- spherical coordinates
    /// around the pivot. This is the whole trick: the mouse never moves the
    /// eye directly, it edits these three numbers.
    fn eye(&self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        self.pivot + self.dist * vec3(cp * sy, sp, cp * cy)
    }

    /// The camera's u (right) and v (true up) basis vectors -- built exactly
    /// like Camera::new in the lecture: w backward, u = up x w, v = w x u.
    fn basis(&self) -> (Vec3, Vec3) {
        let w = (self.eye() - self.pivot).normalize();
        let u = Vec3::Y.cross(w).normalize();
        let v = w.cross(u);
        (u, v)
    }

    /// LMB: orbit the eye around the pivot. Pitch is clamped short of the
    /// poles so the up hint (0,1,0) never becomes parallel to the view axis.
    fn tumble(&mut self, dx: f32, dy: f32) {
        const SENS: f32 = 0.008; // radians per pixel of mouse travel
        self.yaw -= dx * SENS;
        self.pitch = (self.pitch + dy * SENS).clamp(-1.5, 1.5);
    }

    /// MMB: slide the pivot in the camera's u-v plane ("grab the scene").
    /// Scaled by dist so the scene tracks the mouse at any zoom level.
    fn pan(&mut self, dx: f32, dy: f32) {
        const SENS: f32 = 0.0016; // world units per pixel, per unit of dist
        let (u, v) = self.basis();
        self.pivot += (-dx * u + dy * v) * SENS * self.dist;
    }

    /// Wheel: dolly the eye along the view axis. Multiplicative, so each
    /// notch zooms the same *fraction* -- and the eye never crosses the pivot.
    fn dolly(&mut self, wheel: f32) {
        let step = (wheel * 0.12).clamp(-0.4, 0.4);
        self.dist = (self.dist * (1.0 - step)).clamp(2.0, 60.0);
    }
}

// -------------------------------------------------------------------------
// The cube's model matrix -- the orbit exercise's Stage 3 answer: push out to
// the ring, spin about its own axis first, swing the whole offset around.
// -------------------------------------------------------------------------
fn model_matrix(spin: f32, orbit: f32) -> Mat4 {
    let trans = Mat4::from_translation(vec3(ORBIT_RADIUS, 0.0, 0.0));
    let spin_rot = Mat4::from_rotation_y(spin);
    let orbit_rot = Mat4::from_rotation_y(orbit);
    orbit_rot * trans * spin_rot
}

// -------------------------------------------------------------------------
// Scene / drawing plumbing.
// -------------------------------------------------------------------------

fn window_conf() -> Conf {
    Conf {
        window_title: "CS116A -- Orbit Camera".to_owned(),
        window_width: 1000,
        window_height: 700,
        ..Default::default()
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    let mut spin_angle: f32 = 0.0;
    let mut orbit_angle: f32 = 0.0;
    let spin_speed = 2.0_f32; // rad/s -- fast
    let orbit_speed = 0.6_f32; // rad/s -- slow

    let mut cam = OrbitCamera::home();
    let mut last_mouse = Vec2::from(mouse_position());

    let mut paused = false;
    let mut show_guide = true;
    let mut full_screen = false;

    loop {
        // --- input ------------------------------------------------------
        if is_key_pressed(KeyCode::Space) {
            paused = !paused;
        }
        if is_key_pressed(KeyCode::G) {
            show_guide = !show_guide;
        }
        if is_key_pressed(KeyCode::R) {
            cam = OrbitCamera::home();
        }
        if is_key_pressed(KeyCode::F) {
            full_screen = !full_screen;
            set_fullscreen(full_screen);
        }

        // Mouse deltas: how far the cursor moved since last frame.
        let mouse = Vec2::from(mouse_position());
        let delta = mouse - last_mouse;
        last_mouse = mouse;

        if is_mouse_button_down(MouseButton::Left) {
            cam.tumble(delta.x, delta.y);
        }
        if is_mouse_button_down(MouseButton::Middle) {
            cam.pan(delta.x, delta.y);
        }
        let (_, wheel_y) = mouse_wheel();
        if wheel_y != 0.0 {
            cam.dolly(wheel_y);
        }

        if !paused {
            let dt = get_frame_time();
            spin_angle += spin_speed * dt;
            orbit_angle += orbit_speed * dt;
        }

        let model = model_matrix(spin_angle, orbit_angle);

        // --- 3D scene, through the interactive camera -------------------
        clear_background(Color::from_rgba(24, 26, 32, 255));
        set_camera(&Camera3D {
            position: cam.eye(),
            up: vec3(0.0, 1.0, 0.0),
            target: cam.pivot,
            ..Default::default()
        });

        // Ground grid + world axes (x=red, y=green, z=blue).
        draw_grid(
            20,
            0.5,
            Color::from_rgba(60, 64, 74, 255),
            Color::from_rgba(45, 48, 56, 255),
        );
        draw_line_3d(Vec3::ZERO, vec3(2.0, 0.0, 0.0), RED);
        draw_line_3d(Vec3::ZERO, vec3(0.0, 2.0, 0.0), GREEN);
        draw_line_3d(Vec3::ZERO, vec3(0.0, 0.0, 2.0), BLUE);

        if show_guide {
            draw_orbit_ring(ORBIT_CENTER, ORBIT_RADIUS);
        }

        // The cube, transformed by `model` via macroquad's model stack.
        {
            let gl = unsafe { get_internal_gl() };
            gl.quad_gl.push_model_matrix(model);
        }
        draw_cube(
            Vec3::ZERO,
            vec3(1.0, 1.0, 1.0),
            None,
            Color::from_rgba(90, 140, 230, 255),
        );
        draw_cube_wires(
            Vec3::ZERO,
            vec3(1.0, 1.0, 1.0),
            Color::from_rgba(200, 220, 255, 255),
        );
        // The cube's LOCAL axes -- watch them spin as it travels.
        draw_line_3d(Vec3::ZERO, vec3(0.9, 0.0, 0.0), RED);
        draw_line_3d(Vec3::ZERO, vec3(0.0, 0.9, 0.0), GREEN);
        draw_line_3d(Vec3::ZERO, vec3(0.0, 0.0, 0.9), BLUE);
        {
            let gl = unsafe { get_internal_gl() };
            gl.quad_gl.pop_model_matrix();
        }

        // --- 2D overlay (screen space) ---------------------------------
        set_default_camera();
        draw_hud(&cam, paused, show_guide);

        next_frame().await;
    }
}

/// Draw the cube's orbit path as a ring of short segments in the x-z plane.
fn draw_orbit_ring(center: Vec3, radius: f32) {
    let seg = 64;
    let col = Color::from_rgba(120, 200, 120, 90);
    for i in 0..seg {
        let a0 = (i as f32) / (seg as f32) * std::f32::consts::TAU;
        let a1 = ((i + 1) as f32) / (seg as f32) * std::f32::consts::TAU;
        let p0 = center + vec3(radius * a0.cos(), 0.0, -radius * a0.sin());
        let p1 = center + vec3(radius * a1.cos(), 0.0, -radius * a1.sin());
        draw_line_3d(p0, p1, col);
    }
}

/// On-screen instructions + the live look-at parameters.
fn draw_hud(cam: &OrbitCamera, paused: bool, show_guide: bool) {
    let white = Color::from_rgba(235, 238, 245, 255);
    let dim = Color::from_rgba(150, 156, 168, 255);

    draw_text("CS116A -- Orbit Camera", 16.0, 28.0, 26.0, white);
    draw_text(
        "A Maya-style camera: the mouse edits (yaw, pitch, dist), and the look-at triple is rebuilt every frame.",
        16.0,
        52.0,
        18.0,
        dim,
    );

    // The live camera parameters -- the exact numbers Camera::new would take.
    let eye = cam.eye();
    draw_text("camera:", 16.0, 92.0, 20.0, white);
    for (i, line) in [
        format!("eye    = ({:6.2}, {:6.2}, {:6.2})", eye.x, eye.y, eye.z),
        format!(
            "target = ({:6.2}, {:6.2}, {:6.2})",
            cam.pivot.x, cam.pivot.y, cam.pivot.z
        ),
        format!(
            "yaw = {:5.2}   pitch = {:5.2}   dist = {:5.2}",
            cam.yaw, cam.pitch, cam.dist
        ),
    ]
    .iter()
    .enumerate()
    {
        draw_text(line, 32.0, 118.0 + i as f32 * 22.0, 20.0, white);
    }

    // Controls, bottom-left.
    let h = screen_height();
    draw_text(
        "[LMB drag] tumble   [MMB drag] pan   [wheel] dolly   [R] reset view",
        16.0,
        h - 44.0,
        20.0,
        dim,
    );
    draw_text(
        &format!(
            "[Space] {}   [G] guide: {}",
            if paused { "resume" } else { "pause" },
            if show_guide { "on" } else { "off" }
        ),
        16.0,
        h - 20.0,
        20.0,
        dim,
    );
}
