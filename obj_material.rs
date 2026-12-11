//! Wavefront material loading and texture sampling for OBJ meshes.
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::{Arc, LazyLock},
};

use glam::{Vec2, Vec3};
use image::RgbaImage;

use crate::material::Material;

const CUTOUT_THRESHOLD: f32 = 0.5;

#[derive(Clone, Debug)]
pub(crate) struct ObjSurface {
    pub(crate) material: Material,
    diffuse: Option<(Arc<Texture>, Vec3)>,
    opacity: Option<(Arc<Texture>, bool)>,
    emission: Option<(Arc<Texture>, Vec3)>,
    dissolve: f32,
}

impl ObjSurface {
    /// Sample OBJ UVs (bottom origin), clamping to the image edges. `None` means a cutout.
    /// Without usable UVs, use the base material and scalar dissolve only.
    pub(crate) fn sample(&self, uv: Option<Vec2>) -> Option<Material> {
        let uv = uv.filter(|uv| uv.is_finite());
        let mask = match (&self.opacity, uv) {
            (Some((texture, use_alpha)), Some(uv)) => texture.mask(uv, *use_alpha),
            _ => 1.0,
        };
        if self.dissolve * mask < CUTOUT_THRESHOLD {
            return None;
        }

        let mut material = self.material;
        if let Some(uv) = uv {
            if let Some((texture, tint)) = &self.diffuse {
                material.diffuse = *tint * texture.color(uv);
            }
            if let Some((texture, tint)) = &self.emission {
                material.emission = *tint * texture.color(uv);
            }
        }
        Some(material)
    }
}

/// Read the OBJ's `mtllib` entries in order. Later definitions of the same name win.
/// Missing libraries and explicit maps warn to stderr; other surfaces remain usable.
pub(crate) fn load_materials(
    obj_path: &Path,
    libraries: &[&str],
    texture_root: &Path,
    fallback: Material,
) -> HashMap<String, ObjSurface> {
    let directory = obj_path.parent().unwrap_or_else(|| Path::new(""));
    let mut surfaces = HashMap::new();
    let mut textures = TextureCache::new();
    for library in libraries {
        let path = directory.join(unquote(library).replace('\\', "/"));
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) => {
                eprintln!(
                    "OBJ {}: cannot read MTL {}: {error}",
                    obj_path.display(),
                    path.display()
                );
                continue;
            }
        };
        let mut current = None;
        let mut finish = |name: &str, fields: MtlFields<'_>| {
            let surface = fields.load(name, &path, texture_root, fallback, &mut textures);
            surfaces.insert(name.to_owned(), surface);
        };
        for line in text.trim_start_matches('\u{feff}').lines() {
            let line = line.split('#').next().unwrap_or_default().trim();
            let Some((key, value)) = line.split_once(char::is_whitespace) else {
                continue;
            };
            let value = value.trim();
            if key == "newmtl" {
                if let Some((name, fields)) = current.take() {
                    finish(name, fields);
                }
                if !value.is_empty() {
                    current = Some((value, MtlFields::default()));
                }
            } else if let Some((_, fields)) = &mut current {
                fields.set(key, value);
            }
        }
        if let Some((name, fields)) = current {
            finish(name, fields);
        }
    }
    surfaces
}

#[derive(Default)]
struct MtlFields<'a> {
    kd: Option<Vec3>,
    ke: Option<Vec3>,
    d: Option<f32>,
    map_kd: Option<&'a str>,
    map_d: Option<&'a str>,
    map_ke: Option<&'a str>,
}

impl<'a> MtlFields<'a> {
    fn set(&mut self, key: &str, value: &'a str) {
        let mut words = value.split_whitespace();
        let mut number = || words.next()?.parse::<f32>().ok().filter(|n| n.is_finite());
        let mut rgb = || Some(Vec3::new(number()?, number()?, number()?).max(Vec3::ZERO));
        match key {
            "Kd" => self.kd = rgb().or(self.kd),
            "Ke" => self.ke = rgb().or(self.ke),
            "d" => {
                self.d = value
                    .strip_prefix("-halo")
                    .unwrap_or(value)
                    .split_whitespace()
                    .next()
                    .and_then(|word| word.parse::<f32>().ok())
                    .filter(|n| n.is_finite())
                    .map(|n| n.clamp(0.0, 1.0))
                    .or(self.d);
            }
            "map_Kd" => self.map_kd = Some(value),
            "map_d" => self.map_d = Some(value),
            "map_Ke" => self.map_ke = Some(value),
            _ => {}
        }
    }

