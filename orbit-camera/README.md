# Orbit Camera — an interactive look-at camera

The finished spin-and-orbit cube from the transform exercise, viewed through a
**Maya-style interactive camera** (Rust + [macroquad](https://macroquad.rs) +
[glam](https://crates.io/crates/glam)). Companion to the 3D-camera lecture:
the camera is nothing but the look-at triple *(eye, target, up)*, rebuilt each
frame from three stored numbers.

## Run it

```sh
cargo run
```

## Controls

| Input | Action |
| --- | --- |
| **Left mouse drag** | Tumble — orbit the camera around its pivot |
| **Middle mouse drag** | Pan — slide the pivot in the camera's u–v plane |
| **Scroll wheel** | Dolly — zoom the eye toward/away from the pivot |
| **R** | Reset to the home view |
| **Space** | Pause/resume the cube's animation |
| **G** | Toggle the orbit guide ring |

## How the camera works

`OrbitCamera` (in `src/main.rs`) stores only:

- `pivot` — the look-at **target** (starts at the scene origin)
- `yaw`, `pitch` — spherical angles around the pivot
- `dist` — eye-to-pivot distance

Each frame the **eye** is rebuilt as
`eye = pivot + dist · (cos p · sin y, sin p, cos p · cos y)`, and the pair
`(eye, pivot)` is handed to macroquad's `Camera3D` with the up hint `(0, 1, 0)`
— exactly the `Camera::new(eye, target, up, …)` parameters from the lecture.
Tumbling edits the angles, the dolly edits the distance, and panning moves the
pivot along the camera's own **u** (right) and **v** (up) basis vectors, built
with the same cross products as the lecture's `u, v, w`.

The pitch is clamped short of ±90° so the up hint never becomes parallel to
the view direction (the look-at cross product would degenerate).
