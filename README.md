# CS116A Ray Tracer


## Rust-side mesh workflow

The renderer supports indexed triangle meshes, independent vertex-normal indices,
Möller–Trumbore triangle intersection, barycentric normal interpolation, linear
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

1. Create the vase, table, and backdrop. Keep the triangle count modest: every
   camera ray and shadow ray uses a linear triangle search.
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

## Assignment deliverables still required

Rust infrastructure does not replace rendering and recording the assignment's
examples. You still need to render a verified public-domain/CC0 model, create and
export your modeled scene, produce the three final views, and record the demo.
The assignment also asks for hardcoded hard-edge/smooth-edge render tests; those
have intentionally not been added in this implementation pass.

## Validation status

Unit tests cover triangle hits, interpolation, mesh transforms, OBJ parsing,
scene setup, small in-memory renders, and command-line argument validation.
Validated on Windows with the stable MSVC Rust toolchain and Visual Studio 2022
C++ Build Tools: `cargo test --all-targets --locked` passed all 35 tests.
`cargo run --locked -- --help` also compiled and ran successfully. Three 640 × 480
previews of the exported Blender scene were rendered and inspected. Final-resolution
renders and any subsequent model edits still need visual validation.

Rustup, Cargo, rustfmt, Clippy, and rust-analyzer are installed. Restart Zed and
open a new terminal after installation so the updated Cargo PATH is available.