    fn load(
        self,
        name: &str,
        mtl_path: &Path,
        root: &Path,
        fallback: Material,
        cache: &mut TextureCache,
    ) -> ObjSurface {
        let mut map = |key, filename: Option<&str>| {
            let filename = filename?;
            match resolve_texture(mtl_path, root, filename, cache) {
                Ok(texture) => Some(texture),
                Err(error) => {
                    eprintln!(
                        "MTL {} [{name}]: {key} {filename}: {error}",
                        mtl_path.display()
                    );
                    None
                }
            }
        };
        let diffuse = map("map_Kd", self.map_kd);
        let opacity = map("map_d", self.map_d);
        let emission = map("map_Ke", self.map_ke);
        let diffuse = diffuse
            .map(|texture| (texture, self.kd.unwrap_or(Vec3::ONE)))
            .or_else(|| {
                let path = root.join(myrka_diffuse(name)?);
                if !path.is_file() {
                    return None;
                }
                match decode_texture(&path, cache) {
                    // These are replacement albedos for flat export placeholders, not authored tints.
                    Ok(texture) => Some((texture, Vec3::ONE)),
                    Err(error) => {
                        eprintln!("MTL {} [{name}]: {error}", mtl_path.display());
                        None
                    }
                }
            });
        let opacity = opacity.map(|texture| {
            let shared = diffuse
                .as_ref()
                .is_some_and(|(color, _)| Arc::ptr_eq(color, &texture));
            // An opaque alpha channel on a shared color image still means opaque.
            // Dedicated masks with no useful alpha are interpreted as luminance data.
            let use_alpha = texture.has_cutout_alpha || (shared && texture.has_alpha);
            (texture, use_alpha)
        });
        ObjSurface {
            material: Material {
                diffuse: self.kd.unwrap_or(fallback.diffuse),
                emission: self.ke.unwrap_or(fallback.emission),
                ..fallback
            },
            diffuse,
            opacity,
            emission: emission.map(|texture| (texture, self.ke.unwrap_or(Vec3::ONE))),
            dissolve: self.d.unwrap_or(1.0),
        }
    }
}

fn myrka_diffuse(name: &str) -> Option<&'static str> {
    Some(match name {
        "Arm_Warmers" => "ArmWarmers_Text.png",
        "BodyMAT" => "Body_Text.png",
        "Collar" => "Collar_TEXT.png",
        "EyeMAT" => "Eye_Text.png",
        "Head" => "HeadLips_Text.png",
        "Planti4Legs_MAT" => "Legs_Text.png",
        "Tail" => "Tail_Text.png",
        _ => return None,
    })
}

fn unquote(value: &str) -> &str {
    value
        .strip_prefix('"')
        .and_then(|value| value.strip_suffix('"'))
        .unwrap_or(value)
}

type TextureCache = HashMap<PathBuf, Arc<Texture>>;

fn resolve_texture(
    mtl_path: &Path,
    root: &Path,
    filename: &str,
    cache: &mut TextureCache,
) -> Result<Arc<Texture>, String> {
    let filename = unquote(filename).replace('\\', "/");
    let relative = Path::new(&filename);
    let basename = relative.file_name().ok_or("missing texture filename")?;
    let under_root = root.join(basename);
    // A drive prefix may occur partway through a Blender export's relative-looking path.
    if filename.contains(':') || relative.has_root() {
        return decode_texture(&under_root, cache);
    }
    let local = mtl_path.with_file_name(relative);
    match decode_texture(&local, cache) {
        Ok(texture) => Ok(texture),
        Err(local_error) => decode_texture(&under_root, cache)
            .map_err(|root_error| format!("{local_error}; {root_error}")),
    }
}

