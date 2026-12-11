// Erik Thompson, CS116A, Professor Smith
// Assignments 2 and 3 - Main Program
// With no arguments, renders the original five sphere scenes.
// With --obj, renders imported meshes from three camera angles.
// -------------------------------------------------------------
use std::{env, fs, path::PathBuf, time::Instant};

use glam::{Quat, Vec3};
use ray_tracer::{
    earth_scene::render_earth,
    ibl_scene::{run_ibl, IBL_USAGE},
    mesh_demos::render_demos,
    obj_scene::ObjScene,
    render::render_scene,
};
use ray_tracer::{Camera, Film, Material, Plane, PointLight, Scene, Sphere, Transform};

const WIDTH: u32 = 1024;
const HEIGHT: u32 = 768;

fn make_scene(mode: usize) -> Scene {
    // Change the lighting and materials for each  image.
    let background = match mode {
        1 => Vec3::new(0.015, 0.02, 0.045),
        2 => Vec3::new(0.055, 0.035, 0.02),
        3 => Vec3::new(0.02, 0.025, 0.03),
        _ => Vec3::new(0.025, 0.03, 0.04),
    };
    let mut scene = Scene::new(background);
    let floor_material = Material::new(Vec3::new(0.32, 0.34, 0.38), Vec3::splat(0.15), 24.0);
    scene.add_shape(Plane::new(Transform::identity(), floor_material));

    // Colors used by the images that contain different colored spheres.
    let colors = [
        Vec3::new(0.90, 0.12, 0.08),
        Vec3::new(0.08, 0.42, 0.95),
        Vec3::new(0.10, 0.78, 0.36),
        Vec3::new(0.95, 0.55, 0.08),
    ];
    // The fifth image keeps the color constant and varies shininess.
    let shininess = if mode == 4 {
        [4.0, 16.0, 64.0, 256.0]
    } else {
        [48.0; 4]
    };
    let same_color = Vec3::new(0.26, 0.62, 0.95);
    // Give every sphere a different position and size.
    // The y position equals the radius so that each sphere rests on the plane.
    let positions = [
        Vec3::new(-3.00, 0.85, -4.3),
        Vec3::new(-1.00, 1.25, -5.0),
        Vec3::new(1.10, 0.70, -4.0),
        Vec3::new(3.20, 1.05, -4.7),
    ];
    let radii = [0.85, 1.25, 0.70, 1.05];

    for i in 0..4 {
        let color = if mode == 4 { same_color } else { colors[i] };
        let material = Material::new(
            color,
            // Mode 3 demonstrates Lambert shading by removing specular light.
            if mode == 3 {
                Vec3::ZERO
            } else {
                Vec3::splat(if mode == 2 { 0.18 } else { 0.5 })
            },
            shininess[i],
        );
        let transform = Transform::new(positions[i], Quat::IDENTITY, Vec3::splat(radii[i]));
        scene.add_shape(Sphere::with_material(transform, material));
    }

    // Every scene has two point lights, but their positions and colors vary.
    match mode {
        1 => {
            scene.add_light(PointLight::new(
                Vec3::new(-4.0, 7.0, 3.0),
                Vec3::new(1.0, 0.78, 0.62),
                1.25,
            ));
            scene.add_light(PointLight::new(
                Vec3::new(5.0, 3.0, -1.0),
                Vec3::new(0.45, 0.60, 1.0),
                0.75,
            ));
        }
        2 => {
            scene.add_light(PointLight::new(
                Vec3::new(0.0, 8.0, 1.0),
                Vec3::new(1.0, 0.95, 0.82),
                1.35,
            ));
            scene.add_light(PointLight::new(
                Vec3::new(-5.0, 2.0, -3.0),
                Vec3::new(0.55, 0.65, 1.0),
                0.35,
            ));
        }
        3 => {
            scene.add_light(PointLight::new(Vec3::new(-4.0, 6.0, 2.0), Vec3::ONE, 1.1));
            scene.add_light(PointLight::new(
                Vec3::new(4.0, 4.0, 0.0),
                Vec3::new(0.75, 0.85, 1.0),
                0.55,
            ));
        }
        _ => {
            scene.add_light(PointLight::new(Vec3::new(-4.0, 6.0, 2.0), Vec3::ONE, 1.1));
            scene.add_light(PointLight::new(
                Vec3::new(4.0, 4.0, 0.0),
                Vec3::new(0.75, 0.85, 1.0),
                0.55,
            ));
        }
    }
    scene
}

