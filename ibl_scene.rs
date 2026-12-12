//! CLI and scene setup for the image-based lighting preview.

use std::{
    f32::consts::{PI, TAU},
    fs, io,
    num::NonZeroU32,
    path::{Path, PathBuf},
    time::Instant,
};

use glam::{Quat, Vec3};

use crate::{
    camera::Camera,
    environment::EnvMap,
    film::Film,
    ibl::{render_ibl, IblSettings},
    material::{Material, PointLight},
    obj::{load_obj, load_textured_obj, ObjError},
    plane::Plane,
    render::render_scene,
    scene::Scene,
    shape::Transform,
    sphere::Sphere,
};

pub const IBL_USAGE: &str = "Image-based lighting:\n  \
    cargo run --release --locked -- --myrka [--still]\n  \
    cargo run --release -- --ibl [--hdr PATH | --panorama PATH] [--obj PATH [--obj-color RRGGBB]] [--mirror-obj PATH]\n    \
    [--width 640] [--height 360] [--samples 16] [--exposure 0] [--yaw 0] [--fov 45] [--output renders]\n\
    Exposure is in stops; yaw is in degrees. Saves ibl.png in the output directory.\n\
    --panorama accepts a PNG or JPEG equirectangular image (limited dynamic range).\n\
    With no environment file, uses a built-in panorama. Without OBJ files, renders matte, mirror, and glass spheres.\n\
    Repeat --obj (matte) and --mirror-obj (mirror) for separate mesh parts in shared coordinates.\n\
    --obj-color sets the preceding matte OBJ's color as sRGB hex.\n\
    --shadow-catcher shows the full panorama and overlays contact shadows.\n\
    --evidence also saves a same-camera point-light baseline and raw HDR clipping comparison.\n\
    --subject-scale SCALE resizes OBJ meshes around their lowest point without reframing.\n\
    --interactive opens a preview: left-drag to orbit, wheel to zoom, R to reset, Esc to close.\n\
    --myrka opens the bundled Konzerthaus scene; --still saves a PNG instead.\n\
    --obj-textures DIR loads MTL colors and UV textures for the preceding --obj.\n\
    Export triangulated, Y-up text OBJ with normals and include UVs for textures.";

const VERTICAL_FOV: f32 = 45.0;
const SEED: u64 = 0x0116_a1b1;
const OBJ_EXPORT_HINT: &str =
    "Export a low-poly, triangulated, Y-up Wavefront OBJ (plain text) with vertex normals. Textures are ignored.";

#[derive(Debug, PartialEq)]
enum Finish {
    Matte,
    ColoredMatte(Vec3),
    Textured(PathBuf),
    Mirror,
}

#[derive(Debug)]
struct Options {
    hdr: Option<PathBuf>,
    panorama: Option<PathBuf>,
    meshes: Vec<(PathBuf, Finish)>,
    width: u32,
    height: u32,
    samples: NonZeroU32,
    exposure: f32,
    yaw_degrees: f32,
    fov: f32,
    subject_scale: f32,
    output: PathBuf,
    shadow_catcher: bool,
    interactive: bool,
    evidence: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            hdr: None,
            panorama: None,
            meshes: Vec::new(),
            width: 640,
            height: 360,
            samples: NonZeroU32::new(16).unwrap(),
            exposure: 0.0,
            yaw_degrees: 0.0,
            fov: VERTICAL_FOV,
            subject_scale: 1.0,
            output: PathBuf::from("renders"),
            shadow_catcher: false,
            interactive: false,
            evidence: false,
        }
    }
}

impl Options {
    fn myrka() -> Self {
        let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        let model = assets.join("myrka");
        Self {
            hdr: Some(assets.join("konzerthaus_4k.hdr")),
            meshes: vec![
                (
                    model.join("myrka-body.obj"),
                    Finish::Textured(model.join("textures")),
                ),
                (
                    model.join("myrka-jeans-preview.obj"),
                    Finish::ColoredMatte(parse_srgb_hex("243C63").expect("valid preset color")),
                ),
            ],
            width: 840,
            height: 700,
            samples: NonZeroU32::new(128).unwrap(),
            exposure: 0.75,
            fov: 68.0,
            subject_scale: 0.6,
            output: PathBuf::from("target/myrka-hero"),
            shadow_catcher: true,
            interactive: true,
            ..Self::default()
        }
    }

