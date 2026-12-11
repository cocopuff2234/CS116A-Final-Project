# CS116A Final Project — Image-Based Lighting with HDRI Maps

**Erik Thompson · CS116A · Approved project: lighting a modified character with a real HDR environment.**

A single **high-dynamic-range equirectangular panorama** lights Myrka, appears in reflections, and supplies the background. There are no point lights in the IBL render. The project extends the course Rust ray tracer; image decoding and windowing use crates, but the ray tracing, diffuse sampling, reflection, refraction, and tone mapping are implemented here.

![Myrka at Konzerthaus, lit by the Konzerthaus HDRI](submission/final-project/hero.png)

## Build and run

From the repository root, with stable Rust and Cargo:

```sh
cargo test --locked --all-targets
cargo run --release --locked -- --ibl --output target/ibl-demo
cargo run --release --locked -- --ibl --interactive
```

These commands need no external scene assets: the demo generates a test panorama and mirror, glass, and matte spheres. The viewer needs a desktop windowing session. **Left-drag** orbits, **scroll** changes the lens field of view, **R** resets, and **Esc** closes the viewer. The still command writes `target/ibl-demo/ibl.png`.

### Use a real HDRI and reproduce the comparisons

Download Greg Zaal's CC0 [Konzerthaus 4K Radiance HDR](https://dl.polyhaven.org/file/ph-assets/HDRIs/hdr/4k/konzerthaus_4k.hdr) ([Poly Haven asset page](https://polyhaven.com/a/konzerthaus)) and save it as `konzerthaus_4k.hdr` in the repository root. Then run:

```sh
cargo run --release --locked -- --ibl --hdr konzerthaus_4k.hdr --evidence --width 960 --height 540 --samples 96 --output submission/final-project
```

| Submission image | What it demonstrates |
| --- | --- |
| [Hero: Myrka at Konzerthaus](submission/final-project/hero.png) | The modified character composited into the HDR panorama, with a contact shadow and separate indigo jeans. |
| [Before: original point-light shading](submission/final-project/point-light.png) | The same sphere geometry, camera, and 960 × 540 framing, but with a point light, flat background, and the legacy shader. |
| [After: HDRI-only lighting](submission/final-project/ibl.png) | The panorama lights the diffuse sphere and appears in the mirror and through the glass. |
| [Artifact: raw HDR clipping](submission/final-project/hdr-clipped.png) | The same linear render as the “after” image, written directly to PNG channels. The reflected sky clips to white. The “after” image fixes the artifact using exposure, Reinhard tone mapping, and display gamma. |

`--hdr` preserves Radiance values above 1. `--panorama` accepts an ordinary PNG or JPEG for experimentation, but it cannot recover real HDR highlights. `--exposure` is in stops, and `--yaw` rotates the same map for lighting, reflections, and the backdrop.

### Reproduce the character shot

Use Y-up, triangulated Wavefront OBJ exports with UVs and normals. Place the edited body OBJ and its MTL in `myrka/`, along with `myrka-jeans.obj` and the `textures/` directory. Export body and jeans in the same coordinates, with the shoe removed from the body. The jeans initially overlapped the body, so the hero uses a separate jeans copy offset outward by 0.012 model units. To reproduce that copy from the unoffset export, run the included helper with Node.js:

```sh
node submission/final-project/offset-jeans.cjs myrka/myrka-jeans.obj myrka/myrka-jeans-preview.obj
cargo run --release --locked -- --ibl --shadow-catcher --hdr konzerthaus_4k.hdr --obj myrka/myrka-body.obj --obj-textures myrka/textures --obj myrka/myrka-jeans-preview.obj --obj-color 243C63 --subject-scale 0.6 --fov 68 --width 840 --height 700 --samples 128 --exposure 0.75 --output target/myrka-hero
```