fn render_sphere_scenes() -> Result<(), ray_tracer::FilmError> {
    let camera = Camera::new(
        Vec3::new(0.0, 3.4, 6.8),
        Vec3::new(0.0, 1.0, -4.5),
        Vec3::Y,
        48.0,
        WIDTH as f32 / HEIGHT as f32,
    );
    // Produce three Blinn-Phong images, one Lambert image, and one
    // same-color shininess comparison image.
    for mode in 0..5 {
        let scene = make_scene(mode);
        let mut film = Film::with_background(WIDTH, HEIGHT, scene.background);
        render_scene(&camera, &mut film, &scene);
        film.save_png(format!("render_{}.png", mode + 1))?;
    }
    Ok(())
}

struct ObjRenderOptions {
    paths: Vec<PathBuf>,
    frame_paths: Vec<PathBuf>,
    output: PathBuf,
    width: u32,
    height: u32,
    mesh_demos: bool,
    assignment: bool,
    earth: bool,
    texture: Option<PathBuf>,
}

impl ObjRenderOptions {
    fn parse(arguments: &[String]) -> Result<Self, String> {
        let mut options = Self {
            paths: Vec::new(),
            frame_paths: Vec::new(),
            output: PathBuf::from("renders"),
            width: 640,
            height: 480,
            mesh_demos: false,
            assignment: false,
            earth: false,
            texture: None,
        };
        let mut arguments = arguments.iter();
        while let Some(flag) = arguments.next() {
            match flag.as_str() {
                "--mesh-demos" => options.mesh_demos = true,
                "--assignment" => options.assignment = true,
                "--earth" => options.earth = true,
                "--obj" | "--frame" | "--output" | "--width" | "--height" | "--texture" => {
                    let value = arguments
                        .next()
                        .ok_or_else(|| format!("Missing value for {flag}"))?;
                    match flag.as_str() {
                        "--obj" => options.paths.push(PathBuf::from(value)),
                        "--frame" => options.frame_paths.push(PathBuf::from(value)),
                        "--output" => options.output = PathBuf::from(value),
                        "--texture" => options.texture = Some(PathBuf::from(value)),
                        _ => {
                            let size = value
                                .parse::<u32>()
                                .ok()
                                .filter(|size| *size > 0)
                                .ok_or_else(|| format!("{flag} must be a positive integer"))?;
                            if flag == "--width" {
                                options.width = size;
                            } else {
                                options.height = size;
                            }
                        }
                    }
                }
                _ => return Err(format!("Unknown option '{flag}'. Use --help for usage.")),
            }
        }
        if [options.mesh_demos, options.assignment, options.earth]
            .into_iter()
            .filter(|enabled| *enabled)
            .count()
            > 1
        {
            return Err("Choose only one of --earth, --mesh-demos, or --assignment.".into());
        }
        if options.texture.is_some() && !options.earth {
            return Err("--texture requires --earth.".into());
        }
        if (options.mesh_demos || options.assignment || options.earth)
            && (!options.paths.is_empty() || !options.frame_paths.is_empty())
        {
            return Err("Demo modes cannot be combined with --obj or --frame.".into());
        }
        if options.paths.is_empty() && !options.mesh_demos && !options.assignment && !options.earth
        {
            return Err(
                "Provide --obj, --earth, --mesh-demos, or --assignment. Use --help for usage."
                    .into(),
            );
        }
        if options.width.checked_mul(options.height).is_none() {
            return Err("Image width * height must fit in u32.".into());
        }
        Ok(options)
    }
}

