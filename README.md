# CS116A Final Project: Image-Based Lighting with an HDRI

**Erik Thompson · Course instructor: Kevin Smith**

I wanted to see what a character from an animated movie might look like in a real place. I adapted an existing character in Blender and rendered her in front of Berlin's Konzerthaus. My Stage 4 ray tracer could use an image to color a surface. For this project, I made it use an image to **light the scene**.

![Myrka in front of the Konzerthaus steps](submission/final-project/hero.png)

## What I did

- **In Blender:** I selected the hips and legs, duplicated the faces, and separated them into a jeans object. I trimmed the cuffs, removed the shoe from the original body, and gave the jeans a dark indigo color. I exported the body and jeans separately and offset the jeans slightly so the two surfaces didn't overlap.
- **In Rust:** I loaded the 360° Konzerthaus HDRI and used it as both the background and the light source. The character render uses no point lights. The red carpet and stairs are part of the panorama, not geometry. A shadow catcher darkens the pavement near the planted foot without covering the photo.

## How the IBL works

1. **Look up the HDRI.** In [`environment.rs`](environment.rs), I use `atan2` and `acos` to turn a ray direction into a spot on the panorama. If a camera ray misses, that lookup gives the background color. The HDR values are kept in floating point, so highlights can be brighter than 1.
2. **Shade the hit.** In [`ibl.rs`](ibl.rs), a matte surface samples directions above it. If a ray escapes, the renderer reads the HDRI in that direction and multiplies it by the base color. Blocked rays add no environment light. The mirror and glass demo looks up the environment through reflected and refracted rays instead. The glass uses Snell's law, Schlick Fresnel, and total internal reflection.
3. **Save the image.** I average samples before applying exposure, Reinhard tone mapping (`c / (1 + c)`), and display gamma in [`film.rs`](film.rs). Without tone mapping, some of the reflected sky turns solid white in the PNG.

This builds on **Lecture 17: Image-Based Lighting**, plus texture mapping, sampling, refraction, and mesh rendering. [`obj.rs`](obj.rs) and [`obj_material.rs`](obj_material.rs) load the mesh and its textures. [`polymesh.rs`](polymesh.rs) uses a BVH to speed up triangle hits, and [`interactive.rs`](interactive.rs) refines the preview when the camera stops moving.

## Run it

From the project folder with stable Rust and Cargo. On macOS, install the Xcode Command Line Tools (`xcode-select --install`) if you don't already have them; the window library needs Apple's compiler and SDK.

```sh
cargo test --locked --all-targets
cargo run --release --locked -- --ibl --output target/ibl-demo
cargo run --release --locked -- --ibl --interactive
```

These commands don't need a download. The built-in scene has mirror, glass, and matte spheres under a generated test panorama. In the viewer, **left-drag** to orbit, **scroll** to zoom the model and background together, **R** to reset, and **Esc** to close. The still command saves `target/ibl-demo/ibl.png`.

### Use the Konzerthaus HDRI

The [4K Konzerthaus HDRI](assets/konzerthaus_4k.hdr) is included. To remake the sphere comparison:

```sh
cargo run --release --locked -- --ibl --hdr assets/konzerthaus_4k.hdr --evidence --width 960 --height 540 --samples 96 --output target/ibl-evidence
```

- [Point-light render](submission/final-project/point-light.png): the old lighting, with a flat background.
- [HDRI render](submission/final-project/ibl.png): same spheres and camera, but the panorama provides the light. The mirror shows the plaza, the glass bends the view, and the matte sphere gets light from many directions.
- [Clipped HDR render](submission/final-project/hdr-clipped.png): the same HDR samples saved without tone mapping. Compare the reflected sky with the HDRI render.

`--exposure` is in stops. `--yaw` rotates the light and background together. `--panorama` also accepts a PNG or JPEG, but those files don't have the highlight range of a real HDRI.

### Open the Myrka viewer

Run this from the project folder in **macOS Terminal** or **Windows PowerShell**. The model, textures, and HDRI are included. You don't need Blender or Node.js to open the viewer.

