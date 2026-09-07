mod mat4;
mod ray;
mod vec3;

use mat4::Mat4;
use ray::Ray;
use vec3::Vec3;

fn main() {
    // Small demo of the Ray API for your video walkthrough. This will
    // panic with "not implemented" until you fill in ray.rs — that's
    // expected. Once Ray is implemented, this should print something like:
    //
    //   ray = Ray(origin: (0, 0, 0), direction: (1, 0, 0))
    //   point at t=2 = (2, 0, 0)
    //   transformed = Ray(origin: (5, 0, 0), direction: (1, 0, 0))

    let r = Ray::new(Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0));
    println!("ray = {}", r);

    let p = r.at(2.0);
    println!("point at t=2 = {}", p);

    let moved = r.transform(&Mat4::translation(5.0, 0.0, 0.0));
    println!("transformed = {}", moved);
}