fn render_obj_views(options: ObjRenderOptions) -> Result<(), String> {
    let imported = ObjScene::load_framed(&options.paths, &options.frame_paths)
        .map_err(|error| error.to_string())?;
    fs::create_dir_all(&options.output)
        .map_err(|error| format!("Cannot create {}: {error}", options.output.display()))?;
    println!(
        "Rendering {} x {} pixels per view using a linear triangle search.",
        options.width, options.height
    );
    let cameras = imported.cameras(options.width as f32 / options.height as f32);
    for (index, camera) in cameras.iter().enumerate() {
        let path = options.output.join(format!("mesh_view_{}.png", index + 1));
        println!("Rendering view {} to {} ...", index + 1, path.display());
        let start = Instant::now();
        let mut film = Film::new(options.width, options.height);
        render_scene(camera, &mut film, &imported.scene);
        film.save_png(&path)
            .map_err(|error| format!("Cannot save {}: {error:?}", path.display()))?;
        println!(
            "Saved {} ({:.1}s)",
            path.display(),
            start.elapsed().as_secs_f32()
        );
    }
    Ok(())
}

fn render_public_model(output: &std::path::Path, width: u32, height: u32) -> Result<(), String> {
    let model = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/kenney_furniture/chair.obj");
    let imported = ObjScene::load(&[model]).map_err(|error| error.to_string())?;
    let aspect = width as f32 / height as f32;
    let half_angle = 22.5_f32.to_radians();
    let limiting_angle = half_angle.min((half_angle.tan() * aspect).atan());
    // Fit the complete model rather than using the tighter vase/table composition.
    let distance = imported.radius / limiting_angle.sin() * 1.1;
    let camera = Camera::new(
        imported.target + Vec3::new(1.0, 0.65, -2.0).normalize() * distance,
        imported.target,
        Vec3::Y,
        45.0,
        aspect,
    );
    fs::create_dir_all(output).map_err(|error| error.to_string())?;
    let mut film = Film::new(width, height);
    render_scene(&camera, &mut film, &imported.scene);
    let path = output.join("public_domain_chair.png");
    film.save_png(&path)
        .map_err(|error| format!("Cannot save {}: {error:?}", path.display()))?;
    println!("Saved {} (Kenney Furniture Kit, CC0)", path.display());
    Ok(())
}

fn render_assignment(options: ObjRenderOptions) -> Result<(), String> {
    render_demos(
        &options.output.join("mesh_tests"),
        options.width,
        options.height,
    )?;
    render_public_model(
        &options.output.join("public_model"),
        options.width,
        options.height,
    )?;
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let vase = root.join("vase.obj");
    let table = root.join("table.obj");
    render_obj_views(ObjRenderOptions {
        paths: vec![vase.clone(), table.clone(), root.join("backdrop.obj")],
        frame_paths: vec![vase, table],
        output: options.output.join("final_scene"),
        ..options
    })
}

fn run() -> Result<(), String> {
    let arguments: Vec<String> = env::args().skip(1).collect();
    if arguments.is_empty() {
        return render_sphere_scenes().map_err(|error| format!("Sphere render failed: {error:?}"));
    }
    if arguments.len() == 1 && matches!(arguments[0].as_str(), "--help" | "-h") {
        println!("{IBL_USAGE}\n");
        println!("Usage:\n  cargo run --release\n  cargo run --release -- --obj scene.obj [--obj another.obj] [--frame scene.obj] [--output renders] [--width 640] [--height 480]\n  cargo run --release -- --mesh-demos [--output renders] [--width 640] [--height 480]\n  cargo run --release -- --assignment [--output submission] [--width 1024] [--height 768]\n\nNo arguments renders the original sphere scenes.\nOBJ mode renders three views with three lights. Export Y-up, triangulated geometry with normals.\nRepeat --obj for separate objects with different materials; keep their shared scene coordinates.\nRepeat --frame with imported paths to frame only those objects, excluding a large backdrop.\nExisting mesh_view_1.png through mesh_view_3.png in the output directory are overwritten.");
        println!("\nTexture mapping Option 1:\n  cargo run --release -- --earth [--texture assets/earth-map.jpg] [--output renders] [--width 1024] [--height 768]\nEarth mode saves earth.png, overwriting an existing image with that name.\nWithout --texture, the bundled NASA Earth map is used.");
        return Ok(());
    }
    if arguments[0] == "--ibl" {
        return run_ibl(&arguments[1..]);
    }
    let options = ObjRenderOptions::parse(&arguments)?;
    if options.earth {
        let texture = options.texture.unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/earth-map.jpg")
        });
        println!(
            "Rendering Earth to {} ...",
            options.output.join("earth.png").display()
        );
        let start = Instant::now();
        render_earth(&texture, &options.output, options.width, options.height)?;
        println!("Saved earth.png ({:.1}s)", start.elapsed().as_secs_f32());
        Ok(())
    } else if options.assignment {
        render_assignment(options)
    } else if options.mesh_demos {
        render_demos(&options.output, options.width, options.height)
    } else {
        render_obj_views(options)
    }
}