    fn parse(mut options: Self, args: &[String]) -> Result<Self, String> {
        let mut args = args.iter().map(String::as_str);
        while let Some(flag) = args.next() {
            if flag == "--shadow-catcher" {
                options.shadow_catcher = true;
                continue;
            }
            if flag == "--evidence" {
                options.evidence = true;
                continue;
            }
            if flag == "--interactive" || flag == "--still" {
                options.interactive = flag == "--interactive";
                continue;
            }
            let value = match flag {
                "--hdr" | "--panorama" | "--obj" | "--obj-color" | "--obj-textures"
                | "--mirror-obj" | "--width" | "--height" | "--samples" | "--exposure"
                | "--yaw" | "--fov" | "--subject-scale" | "--output" => args
                    .next()
                    .filter(|value| !value.is_empty() && !value.starts_with("--"))
                    .ok_or_else(|| format!("Missing value for {flag}"))?,
                _ => {
                    return Err(format!(
                        "Unknown IBL option '{flag}'. Use --ibl --help for usage."
                    ))
                }
            };
            let positive_integer = || {
                value
                    .parse::<NonZeroU32>()
                    .map_err(|_| format!("{flag} must be a positive integer (got '{value}')"))
            };
            let finite_number = || {
                value
                    .parse::<f32>()
                    .ok()
                    .filter(|number| number.is_finite())
                    .ok_or_else(|| format!("{flag} must be a finite number (got '{value}')"))
            };
            match flag {
                "--hdr" => options.hdr = Some(value.into()),
                "--panorama" => options.panorama = Some(value.into()),
                "--obj" => options.meshes.push((value.into(), Finish::Matte)),
                "--obj-color" => match options.meshes.last_mut() {
                    Some((_, finish)) if *finish == Finish::Matte => {
                        *finish = Finish::ColoredMatte(parse_srgb_hex(value)?);
                    }
                    _ => {
                        return Err("--obj-color requires a preceding --obj without a color".into())
                    }
                },
                "--obj-textures" => match options.meshes.last_mut() {
                    Some((_, finish)) if *finish == Finish::Matte => {
                        *finish = Finish::Textured(value.into());
                    }
                    _ => return Err("--obj-textures requires an unstyled preceding --obj".into()),
                },
                "--mirror-obj" => options.meshes.push((value.into(), Finish::Mirror)),
                "--width" => options.width = positive_integer()?.get(),
                "--height" => options.height = positive_integer()?.get(),
                "--samples" => options.samples = positive_integer()?,
                "--exposure" => options.exposure = finite_number()?,
                "--yaw" => options.yaw_degrees = finite_number()?,
                "--fov" => {
                    let fov = finite_number()?;
                    if fov <= 0.0 || fov >= 180.0 {
                        return Err("--fov must be between 0 and 180 degrees, exclusive".into());
                    }
                    options.fov = fov;
                }
                "--subject-scale" => {
                    let scale = finite_number()?;
                    if !(0.01..=10.0).contains(&scale) {
                        return Err("--subject-scale must be between 0.01 and 10".into());
                    }
                    options.subject_scale = scale;
                }
                "--output" => options.output = value.into(),
                _ => unreachable!(),
            }
        }
        if options.hdr.is_some() && options.panorama.is_some() {
            return Err("Use either --hdr or --panorama, not both".into());
        }
        if options.evidence && (options.interactive || options.shadow_catcher) {
            return Err("--evidence requires still mode with a visible ground plane".into());
        }
        // Film indexes pixels with u32 arithmetic.
        if options.width.checked_mul(options.height).is_none() {
            return Err("Image width * height must fit in u32".into());
        }
        Ok(options)
    }
}

fn parse_srgb_hex(value: &str) -> Result<Vec3, String> {
    let hex = value.strip_prefix('#').unwrap_or(value);
    let invalid = || format!("--obj-color expects six hex digits (got '{value}')");
    if hex.len() != 6 || !hex.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err(invalid());
    }
    let rgb = u32::from_str_radix(hex, 16).map_err(|_| invalid())?;
    let linear = |shift: u32| {
        let c = ((rgb >> shift) & 255) as f32 / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    Ok(Vec3::new(linear(16), linear(8), linear(0)))
}

