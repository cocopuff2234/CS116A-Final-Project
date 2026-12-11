//! Native orbit viewer for IBL scenes.

use std::{
    f32::consts::TAU,
    num::NonZeroU32,
    time::{Duration, Instant},
};

use glam::Vec3;
use minifb::{Key, KeyRepeat, MouseButton, MouseMode, ScaleMode, Window, WindowOptions};

use crate::{
    environment::EnvMap,
    film::display_rgb,
    ibl::{render_ibl_rows, IblSettings},
    Camera, Film, Scene,
};

const POLE_LIMIT: f32 = std::f32::consts::FRAC_PI_2 - 0.01;
const ORBIT_SPEED: f32 = 0.008; // radians per window pixel
const ZOOM_SPEED: f32 = 0.12;
const PREVIEW_LONG_EDGE: u32 = 128;
const IDLE_DELAY: Duration = Duration::from_millis(250);
const REFINE_BUDGET: Duration = Duration::from_millis(6);
const SAMPLES_PER_PASS: u32 = 8;
const DEFAULT_IDLE_SAMPLES: u32 = 64;

#[derive(Clone, Copy, PartialEq)]
struct Orbit {
    yaw: f32,
    pitch: f32,
    radius: f32,
    fov: f32,
}

impl Orbit {
    fn from_offset(offset: Vec3, fov: f32) -> Result<Self, String> {
        let radius = offset.length();
        if !radius.is_finite() || radius <= 0.0 {
            return Err(
                "The interactive camera needs a finite eye distinct from its target".into(),
            );
        }
        let direction = offset / radius;
        Ok(Self {
            yaw: direction.x.atan2(direction.z),
            pitch: direction
                .y
                .clamp(-1.0, 1.0)
                .asin()
                .clamp(-POLE_LIMIT, POLE_LIMIT),
            radius,
            fov,
        })
    }

    fn drag(&mut self, dx: f32, dy: f32) {
        // Skip zero deltas so a held, stationary mouse never dirties the view.
        if dx != 0.0 {
            self.yaw = (self.yaw - dx * ORBIT_SPEED).rem_euclid(TAU);
        }
        self.pitch = (self.pitch + dy * ORBIT_SPEED).clamp(-POLE_LIMIT, POLE_LIMIT);
    }

    fn zoom(&mut self, scroll: f32, start_fov: f32) {
        // Lens zoom changes the coverage of both the model and the infinitely distant panorama.
        let scale = (self.fov.to_radians() * 0.5).tan() * (-scroll * ZOOM_SPEED).exp();
        self.fov = (2.0 * scale.atan().to_degrees())
            .clamp(12.0_f32.min(start_fov), 125.0_f32.max(start_fov));
    }

    fn eye(self, target: Vec3) -> Vec3 {
        let (sin_yaw, cos_yaw) = self.yaw.sin_cos();
        let (sin_pitch, cos_pitch) = self.pitch.sin_cos();
        target + Vec3::new(sin_yaw * cos_pitch, sin_pitch, cos_yaw * cos_pitch) * self.radius
    }
}

struct Frame {
    film: Film,
    pixels: Vec<u32>,
}

impl Frame {
    fn new(width: u32, height: u32) -> Self {
        Self {
            film: Film::new(width, height),
            pixels: vec![0; (width * height) as usize],
        }
    }

    fn render(
        &mut self,
        camera: &Camera,
        scene: &Scene,
        env: &EnvMap,
        settings: IblSettings,
        exposure: f32,
    ) {
        let height = self.film.height();
        self.render_rows(camera, scene, env, settings, exposure, 0..height);
    }

    fn render_rows(
        &mut self,
        camera: &Camera,
        scene: &Scene,
        env: &EnvMap,
        settings: IblSettings,
        exposure: f32,
        rows: std::ops::Range<u32>,
    ) {
        render_ibl_rows(camera, &mut self.film, scene, env, settings, rows.clone());
        let width = self.film.width();
        for y in rows {
            let start = y as usize * width as usize;
            let row = &mut self.pixels[start..start + width as usize];
            for (x, pixel) in row.iter_mut().enumerate() {
                let [r, g, b] = display_rgb(self.film.get_pixel(x as u32, y), exposure);
                *pixel = u32::from_be_bytes([0, r, g, b]);
            }
        }
    }

