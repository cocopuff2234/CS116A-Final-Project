# CS116A Final Project Implementation Plan

## Goal and scope

Render a modified, licensed anthropomorphic character centered in a city street. Use **one HDR panorama** as the visible background, the source of surface reflections, and the light that illuminates the character and ground. Use the proposal’s cyberpunk reference to guide framing, color contrast, and mood. The minimum deliverable is one finished still with convincingly grounded feet, visible reflections on selected parts, and no point lights. Use the panorama as the distant street and add a simple ground plane and only the nearby geometry the composition needs.

**References:** Final Project Proposal, sections 1–3; Kevin M. Smith, *CS116A Lecture 17: Image-Based Lighting*. Slide references below indicate which lecture technique each milestone applies.

## 1. Prove the HDR pipeline with two spheres

- [ ] Add `environment.rs` with a floating-point `EnvMap`. Start with Radiance `.hdr` and the existing `image` crate; verify the decode path returns RGB floats without converting to 8 bits. Keep radiance values above 1. Use a labeled synthetic map for orientation tests and an actual HDRI for previews. The lecture’s Venice Sunset is a useful known-good fixture; the final map should be an urban street panorama.
- [ ] Implement the lecture’s Y-up equirectangular mapping (slides 7–8): `u = atan2(d.x, -d.z) / TAU + 0.5`, `v = acos(clamp(d.y, -1, 1)) / PI`, with `v = 0` at the top of the image. Normalize the direction, wrap horizontally, clamp vertically, and bilinearly filter across the horizontal seam. Add a yaw setting and use it for every lookup so the lighting, reflection, and background stay aligned.
- [ ] Add an opt-in IBL render path in `render.rs`. A camera ray that misses returns `environment(ray.direction())` (slide 6). Keep the existing point-lit path and `Scene::new` callers unchanged. Add a preview scene with a matte sphere, a chrome sphere, and a ground plane.
- [ ] Add an opt-in HDR PNG output method in `film.rs`. Today `save_png` clips to `[0, 1]`; leave it alone for existing modes. In IBL, average samples in linear RGB, then apply exposure (`2^stops`), per-channel Reinhard (`c / (1 + c)`), gamma (`1/2.2`), and 8-bit quantization, in that order (slides 11–13).

**Exit check:** The labeled map reads correctly at `-Z` (center), `+X` (right), and `+Y` (top); there is no hard seam when panning across it. A decoded texel above 1 survives to the film, and the lecture’s example (`8.0` at half exposure) encodes to approximately `230/255`.

## 2. Make the panorama light and reflect off objects

- [ ] Use an explicit IBL material choice in `material.rs` for matte and mirror surfaces, with matte as the default and a deliberate mirror assignment for accents. Do not infer a mirror from the existing Blinn–Phong shininess. An IBL-only `trace_ibl` in `render.rs` should share one environment miss case for camera, mirror, and diffuse rays (slides 6, 9, 17).
- [ ] For a mirror hit, reflect the incoming direction about the surface normal and trace the reflected ray; tint the result by the mirror color. Offset secondary ray origins toward the outgoing side of the geometric surface to avoid self-intersections, and bound mirror recursion. For matte hits, sample a cosine-weighted hemisphere around the shading normal. A ray that escapes contributes `albedo × environment(direction)`; a ray blocked by geometry contributes zero. Divide the sum by **all** samples, including blocked ones. Cosine sampling already accounts for the Lambertian cosine and PDF, so do not multiply by another cosine. This one-bounce diffuse version is enough for the final still; recursive diffuse bounce lighting from slide 17 is optional.
- [ ] Use a deterministic render seed and configurable sample count. Start with 8–16 samples per pixel for 640×360 previews; compare 16 vs. 64 and choose the final sample count by noise and render time. Start with a broad-light HDRI if a tiny bright source causes fireflies. If the chosen map still needs help, try HDRI importance sampling with the correct PDF, or document a biased sample clamp as a fallback (slides 16, 20).

**Exit check:** With point lights and the legacy ambient term disabled, chrome visibly reflects the panorama, the matte sphere takes on its light color, and an occluder darkens the ground. With an unobstructed constant HDR map, a matte surface should return `albedo × radiance`. Rotating the map should move both the visible backdrop and the corresponding reflections and lighting (slide 18).

## 3. Build and import the character in parallel

- [ ] Select a base model whose license permits modification and your intended submission use; check redistribution separately before committing source assets. Save the creator, title, URL, exact license, and edits. Do the same for the urban HDRI. Keep the proposal’s reference images separate from the assets you intend to ship.
- [ ] In Blender, test a low-poly export before investing in edits. Pose the character, adjust silhouette/clothing/accessories toward the proposal’s design, and apply scale and rotation. Export Y-up, triangulated OBJ with normals, split into material parts (for example, body, clothing, and reflective accents) in shared scene coordinates.
- [ ] Load those parts through `obj.rs` and `polymesh.rs` and assign per-part materials in a new `final_scene.rs`, following the existing `obj_scene.rs` pattern. The current OBJ importer does not import Blender materials or OBJ textures. Use solid materials for the first complete render; add UV interpolation and texture support only if model detail depends on it. Check framing, normals, and shared coordinates before using a large HDRI or high samples.
- [ ] Time a small full-character IBL preview in release mode. `polymesh.rs` currently searches triangles linearly, and the diffuse pass adds many intersection queries. Simplify the model first; if render time still blocks previews, add mesh bounds for early rejection, then a per-mesh BVH if triangle traversal remains the bottleneck. Confirm the accelerated path returns the same hits as the original.

**Exit check:** A modified character renders with distinct material regions, grounded pose, and no obvious export artifacts at preview resolution.

## 4. Compose, render, and package the final still

- [ ] Add a dedicated final-project mode in `main.rs` with options for the HDRI, size, exposure, yaw, samples, and output. Tune yaw for a readable light direction and strong silhouette, then adjust camera height and character placement to match the panorama’s horizon. Use a plane for real contact shadows; match its color and brightness to the visible road and frame away any obvious transition. Add nearby street geometry only if the image needs it.
- [ ] Render a full preview before increasing resolution and samples. Save the final PNG, a two-sphere IBL proof, and a comparison with the same camera and geometry but a different HDRI or yaw. That comparison should make it clear the image drives the lighting, not just the backdrop.
- [ ] Run `cargo test`, including orientation/seam, HDR preservation, tone mapping, and diffuse visibility tests; smoke-test the existing sphere, OBJ, and Earth modes. Record the exact final render command, exposure, yaw, sample count, render time, and asset credits in the README or submission notes. Include only assets you have permission to redistribute.

**Cut line:** If time runs short, keep the licensed modified character, a single urban HDRI, a ground plane, matte shading, and mirror accents. Drop glass, full material import, elaborate street geometry, and recursive diffuse lighting before dropping the three required IBL effects.
