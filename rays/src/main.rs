
mod ray;

use glam::Vec3;
use ray::Ray;

fn main() {
    let ray = Ray::new(
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(1.0, 0.0, 0.0),
    );

    println!("{}", ray);

    let point = ray.at(2.0);
    println!("Point at t=2: {}", point);
}