/// Run the IBL viewer or save a still. `args` starts after `--ibl`.
pub fn run_ibl(args: &[String]) -> Result<(), String> {
    run_with_options(Options::default(), args)
}

pub fn run_myrka(args: &[String]) -> Result<(), String> {
    run_with_options(Options::myrka(), args)
}

fn run_with_options(defaults: Options, args: &[String]) -> Result<(), String> {
    if matches!(args, [flag] if flag == "--help" || flag == "-h") {
        println!("{IBL_USAGE}");
        return Ok(());
    }
    let options = Options::parse(defaults, args)?;
    let aspect = options.width as f32 / options.height as f32;
    let (mut scene, camera, ground_y, target) = if options.meshes.is_empty() {
        sphere_scene(aspect, options.fov)?
    } else {
        mesh_scene(&options.meshes, aspect, options.fov, options.subject_scale)?
    };
    if !options.shadow_catcher {
        add_ground(&mut scene, ground_y);
    }
    let env = match (&options.hdr, &options.panorama) {
        (Some(path), _) => EnvMap::load(path).map_err(|error| {
            format!("Failed to load HDR panorama '{}': {error}", path.display())
        })?,
        (None, Some(path)) => EnvMap::load_ldr(path)
            .map_err(|error| format!("Failed to load panorama '{}': {error}", path.display()))?,
        (None, None) => procedural_panorama()?,
    };
    let settings = IblSettings {
        samples: options.samples,
        yaw_radians: (options.yaw_degrees % 360.0).to_radians(),
        seed: SEED,
        shadow_catcher_y: options.shadow_catcher.then_some(ground_y),
    };
    if options.interactive {
        return crate::interactive::run(
            &camera,
            target,
            &scene,
            &env,
            settings,
            options.exposure,
            options.width,
            options.height,
        );
    }
    fs::create_dir_all(&options.output).map_err(|error| {
        format!(
            "Failed to create output directory '{}': {error}",
            options.output.display()
        )
    })?;

    let path = options.output.join("ibl.png");
    println!(
        "Rendering IBL ({}x{}, {} samples) to {} ...",
        options.width,
        options.height,
        options.samples,
        path.display()
    );
    let mut film = Film::new(options.width, options.height);
    let start = Instant::now();
    render_ibl(&camera, &mut film, &scene, &env, settings);
    println!("IBL tracing: {:.3} seconds", start.elapsed().as_secs_f64());
    if options.evidence {
        film.save_png(options.output.join("hdr-clipped.png"))
            .map_err(|error| format!("Failed to save raw HDR clipping comparison: {error:?}"))?;
    }
    film.save_png_tonemapped(&path, options.exposure)
        .map_err(|error| format!("Failed to save '{}': {error:?}", path.display()))?;
    println!("Saved {}", path.display());
    if options.evidence {
        scene.background = Vec3::new(0.10, 0.12, 0.16);
        let distance = (camera.eye() - target).length();
        scene.add_light(PointLight::new(
            target + Vec3::new(-0.7, 1.0, 0.9) * distance,
            Vec3::ONE,
            1.0,
        ));
        render_scene(&camera, &mut film, &scene);
        film.save_png(options.output.join("point-light.png"))
            .map_err(|error| format!("Failed to save point-light baseline: {error:?}"))?;
    }
    Ok(())
}

fn procedural_panorama() -> Result<EnvMap, String> {
    const WIDTH: u32 = 256;
    const HEIGHT: u32 = 128;
    let warm_direction = Vec3::new(-0.8, 0.55, 0.5).normalize();
    let cool_direction = Vec3::new(0.7, 0.5, -0.65).normalize();
    let mut pixels = Vec::with_capacity((WIDTH * HEIGHT) as usize);
    for y in 0..HEIGHT {
        let theta = PI * (y as f32 + 0.5) / HEIGHT as f32;
        let (sin_theta, cos_theta) = theta.sin_cos();
        for x in 0..WIDTH {
            let phi = TAU * ((x as f32 + 0.5) / WIDTH as f32 - 0.5);
            // Invert the environment's Y-up mapping at each texel center.
            let direction = Vec3::new(sin_theta * phi.sin(), cos_theta, -sin_theta * phi.cos());
            let horizon = (-18.0 * direction.y * direction.y).exp();
            // Broad HDR lobes keep the reflections distinct without needing tiny light sources.
            let warm = (12.0 * (direction.dot(warm_direction) - 1.0)).exp();
            let cool = (7.0 * (direction.dot(cool_direction) - 1.0)).exp();
            pixels.push(
                Vec3::new(0.06, 0.09, 0.17)
                    + Vec3::new(0.30, 0.25, 0.22) * horizon
                    + Vec3::new(7.0, 4.0, 1.8) * warm
                    + Vec3::new(1.0, 2.8, 5.0) * cool,
            );
        }
    }
    EnvMap::new(WIDTH, HEIGHT, pixels)
        .map_err(|error| format!("Failed to build procedural panorama: {error}"))
}