**Character credit:** [RavenWolf (Free Blender Model)](https://sketchfab.com/3d-models/ravenwolf-free-blender-model-eba3906091264739b3f062dbef3942d9) by [kayla fox](https://sketchfab.com/kaylafox), licensed [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). The source archive contains `WolfGirlSketchfab.obj`, its MTL, and textures. Erik Thompson adapted it in Blender by adding jeans, removing the shoe, and changing colors. The original listing does not contain those edits; the edited exports and texture pack are still local and need to be included or linked separately for the grader. `EarFloof_Text.png` is missing from the supplied texture pack, so its material uses a fallback color. The procedural sphere demo and all comparison images are reproducible without Myrka.

## Technique and course connections

- **Lecture 17: Image-Based Lighting; Texture Mapping.** [`environment.rs`](environment.rs) maps a unit ray direction to equirectangular UVs using `atan2` and `acos`, then filters the float-valued HDR texels. A ray that misses returns the radiance in that direction.
- **Sampling and Distributed Ray Tracing; Refraction.** [`ibl.rs`](ibl.rs) uses cosine-weighted hemisphere samples for diffuse illumination, shadow rays for visibility, and reflected or refracted rays for specular surfaces. Glass uses Snell's law, Schlick Fresnel, and total internal reflection. The renderer averages samples in linear RGB before [`film.rs`](film.rs) maps each exposed channel `c` to `c / (1 + c)` and applies display gamma.
- **Meshes, Mesh Rendering, Texture Mapping, and BVHs.** [`obj.rs`](obj.rs) and [`obj_material.rs`](obj_material.rs) load geometry and UV materials. [`polymesh.rs`](polymesh.rs) accelerates the character's triangle intersections. [`ibl_scene.rs`](ibl_scene.rs) assembles the scene, and [`interactive.rs`](interactive.rs) progressively refines the preview after input stops. The shadow catcher darkens the visible photograph near contact; it does not replace the photographed paving with an opaque plane.

### Measurement

Single run per row on Windows, release build, **Intel Core Ultra 5 225F**, **one tracing thread**. Timing is the program's `IBL tracing` duration; it excludes map loading, mesh and BVH construction, and PNG writing.

| Scene | Resolution | Samples/pixel | Mesh triangles | Trace time |
| --- | ---: | ---: | ---: | ---: |
| Konzerthaus sphere comparison | 960 × 540 | 96 | 0 (analytic spheres and plane) | 14.812 s |
| Myrka hero | 840 × 700 | 128 | 105,897 | 16.889 s |

### Academic references

1. James F. Blinn and Martin E. Newell, “Texture and Reflection in Computer Generated Images,” *Communications of the ACM* 19(10), 1976. [DOI](https://doi.org/10.1145/360349.360353). The reflection mapping idea is used for direction-indexed environment lookup.
2. Paul Debevec, “Rendering Synthetic Objects into Real Scenes: Bridging Traditional and Image-Based Graphics with Global Illumination and High Dynamic Range Photography,” *SIGGRAPH*, 1998. [Project and paper](https://www.pauldebevec.com/Research/IBL/). The photographed lighting and differential compositing ideas inform the IBL setup and simplified contact-shadow composite.
3. Matt Pharr, Wenzel Jakob, and Greg Humphreys, *Physically Based Rendering: From Theory to Implementation*, 4th ed., MIT Press, 2023. [Sampling chapter](https://pbr-book.org/4ed/Sampling_Algorithms/Sampling_Multidimensional_Functions). Cosine-weighted hemisphere sampling simplifies the Lambertian estimate and explains why blocked samples count as zero.
4. Erik Reinhard, Michael Stark, Peter Shirley, and James Ferwerda, “Photographic Tone Reproduction for Digital Images,” *ACM Transactions on Graphics* 21(3), 2002. [DOI](https://doi.org/10.1145/566654.566575). The renderer uses the paper's simple compression curve to preserve highlight detail that raw clipping loses.

### Submission items still open

- Provide the edited Myrka scene files, exports, and required textures in the repository or via a grader-accessible link that carries the attribution and license above.
- Build the poster in the instructor's template, include the images, measurement conditions, and three academic references, and submit its source and PDF.
- Record and narrate the five-minute 1080p video, upload it to Canvas, and add its link here. Prepare the timed three-minute in-class presentation and explain how the references informed the code.

## Earlier coursework: point-lit OBJ workflow

The renderer supports indexed triangle meshes, independent vertex-normal indices,
Möller–Trumbore triangle intersection, barycentric normal interpolation, BVH-accelerated
triangle search, shadows, and a simplified OBJ reader. No additional dependencies
are required beyond those in `Cargo.toml`.

The OBJ rendering entry point imports geometry, adds three point lights, frames the
scene bounds, and renders three camera angles. It does not import Blender cameras,
lights, materials, or textures.

### Commands

Run commands from the project directory with a working Rust/Cargo installation.

```sh
cargo test --all-targets
cargo run --release -- --help
```

Once `scene.obj` has been exported, start with a small preview:

```sh
cargo run --release -- --obj scene.obj --output previews --width 320 --height 240
```

Render a larger set of images:

```sh
cargo run --release -- --obj scene.obj --output renders --width 1024 --height 768
```

Both commands produce `mesh_view_1.png`, `mesh_view_2.png`, and `mesh_view_3.png`
in the chosen directory. Existing files with those names are overwritten. The
default size is 640 × 480 and the default directory is `renders`.

To give the vase, table, and backdrop different materials, export them separately
with their shared world-space placement intact:

```sh
cargo run --release -- --obj vase.obj --obj table.obj --obj backdrop.obj --output renders
```

Materials are assigned in argument order: terracotta, brown, then gray-blue. One
combined OBJ gets one material. OBJ object/group names and MTL files are ignored.
Do not recenter individual objects when exporting separate files.

With no command-line arguments, the original five sphere scenes are still rendered:

```sh
cargo run --release
```

### Blender export checklist

1. Create the vase, table, and backdrop. The BVH accelerates camera and shadow rays.
2. Set smooth/hard shading deliberately, and check that face normals point outward.
   The importer uses the exported normals rather than recomputing them.
3. Triangulate every exported face, using the exporter option or a Triangulate
   modifier. Quads and n-gons are rejected, not automatically triangulated.
4. Export Wavefront OBJ with normals enabled. Faces must contain `v//vn` or
   `v/vt/vn` references. Texture indices may be present but are ignored.
5. Export with **Y up** (for Blender, typically Forward **-Z**, Up **Y**) so the
   geometry matches the renderer's `Vec3::Y` camera-up convention. Include object
   transforms in the export and preserve relative placement.
6. Export selected mesh objects only. Lights and cameras are recreated in Rust;
   exporting them will not transfer their settings to this renderer.

The reader accepts positive one-based indices and negative relative indices.
Referenced positions and normals must appear before the face that uses them.
Malformed data reports a line number. Vertices use exactly three finite coordinates;
normals must be finite and nonzero. Missing normals are an error.

### Where to adjust the scene

- `indexed_triangle.rs`: triangle indices, triangle hit test, interpolated normals.
- `polymesh.rs`: mesh storage, transforms, nearest triangle search, material.
- `obj.rs`: OBJ file reading, parsing, and error reporting.
- `obj_scene.rs`: material palette, three lights, bounds-based camera framing,
  and three camera offsets.
- `main.rs`: command-line arguments, image resolution, and output filenames.

The default cameras frame **all imported geometry**. To exclude a large backdrop
from framing while still rendering it, repeat `--frame` for the subject files:

```sh
cargo run --release -- --obj vase.obj --obj table.obj --obj backdrop.obj --frame vase.obj --frame table.obj --output previews --width 640 --height 480
```

Each `--frame` path must also appear as an `--obj` path. Without `--frame`, all
imported meshes affect framing. Framing also determines the light placement scale.
The three cameras view the scene from negative Z, with front lights on that side;
a backdrop behind the subject should be on positive Z in renderer coordinates.
You can customize `ObjScene.target`, `radius`, and camera offsets in `obj_scene.rs`
for artistic composition. Auto-framing does not import Blender's camera setup.
The lights stay fixed while the three camera views render.

### Historical mesh assignment notes

Rust infrastructure does not replace rendering and recording the assignment's
examples. You still need to render a verified public-domain/CC0 model, create and
export your modeled scene, produce the three final views, and record the demo.
The assignment also asks for hardcoded hard-edge/smooth-edge render tests; those
have intentionally not been added in this implementation pass.

## Validation status

Unit tests cover triangle hits, interpolation, mesh transforms, OBJ parsing,
scene setup, small in-memory renders, and command-line argument validation.
Validated on Windows with the stable MSVC Rust toolchain and Visual Studio 2022
C++ Build Tools: `cargo test --all-targets --locked` passed all 88 tests.
`cargo run --locked -- --help` also compiled and ran successfully. Three 640 × 480
previews of the exported Blender scene were rendered and inspected. Final-resolution
renders and any subsequent model edits still need visual validation.

Rustup, Cargo, rustfmt, Clippy, and rust-analyzer are installed. Restart Zed and
open a new terminal after installation so the updated Cargo PATH is available.