```sh
cargo run --release --locked -- --ibl --interactive --shadow-catcher --hdr assets/konzerthaus_4k.hdr --obj assets/myrka/myrka-body.obj --obj-textures assets/myrka/textures --obj assets/myrka/myrka-jeans-preview.obj --obj-color 243C63 --subject-scale 0.6 --fov 68 --width 840 --height 700 --samples 128 --exposure 0.75
```

**Click and hold, then drag** to orbit. Scroll with the wheel or use a two-finger scroll on a trackpad to zoom the character and background together. Press **R** to reset or **Esc** to close.

### Recreate the character render

My edited [Blender file](assets/myrka/myrka-working.blend), OBJ/MTL exports, and textures are in [`assets/myrka/`](assets/myrka/). To save the scene as a PNG instead of opening a window:

```sh
cargo run --release --locked -- --ibl --shadow-catcher --hdr assets/konzerthaus_4k.hdr --obj assets/myrka/myrka-body.obj --obj-textures assets/myrka/textures --obj assets/myrka/myrka-jeans-preview.obj --obj-color 243C63 --subject-scale 0.6 --fov 68 --width 840 --height 700 --samples 128 --exposure 0.75 --output target/myrka-hero
```

The included jeans preview mesh has the `0.012`-unit outward offset already applied. If you re-export the jeans from Blender, use `submission/final-project/offset-jeans.cjs` with Node.js to create a new offset copy. Some maps referenced by the original Blender import were not supplied. The Rust renderer uses a fallback color for the missing `EarFloof_Text.png`.

## Render results

I measured tracing time on Windows with a release build, an **Intel Core Ultra 5 225F**, and **one tracing thread**. These are single runs and don't include loading assets, building the BVH, or saving the PNG.

| Scene | Resolution | Samples per pixel | Mesh triangles | Trace time |
| --- | ---: | ---: | ---: | ---: |
| Sphere comparison | 960 × 540 | 96 | 0 (analytic shapes) | 14.812 s |
| Myrka at Konzerthaus | 840 × 700 | 128 | 105,897 | 16.889 s |

## Sources from the poster

1. A. G. Voloboi, V. A. Galaktionov, E. A. Kopylov, and L. Z. Shapiro, “Simulation of Natural Daylight Illumination Determined by a High Dynamic Range Image,” *Programming and Computer Software*, 32(5), pp. 284–297, 2006. [DOI](https://doi.org/10.1134/S0361768806050057). This explains how an HDR image describes incoming light from many directions, unlike a point light.
2. Chong Deng, “HDRI and Image Based Lighting,” MSc project, National Centre for Computer Animation, Bournemouth University, 2011. [PDF](https://nccastaff.bournemouth.ac.uk/jmacey/MastersProject/MSc11/Chong/CDeng_HDRIandIBL.pdf). I used this as background for how an HDR map can bring the lighting of a real place into a virtual scene.
3. Erik Reinhard, Michael Stark, Peter Shirley, and James Ferwerda, “Photographic Tone Reproduction for Digital Images,” *ACM Transactions on Graphics*, 21(3), pp. 267–276, 2002. [DOI](https://doi.org/10.1145/566654.566575). I used the simple Reinhard curve to keep bright areas from clipping in the final image.


### Asset credits

- [Konzerthaus](https://polyhaven.com/a/konzerthaus) by **Greg Zaal**, Poly Haven, CC0.
- [RavenWolf (Free Blender Model)](https://sketchfab.com/3d-models/ravenwolf-free-blender-model-eba3906091264739b3f062dbef3942d9) by **kayla fox**, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). My changes were the jeans, shoe removal, and color edits.

## Earlier ray tracer modes

The old point-lit renders still work. This OBJ mode frames the given objects and renders three views. Repeat `--frame` for only the objects you want the camera to frame; the others still render. Unlike `--ibl --obj-textures`, it doesn't load MTL files or textures. Use `--help` for the other coursework modes.

```sh
cargo run --release --locked
cargo run --release --locked -- --obj vase.obj --obj table.obj --obj backdrop.obj --frame vase.obj --frame table.obj --output target/mesh-preview
```