fn sphere_scene(aspect: f32, fov: f32) -> Result<(Scene, Camera, f32, Vec3), String> {
    let mut scene = Scene::new(Vec3::ZERO);
    for (x, material) in [
        (-2.15, Material::mirror(Vec3::splat(0.95))),
        (0.0, Material::glass(1.5)),
        (2.15, Material::matte(Vec3::new(0.55, 0.21, 0.11))),
    ] {
        scene.add_shape(Sphere::with_material(
            Transform::new(Vec3::new(x, 1.0, 0.0), Quat::IDENTITY, Vec3::ONE),
            material,
        ));
    }
    let camera = frame_camera(Vec3::Y, 3.2, aspect, fov)?;
    Ok((scene, camera, 0.0, Vec3::Y))
}

fn mesh_scene(
    inputs: &[(PathBuf, Finish)],
    aspect: f32,
    fov: f32,
    subject_scale: f32,
) -> Result<(Scene, Camera, f32, Vec3), String> {
    let mut meshes = Vec::with_capacity(inputs.len());
    let mut anchor = Vec3::splat(f32::INFINITY);
    let mut minimum = Vec3::splat(f32::INFINITY);
    let mut maximum = Vec3::splat(f32::NEG_INFINITY);
    for (path, finish) in inputs {
        let material = match finish {
            Finish::Matte => Material::matte(Vec3::new(0.55, 0.40, 0.28)),
            Finish::Textured(_) => Material::matte(Vec3::splat(0.65)),
            Finish::ColoredMatte(color) => Material::matte(*color),
            Finish::Mirror => Material::mirror(Vec3::splat(0.95)),
        };
        let mesh = match finish {
            Finish::Textured(root) => {
                if !root.is_dir() {
                    return Err(format!(
                        "Texture folder '{}' does not exist",
                        root.display()
                    ));
                }
                load_textured_obj(path, root, Transform::identity(), material)
            }
            _ => load_obj(path, Transform::identity(), material),
        }
        .map_err(|error| obj_import_error(path, error))?;
        if mesh.triangles.is_empty() {
            return Err(format!(
                "OBJ '{}' contains no triangle faces. {OBJ_EXPORT_HINT}",
                path.display()
            ));
        }
        // Keep the parts in their shared coordinates. Ignore unused vertices for framing.
        for triangle in &mesh.triangles {
            for position in triangle.verticies(&mesh.verticies) {
                if position.y < anchor.y {
                    anchor = position;
                }
                minimum = minimum.min(position);
                maximum = maximum.max(position);
            }
        }
        meshes.push(mesh);
    }
    let target = minimum * 0.5 + maximum * 0.5;
    let radius = (maximum * 0.5 - minimum * 0.5).length();
    let camera = frame_camera(target, radius, aspect, fov)?;
    let mut scene = Scene::new(Vec3::ZERO);
    for mut mesh in meshes {
        mesh.transform = Transform::new(
            anchor * (1.0 - subject_scale),
            Quat::IDENTITY,
            Vec3::splat(subject_scale),
        );
        scene.add_shape(mesh);
    }
    // Keep the original camera target so the interactive view starts with the same framing.
    Ok((scene, camera, minimum.y, target))
}

fn obj_import_error(path: &Path, error: ObjError) -> String {
    let detail = match &error {
        ObjError::Io(source) if source.kind() == io::ErrorKind::InvalidData => {
            format!("The file is not valid UTF-8 text and may be a binary asset. {OBJ_EXPORT_HINT}")
        }
        ObjError::Parse { .. } => format!("{error}. {OBJ_EXPORT_HINT}"),
        _ => return format!("Failed to import OBJ '{}': {error}", path.display()),
    };
    format!("Failed to import OBJ '{}': {detail}", path.display())
}