fn decode_texture(path: &Path, cache: &mut TextureCache) -> Result<Arc<Texture>, String> {
    let error =
        |reason: &dyn std::fmt::Display| format!("cannot load {}: {reason}", path.display());
    let canonical = path.canonicalize().map_err(|e| error(&e))?;
    if let Some(texture) = cache.get(&canonical) {
        return Ok(Arc::clone(texture));
    }
    let image = image::open(&canonical).map_err(|e| error(&e))?;
    let has_alpha = image.color().has_alpha();
    let pixels = image.into_rgba8();
    if pixels.width() == 0 || pixels.height() == 0 {
        return Err(error(&"empty image"));
    }
    let texture = Arc::new(Texture {
        has_alpha,
        has_cutout_alpha: has_alpha && pixels.pixels().any(|p| p[3] < 255),
        pixels,
    });
    cache.insert(canonical, Arc::clone(&texture));
    Ok(texture)
}

#[derive(Debug)]
struct Texture {
    pixels: RgbaImage,
    has_alpha: bool,
    has_cutout_alpha: bool,
}

impl Texture {
    fn filter<T>(
        &self,
        uv: Vec2,
        decode: impl Fn([u8; 4]) -> T,
        lerp: impl Fn(T, T, f32) -> T,
    ) -> T {
        let (width, height) = self.pixels.dimensions();
        let uv = uv.clamp(Vec2::ZERO, Vec2::ONE);
        let x = uv.x * width as f32 - 0.5;
        let y = (1.0 - uv.y) * height as f32 - 0.5;
        let x0 = x.floor();
        let y0 = y.floor();
        let texel = |x: f32, y: f32| {
            decode(
                self.pixels
                    .get_pixel((x as u32).min(width - 1), (y as u32).min(height - 1))
                    .0,
            )
        };
        let top = lerp(texel(x0, y0), texel(x0 + 1.0, y0), x - x0);
        let bottom = lerp(texel(x0, y0 + 1.0), texel(x0 + 1.0, y0 + 1.0), x - x0);
        lerp(top, bottom, y - y0)
    }

    fn color(&self, uv: Vec2) -> Vec3 {
        static LINEAR: LazyLock<[f32; 256]> = LazyLock::new(|| {
            std::array::from_fn(|i| {
                let srgb = i as f32 / 255.0;
                if srgb <= 0.04045 {
                    srgb / 12.92
                } else {
                    ((srgb + 0.055) / 1.055).powf(2.4)
                }
            })
        });
        let linear = &*LINEAR;
        self.filter(
            uv,
            |[r, g, b, _]| Vec3::new(linear[r as usize], linear[g as usize], linear[b as usize]),
            Vec3::lerp,
        )
    }