    fn present(&self, window: &mut Window) -> Result<(), String> {
        window
            .update_with_buffer(
                &self.pixels,
                self.film.width() as usize,
                self.film.height() as usize,
            )
            .map_err(|error| format!("Could not present the interactive frame: {error}"))
    }
}

fn preview_dimensions(width: u32, height: u32) -> (u32, u32) {
    let long_edge = width.max(height);
    let preview_edge = long_edge.div_ceil(4).min(PREVIEW_LONG_EDGE);
    let scale = |n: u32| {
        // Round each dimension to the closest pixel without changing the camera aspect.
        let n = u64::from(n) * u64::from(preview_edge) + u64::from(long_edge) / 2;
        ((n / u64::from(long_edge)) as u32).max(1)
    };
    (scale(width), scale(height))
}

#[allow(clippy::too_many_arguments)] // Keep the viewer entry point consistent with the IBL caller.
pub(crate) fn run(
    camera: &Camera,
    target: Vec3,
    scene: &Scene,
    env: &EnvMap,
    settings: IblSettings,
    exposure: f32,
    width: u32,
    height: u32,
) -> Result<(), String> {
    if width == 0 || height == 0 || width.checked_mul(height).is_none() {
        return Err(
            "Interactive dimensions must be nonzero and width * height must fit in u32".into(),
        );
    }
    let initial = Orbit::from_offset(camera.eye() - target, camera.fov())?;
    let mut orbit = initial;
    let aspect = width as f32 / height as f32;
    let camera_for =
        |orbit: Orbit| Camera::new(orbit.eye(target), target, Vec3::Y, orbit.fov, aspect);
    let mut window = Window::new(
        "IBL Viewer | Left drag: orbit | Scroll: zoom | R: reset | Esc: close",
        width as usize,
        height as usize,
        WindowOptions {
            resize: false,
            scale_mode: ScaleMode::Stretch,
            ..WindowOptions::default()
        },
    )
    .map_err(|error| format!("Could not open the interactive viewer: {error}"))?;
    window.set_target_fps(60);

    let (preview_width, preview_height) = preview_dimensions(width, height);
    let mut preview = Frame::new(preview_width, preview_height);
    let mut full = None;
    let preview_settings = IblSettings {
        samples: NonZeroU32::MIN,
        ..settings
    };
    let idle_samples = settings.samples.get().max(DEFAULT_IDLE_SAMPLES);
    let mut accumulated = Vec::<Vec3>::new();
    let mut completed_samples = 0;

    let mut last_drag = None;
    let mut first_frame = true;
    let mut refine_at = None;
    let mut next_row = 0;
    while window.is_open() && !window.is_key_down(Key::Escape) {
        let before = orbit;
        let dragging = window.is_active() && window.get_mouse_down(MouseButton::Left);
        let mouse = if dragging {
            window.get_mouse_pos(MouseMode::Discard)
        } else {
            None
        };
        if let (Some((x, y)), Some((last_x, last_y))) = (mouse, last_drag) {
            orbit.drag(x - last_x, y - last_y);
        }
        last_drag = mouse;
        if window.is_active() {
            if let Some((_, scroll)) = window.get_scroll_wheel() {
                if scroll.is_finite() && scroll != 0.0 {
                    orbit.zoom(scroll, initial.fov);
                }
            }
            if window.is_key_pressed(Key::R, KeyRepeat::No) {
                orbit = initial;
            }
        }

        // Both minifb update methods pump input. Call just one per iteration so
        // scroll events are consumed once and idle iterations never retrace rays.
        if first_frame || orbit != before {
            preview.render(&camera_for(orbit), scene, env, preview_settings, exposure);
            preview.present(&mut window)?;
            first_frame = false;
            refine_at = Some(Instant::now() + IDLE_DELAY);
            next_row = 0;
            completed_samples = 0;
        } else if !dragging && refine_at.is_some_and(|when| Instant::now() >= when) {
            let full = full.get_or_insert_with(|| Frame::new(width, height));
            if accumulated.is_empty() {
                accumulated.resize(full.pixels.len(), Vec3::ZERO);
            }
            let pass_samples = (idle_samples - completed_samples).min(SAMPLES_PER_PASS);
            let pass_settings = IblSettings {
                samples: NonZeroU32::new(pass_samples).unwrap(),
                seed: settings.seed ^ u64::from(completed_samples).wrapping_mul(0xd6e8feb86659fd93),
                ..settings
            };
            let camera = camera_for(orbit);
            let deadline = Instant::now() + REFINE_BUDGET;
            // Accumulate independent passes in linear RGB, yielding to input between batches.
            loop {
                render_ibl_rows(
                    &camera,
                    &mut full.film,
                    scene,
                    env,
                    pass_settings,
                    next_row..next_row + 1,
                );
                for x in 0..width {
                    let index = (next_row * width + x) as usize;
                    let previous = if completed_samples == 0 {
                        Vec3::ZERO
                    } else {
                        accumulated[index]
                    };
                    let sum = previous + full.film.get_pixel(x, next_row) * pass_samples as f32;
                    accumulated[index] = sum;
                    let [r, g, b] =
                        display_rgb(sum / (completed_samples + pass_samples) as f32, exposure);
                    full.pixels[index] = u32::from_be_bytes([0, r, g, b]);
                }
                next_row += 1;
                if next_row == height || Instant::now() >= deadline {
                    break;
                }
            }
            if next_row == height {
                full.present(&mut window)?;
                next_row = 0;
                completed_samples += pass_samples;
                if completed_samples == idle_samples {
                    refine_at = None;
                }
            } else {
                window.update();
            }
        } else {
            window.update();
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orbit_reconstructs_eye_and_preserves_radius() {
        let target = Vec3::new(1.0, 2.0, 3.0);
        let offset = Vec3::new(-2.0, 1.5, 4.0);
        let mut orbit = Orbit::from_offset(offset, 68.0).unwrap();
        assert!((orbit.eye(target) - target - offset).length() < 1e-5);
        orbit.drag(200.0, 40.0);
        assert!(((orbit.eye(target) - target).length() - offset.length()).abs() < 1e-5);
    }

    #[test]
    fn pitch_stays_clear_of_both_poles() {
        let mut orbit = Orbit::from_offset(Vec3::Y, 68.0).unwrap();
        assert_eq!(orbit.pitch, POLE_LIMIT);
        orbit.drag(0.0, -1e4);
        assert_eq!(orbit.pitch, -POLE_LIMIT);
        orbit.drag(0.0, 1e4);
        assert_eq!(orbit.pitch, POLE_LIMIT);
    }

    #[test]
    fn zoom_changes_view_coverage_at_a_fixed_eye() {
        let mut orbit = Orbit::from_offset(Vec3::Z * 10.0, 68.0).unwrap();
        let edge = |o: Orbit| {
            Camera::new(o.eye(Vec3::ZERO), Vec3::ZERO, Vec3::Y, o.fov, 1.0)
                .ray(1.0, 0.5)
                .direction()
        };
        let original_edge = edge(orbit);
        orbit.zoom(-1.0, 68.0);
        assert!(orbit.fov > 68.0);
        assert!(edge(orbit).x.abs() > original_edge.x.abs());
        assert_eq!(orbit.eye(Vec3::ZERO), Vec3::Z * 10.0);
        orbit.zoom(1.0, 68.0);
        assert!((orbit.fov - 68.0).abs() < 1e-5);
        orbit.zoom(1e4, 68.0);
        assert_eq!(orbit.fov, 12.0);
        orbit.zoom(-1e4, 68.0);
        assert_eq!(orbit.fov, 125.0);
    }

    #[test]
    fn previews_scale_both_axes_without_zero_dimensions() {
        assert_eq!(preview_dimensions(640, 360), (128, 72));
        assert_eq!(preview_dimensions(1080, 1920), (72, 128));
        assert_eq!(preview_dimensions(1, 1), (1, 1));
        assert_eq!(preview_dimensions(1, 1920), (1, 128));
    }
}