fn main() {
    if let Err(error) = run() {
        eprintln!("Error: {error}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    #[test]
    fn obj_options_use_defaults() {
        let options = ObjRenderOptions::parse(&args(&["--obj", "scene.obj"])).unwrap();
        assert_eq!(options.paths, vec![PathBuf::from("scene.obj")]);
        assert_eq!(options.output, PathBuf::from("renders"));
        assert_eq!((options.width, options.height), (640, 480));
    }

    #[test]
    fn obj_options_accept_multiple_files_and_custom_output() {
        let options = ObjRenderOptions::parse(&args(&[
            "--obj",
            "vase.obj",
            "--obj",
            "table.obj",
            "--frame",
            "vase.obj",
            "--frame",
            "table.obj",
            "--output",
            "preview",
            "--width",
            "320",
            "--height",
            "240",
        ]))
        .unwrap();
        assert_eq!(options.paths.len(), 2);
        assert_eq!(options.frame_paths, options.paths);
        assert_eq!(options.output, PathBuf::from("preview"));
        assert_eq!((options.width, options.height), (320, 240));
    }

    #[test]
    fn assignment_and_mesh_demo_modes_need_no_obj_argument() {
        let options =
            ObjRenderOptions::parse(&args(&["--assignment", "--output", "submission"])).unwrap();
        assert!(options.assignment);
        assert_eq!(options.output, PathBuf::from("submission"));
        let options = ObjRenderOptions::parse(&args(&["--mesh-demos"])).unwrap();
        assert!(options.mesh_demos);
    }

    #[test]
    fn earth_options_accept_default_or_custom_texture() {
        let options = ObjRenderOptions::parse(&args(&["--earth"])).unwrap();
        assert!(options.earth);
        assert!(options.texture.is_none());
        let options = ObjRenderOptions::parse(&args(&[
            "--earth",
            "--texture",
            "grid.png",
            "--width",
            "1024",
            "--height",
            "768",
        ]))
        .unwrap();
        assert_eq!(options.texture, Some(PathBuf::from("grid.png")));
        assert_eq!((options.width, options.height), (1024, 768));
    }

    #[test]
    fn obj_options_reject_invalid_arguments() {
        for arguments in [
            vec!["--obj"],
            vec!["--width", "0"],
            vec!["--height", "-1"],
            vec!["--width", "hello"],
            vec!["--unknown"],
            vec!["--output", "renders"],
            vec!["--assignment", "--mesh-demos"],
            vec!["--earth", "--assignment"],
            vec!["--earth", "--mesh-demos"],
            vec!["--earth", "--obj", "scene.obj"],
            vec!["--earth", "--frame", "scene.obj"],
            vec!["--texture", "earth.jpg"],
            vec!["--earth", "--texture"],
            vec!["--earth", "--width", "0"],
            vec!["--mesh-demos", "--obj", "scene.obj"],
            vec!["--assignment", "--frame", "vase.obj"],
            vec!["--mesh-demos", "--width", "4294967295", "--height", "2"],
        ] {
            assert!(ObjRenderOptions::parse(&args(&arguments)).is_err());
        }
    }
}