    fn mask(&self, uv: Vec2, use_alpha: bool) -> f32 {
        self.filter(
            uv,
            |[r, g, b, a]| {
                if use_alpha {
                    a as f32 / 255.0
                } else {
                    Vec3::new(r as f32, g as f32, b as f32).dot(Vec3::new(0.2126, 0.7152, 0.0722))
                        / 255.0
                }
            },
            |a, b, t| a + (b - a) * t,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct Fixture(PathBuf);

    impl Fixture {
        fn new() -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let path = std::env::temp_dir().join(format!(
                "ray-tracer-mtl-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }

        fn png(&self, name: &str, top: [u8; 4], bottom: [u8; 4]) {
            RgbaImage::from_fn(1, 2, |_, y| Rgba(if y == 0 { top } else { bottom }))
                .save(self.0.join(name))
                .unwrap();
        }

        fn load(&self, mtl: &str) -> HashMap<String, ObjSurface> {
            fs::write(self.0.join("model.mtl"), mtl).unwrap();
            load_materials(
                &self.0.join("model.obj"),
                &["model.mtl"],
                &self.0.join("textures"),
                Material::new(Vec3::splat(0.2), Vec3::splat(0.3), 8.0),
            )
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn diffuse_is_linear_filtered_and_uses_obj_bottom_origin() {
        let f = Fixture::new();
        f.png("base color.png", [255, 0, 0, 255], [128, 0, 0, 255]);
        let surfaces = f.load("newmtl Paint\nKd 0.5 1 1\nmap_Kd \"base color.png\" # local file");
        let paint = &surfaces["Paint"];
        let at = |v| paint.sample(Some(Vec2::new(0.5, v))).unwrap().diffuse;
        assert_eq!(at(1.0), Vec3::new(0.5, 0.0, 0.0));
        assert!((at(0.0).x - 0.107_930_25).abs() < 1e-6);
        assert!((at(0.5).x - (at(0.0).x + at(1.0).x) * 0.5).abs() < 1e-6);
        assert_eq!(paint.sample(None), Some(paint.material));
        assert_eq!(paint.material.specular, Vec3::splat(0.3));
    }

    #[test]
    fn uses_shared_alpha_and_dedicated_luminance_and_skips_glass() {
        let f = Fixture::new();
        f.png("shared.png", [0, 0, 0, 255], [255, 255, 255, 0]);
        f.png("opaque.png", [0, 0, 0, 255], [255, 255, 255, 255]);
        let surfaces = f.load(
            "newmtl Shared\nmap_Kd shared.png\nmap_d ./shared.png\n\
             newmtl SharedOpaque\nmap_Kd opaque.png\nmap_d ./opaque.png\n\
             newmtl Hair.001\nKd 0.016141 0.526062 0.596176\nmap_d opaque.png\n\
             newmtl Eyeglass\nd 0.133487\n\
             newmtl Faded\nd 0.7\nmap_d opaque.png",
        );
        let top = Some(Vec2::new(0.5, 1.0));
        let bottom = Some(Vec2::new(0.5, 0.0));
        assert!(surfaces["Shared"].sample(top).is_some());
        assert!(surfaces["Shared"].sample(bottom).is_none());
        assert!(surfaces["SharedOpaque"].sample(top).is_some());
        let hair = &surfaces["Hair.001"];
        assert!(hair.sample(top).is_none());
        assert_eq!(hair.sample(bottom), Some(hair.material));
        assert_eq!(
            hair.material.diffuse,
            Vec3::new(0.016141, 0.526062, 0.596176)
        );
        assert!(surfaces["Eyeglass"].sample(None).is_none());
        assert!(surfaces["Faded"].sample(Some(Vec2::splat(0.5))).is_none());
        assert!(surfaces["Faded"].sample(bottom).is_some());
    }

    #[test]
    fn resolves_creator_paths_and_uses_exact_name_fallbacks() {
        let f = Fixture::new();
        fs::create_dir(f.0.join("textures")).unwrap();
        f.png(
            "textures/HeadLips_Text.png",
            [255, 0, 0, 255],
            [255, 0, 0, 255],
        );
        f.png("textures/eye glow.png", [0, 0, 255, 255], [0, 0, 255, 255]);
        f.png(
            "textures/Legs_Text.png",
            [255, 255, 255, 255],
            [255, 255, 255, 255],
        );
        let surfaces = f.load(
            "newmtl Head\nKd 0.8 0.8 0.8\n\
             newmtl EyeMAT\nmap_Ke export/K:\\Creator\\eye glow.png\n\
             newmtl Planti4Legs_MAT.001\nKd 0 0 0.04\n\
             newmtl Missing\nmap_Kd not-found.png\nmap_d not-found.png",
        );
        let uv = Some(Vec2::splat(0.5));
        assert_eq!(surfaces["Head"].sample(uv).unwrap().diffuse, Vec3::X);
        assert_eq!(surfaces["Head"].material.diffuse, Vec3::splat(0.8));
        assert_eq!(surfaces["EyeMAT"].sample(uv).unwrap().emission, Vec3::Z);
        assert_eq!(
            surfaces["Planti4Legs_MAT.001"].sample(uv).unwrap().diffuse,
            Vec3::Z * 0.04
        );
        assert_eq!(
            surfaces["Missing"].sample(uv).unwrap().diffuse,
            Vec3::splat(0.2)
        );
    }
}