fn add_ground(scene: &mut Scene, y: f32) {
    scene.add_shape(Plane::new(
        Transform::new(Vec3::Y * y, Quat::IDENTITY, Vec3::ONE),
        Material::matte(Vec3::new(0.23, 0.25, 0.28)),
    ));
}

fn frame_camera(target: Vec3, radius: f32, aspect: f32, fov: f32) -> Result<Camera, String> {
    // Fit the bounding sphere in the narrower view angle, including portrait output.
    let half_angle = (fov.to_radians() * 0.5).tan();
    let distance = radius * 1.15 / (half_angle * aspect.min(1.0)).atan().sin();
    let eye = target + Vec3::new(0.2, 0.45, 3.0).normalize() * distance;
    if !eye.is_finite() || (target - eye).try_normalize().is_none() {
        return Err(
            "Cannot frame scene: geometry must have a finite, nonzero extent at a renderable scale"
                .into(),
        );
    }
    Ok(Camera::new(eye, target, Vec3::Y, fov, aspect))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Options, String> {
        Options::parse(
            Options::default(),
            &args.iter().map(|arg| arg.to_string()).collect::<Vec<_>>(),
        )
    }

    #[test]
    fn accepts_mixed_mesh_parts_with_or_without_hdr() {
        let mut args = vec![
            "--obj",
            "body.obj",
            "--mirror-obj",
            "trim.obj",
            "--obj",
            "coat.obj",
            "--width",
            "80",
            "--height",
            "60",
            "--samples",
            "4",
            "--yaw",
            "-90",
            "--exposure",
            "-1.5",
            "--output",
            "preview shots",
        ];
        assert!(parse(&args).unwrap().hdr.is_none());
        args.extend(["--hdr", "street.hdr"]);
        let options = parse(&args).unwrap();
        assert_eq!(options.hdr, Some("street.hdr".into()));
        assert_eq!(
            options.meshes,
            vec![
                ("body.obj".into(), Finish::Matte),
                ("trim.obj".into(), Finish::Mirror),
                ("coat.obj".into(), Finish::Matte),
            ]
        );
        assert_eq!(
            (options.width, options.height, options.samples.get()),
            (80, 60, 4)
        );
        assert_eq!((options.yaw_degrees, options.exposure), (-90.0, -1.5));
        assert_eq!(options.output, Path::new("preview shots"));
    }

    #[test]
    fn sets_only_the_preceding_matte_mesh_color_in_linear_rgb() {
        let options = parse(&[
            "--obj",
            "body.obj",
            "--obj",
            "jeans.obj",
            "--obj-color",
            "#0080FF",
        ])
        .unwrap();
        assert_eq!(options.meshes[0].1, Finish::Matte);
        let Finish::ColoredMatte(color) = options.meshes[1].1 else {
            panic!("missing jeans color")
        };
        assert!((color - Vec3::new(0.0, 0.21586, 1.0)).length() < 1e-5);
    }

    #[test]
    fn myrka_preset_uses_bundled_assets_and_opens_viewer_by_default() {
        let options = Options::myrka();
        assert!(options.interactive && options.shadow_catcher);
        assert!(options.hdr.as_ref().unwrap().is_file());
        assert_eq!(options.meshes.len(), 2);
        for (path, finish) in &options.meshes {
            assert!(path.is_file());
            if let Finish::Textured(root) = finish {
                assert!(root.is_dir());
            }
        }
        let options =
            Options::parse(options, &["--still".into(), "--samples".into(), "2".into()]).unwrap();
        assert!(!options.interactive);
        assert_eq!(options.samples.get(), 2);
    }

    #[test]
    fn interactive_is_opt_in() {
        assert!(!parse(&[]).unwrap().interactive);
        assert!(
            parse(&["--interactive", "--shadow-catcher"])
                .unwrap()
                .interactive
        );
    }

    #[test]
    fn shadow_catcher_is_opt_in() {
        assert!(!parse(&[]).unwrap().shadow_catcher);
        assert!(parse(&["--shadow-catcher"]).unwrap().shadow_catcher);
    }

    #[test]
    fn rejects_invalid_options() {
        for args in [
            &["--ibl"][..],
            &["--hdr"],
            &["--hdr", "a.hdr", "--panorama", "b.png"],
            &["--obj", "--samples", "4"],
            &["--obj-color", "243C63"],
            &["--mirror-obj", "trim.obj", "--obj-color", "243C63"],
            &["--obj", "jeans.obj", "--obj-color", "nothex"],
            &["--samples", "0"],
            &["--width", "0"],
            &["--height", "-1"],
            &["--width", "4294967295", "--height", "2"],
            &["--exposure", "NaN"],
            &["--yaw", "inf"],
            &["--fov", "0"],
            &["--fov", "180"],
            &["--subject-scale", "0"],
        ] {
            assert!(parse(args).is_err(), "accepted {args:?}");
        }
    }

    #[test]
    fn demo_uses_only_the_environment_and_includes_ground() {
        let (mut scene, camera, ground_y, _) = sphere_scene(16.0 / 9.0, VERTICAL_FOV).unwrap();
        add_ground(&mut scene, ground_y);
        assert!(scene.lights.is_empty());
        assert_eq!(scene.shapes.len(), 4);
        assert!(scene.shapes[3].hit(&camera.ray(0.5, 1.0)).is_some());
        assert!(procedural_panorama().is_ok());
    }

    #[test]
    fn subject_scale_preserves_camera_and_lowest_vertex() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let path = root.join("assets/kenney_furniture/chair.obj");
        let inputs = [(path.clone(), Finish::Matte)];
        let (_, initial_camera, initial_ground, _) =
            mesh_scene(&inputs, 1.0, VERTICAL_FOV, 1.0).unwrap();
        let (scene, camera, ground, _) = mesh_scene(&inputs, 1.0, VERTICAL_FOV, 0.6).unwrap();
        let mesh = load_obj(path, Transform::identity(), Material::matte(Vec3::ONE)).unwrap();
        let lowest = mesh
            .triangles()
            .iter()
            .flat_map(|t| t.verticies(mesh.verticies()))
            .min_by(|a, b| a.y.total_cmp(&b.y))
            .unwrap();
        let transform = scene.shapes[0].transform();
        assert_eq!(transform.scale, Vec3::splat(0.6));
        assert!((transform.matrix().transform_point3(lowest) - lowest).length() < 1e-5);
        assert_eq!(camera.eye(), initial_camera.eye());
        assert_eq!(camera.forward(), initial_camera.forward());
        assert_eq!(ground, initial_ground);
    }

    #[test]
    fn frames_combined_mesh_parts_in_portrait_and_places_ground_below_them() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let inputs = [
            (
                root.join("assets/kenney_furniture/chair.obj"),
                Finish::Matte,
            ),
            (root.join("table.obj"), Finish::Mirror),
        ];
        let aspect = 0.6;
        let (mut scene, camera, ground_y, _) =
            mesh_scene(&inputs, aspect, VERTICAL_FOV, 1.0).unwrap();
        add_ground(&mut scene, ground_y);
        assert!(scene.lights.is_empty());
        assert_eq!(scene.shapes.len(), 3);
        let ground_y = scene.shapes[2].transform().translation.y;
        let half_height = (camera.fov().to_radians() * 0.5).tan();
        let mut lowest_y = f32::INFINITY;
        for (path, _) in &inputs {
            let mesh = load_obj(path, Transform::identity(), Material::matte(Vec3::ONE)).unwrap();
            for triangle in &mesh.triangles {
                for point in triangle.verticies(&mesh.verticies) {
                    lowest_y = lowest_y.min(point.y);
                    let relative = point - camera.eye();
                    let depth = relative.dot(camera.forward());
                    assert!(depth > 0.0);
                    assert!(relative.dot(camera.right()).abs() < depth * half_height * aspect);
                    assert!(relative.dot(camera.up()).abs() < depth * half_height);
                }
            }
        }
        assert_eq!(ground_y, lowest_y);
    }

    #[test]
    fn invalid_text_obj_error_suggests_reexport_instead_of_renaming() {
        let error = obj_import_error(
            Path::new("model.obj"),
            ObjError::Io(io::Error::new(io::ErrorKind::InvalidData, "not UTF-8")),
        );
        for text in ["model.obj", "binary", "triangulated", "Y-up", "normals"] {
            assert!(error.contains(text), "{error}");
        }
    }
}
