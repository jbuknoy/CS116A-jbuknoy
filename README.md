# Polished Metal Armor & Blades: Fresnel and glossy reflection in a Rust ray tracer

CS 116A final project (solo). Built on my own course ray tracer (Rust).
Author: John Buclatin · Repo: https://github.com/jbuknoy/CS116A-jbuknoy
Goal: show how polished metal looks, which comes from **Fresnel reflection**
(a colored, angle-dependent reflectance) and **glossy reflection** (blurred
mirror reflection from distributed ray tracing).

| Perfect mirrors (base) | Fresnel + glossy (this project) |
|---|---|
| ![before](ray_tracer/renders/hero_mirror.png) | ![after](ray_tracer/renders/hero_metal.png) |

Same scene, same camera, 1024x768, 256 samples per pixel.

**Video (5 min):** [Watch the 5-minute video on Canvas](https://sjsu.instructure.com/courses/1629277/assignments/7941849/submissions/4508526)
**Poster:** [ray_tracer/docs/Poster_PolishedMetal.pdf](ray_tracer/docs/Poster_PolishedMetal.pdf)

## Lectures this builds on

Refraction/Fresnel (Schlick's approximation, recursive reflection rays),
Meshes and mesh rendering (a surface-of-revolution builder, smooth vertex
normals, thin triangles), Sampling and distributed ray tracing (glossy
reflection, jittered supersampling, noise measurement), and BVHs
(acceleration of the triangle meshes).

## Build and run

The final project lives in the `ray_tracer/` folder (the rest of this repository
is earlier coursework such as the Rustlings exercises, so **do not run `cargo`
from the repository root**).

Needs Rust (edition 2024) and the crates in `ray_tracer/Cargo.toml` (`glam`,
`image`). From a clean clone:

```text
cd ray_tracer
cargo build --release
cargo run --release -- metals hero_metal      # hero image (Fresnel + glossy)
cargo run --release -- metals hero_mirror     # "before": perfect mirrors
cargo run --release -- metals bug             # bug image: epsilon fix removed
cargo run --release -- metals measure         # noise vs samples table + CSV
cargo run --release -- metals                 # everything above except bug/measure, plus the 3-sphere check-in
cargo test --release                          # unit tests
```

`SPP` (an environment variable) sets samples per pixel; the default is 64.
The images in `ray_tracer/renders/` were made with `SPP=256` (hero, mirror)
and `SPP=64` (bug). Set it on its own line before the command:

```text
# macOS / Linux / Git Bash
SPP=256 cargo run --release -- metals hero_metal

# Windows PowerShell
$env:SPP=256
cargo run --release -- metals hero_metal

# Windows Command Prompt (cmd)
set SPP=256
cargo run --release -- metals hero_metal
```

On Windows, `SPP` stays set for that terminal window; set it again to change
it. The hero takes about 5 minutes at 256 spp on 2 cores (much less on a
12-thread CPU); use `SPP=16` for a quick preview. `REF_SPP` sets the reference
samples for `measure` (default 1024).

Images are written to `ray_tracer/renders/`. Earlier course stages still run:
`cargo run --release -- spheres | meshes | earth | all`.

## Where the technique lives

All files are in `ray_tracer/`.

| Idea | File / function |
|---|---|
| Schlick Fresnel, `F = F0 + (1 - F0)(1 - cos)^5`, colored `F0` | `reflection.rs`: `fresnel_schlick` |
| Mirror direction `r = d - 2(d.n)n` | `reflection.rs`: `reflect` |
| Glossy reflection: perturb `r` by a random vector, reject into-surface samples | `reflection.rs`: `glossy_direction` |
| Recursion, `L = local + F * L(reflected)`, bounce limit, epsilon offset | `render.rs`: `trace` |
| Metal materials (no diffuse, colored `F0`, roughness) | `material.rs`: `Material::metal`; `metal_scenes.rs`: `steel`, `bronze`, `gold` |
| Surface of revolution: smooth normals, seam, poles | `revolve.rs`: `revolve` |
| Helmet, shield, sword (thin diamond blade), hero scene | `armor_scenes.rs` |
| Bounding volume hierarchy over triangles | `bvh.rs`, used by `polymesh.rs` |
| Deterministic per-sample random numbers | `rng.rs` |
| Noise measurement and bug image | `main.rs`: `measure`, `bug_demo` |

## Images (all in `ray_tracer/renders/`)

- **Hero:** `hero_metal.png`
- **Before / after pair (same camera):** `hero_mirror.png` / `hero_metal.png`
- **Bug image and its fix:** `hero_bug_acne.png` (self-intersection "acne":
  reflection rays start on the surface they just left because the epsilon fix
  is removed: `t_min = 0`, no offset). The fix is in `render.rs`
  (`REFLECTION_BIAS = 1e-3`, `T_MIN = 1e-4`), shown in `hero_metal.png`.
- **Measurement:** `noise_vs_spp.png`, data in `measure.csv` (same folder).
- Early check-in: `checkin_metal.png`, `checkin_mirror.png` (three spheres).

## Measurement: noise versus samples per pixel

RMS error (gamma-encoded 0..1 values) of an N-sample render against a
1024-sample reference of the same scene, camera and resolution. The
reference uses different random numbers than the test renders.

| samples per pixel | RMS error | render time |
|---|---|---|
| 1 | 0.0248 | 0.06 s |
| 4 | 0.0138 | 0.30 s |
| 16 | 0.0071 | 0.89 s |
| 64 | 0.0036 | 3.53 s |
| 256 | 0.0020 | 12.88 s |

Error falls as 1/sqrt(N): every 4x samples roughly halves it. The 256-sample
value is limited partly by the noise left in the reference itself.

Conditions: 512x384, reference 1024 spp, 12,402 triangles, 12 threads
(`std::thread`), AMD Ryzen 5 4600H (6 cores / 12 threads), release build.

## Design notes and limits

- Metals have no diffuse term; each has its own colored `F0`
  (steel 0.60/0.61/0.63, bronze 0.80/0.50/0.26, gold 1.00/0.71/0.29) and
  roughness. Lights add a Blinn-Phong highlight whose power follows roughness.
- Glossy reflection is a simple lobe (mirror direction plus a random vector
  of length up to the roughness), not an energy-conserving microfacet model.
  Rejecting into-surface directions slightly biases grazing reflections.
  Each sample is clamped to 0..1 before averaging, which hides fireflies but
  also clips very bright highlights.
- Threading uses `std::thread::scope` (interleaved rows), not `rayon`.
- Meshes are two-sided; reflected rays start `1e-3` above the surface and
  recursion stops after 5 bounces (rays that run out see the sky).
- Rendering is not interactive and there is no refraction in this project.

## Academic references

1. C. Schlick, "An Inexpensive BRDF Model for Physically-based Rendering,"
   *Computer Graphics Forum* 13(3), 233-246, 1994.
   doi:10.1111/1467-8659.1330233. *Used for:* the Fresnel term in
   `fresnel_schlick`.
2. R. L. Cook, T. Porter and L. Carpenter, "Distributed Ray Tracing,"
   *Proc. SIGGRAPH '84* (Computer Graphics 18(3)), 137-145, 1984.
   doi:10.1145/800031.808590. *Used for:* glossy reflection by distributing
   reflection ray directions (`glossy_direction`) and averaging many samples
   per pixel; the 1/sqrt(N) noise measurement.
3. T. Whitted, "An Improved Illumination Model for Shaded Display,"
   *Communications of the ACM* 23(6), 343-349, 1980.
   doi:10.1145/358876.358882. *Used for:* recursive reflection rays, the
   color of a hit being local shading plus a weighted reflected ray (`trace`).
4. T. L. Kay and J. T. Kajiya, "Ray Tracing Complex Scenes," *Proc. SIGGRAPH
   '86* (Computer Graphics 20(4)), 269-278, 1986. doi:10.1145/15886.15916.
   *Used for:* the idea of a bounding-volume hierarchy with near-child-first
   traversal in `bvh.rs`.
5. M. Pharr, W. Jakob and G. Humphreys, *Physically Based Rendering: From
   Theory to Implementation*, 4th ed., MIT Press, 2023. *Used for:* background
   on Fresnel reflection, sampling and BVHs.

Other resources (learning only, not counted): the course lectures and slides.

## Credits

- Course ray tracer base code: provided by the course.
- `assets/earth-map.jpg` (Stage 4 demo only): NASA Blue Marble.
- `assets/model.obj`, `assets/scene.obj`: Stage 3 demo models.
- All geometry for the final project (helmet, shield, sword) is generated in
  code. No third-party models, textures or environment maps are used.
- Tools: written with help from Claude (Anthropic), a generative AI
  assistant, with me reviewing and explaining the code (see commit trailers).
