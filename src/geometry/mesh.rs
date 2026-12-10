use glam::{DVec3, DVec2, Vec3, Vec2};
use std::error::Error;
use std::path::Path;

use super::SurfaceHit;
use crate::ray::Ray;
use crate::geometry::Aabb;
use crate::bvh::Bvh;

#[derive(Debug, Clone)]
pub struct Mesh {
    positions: Vec<DVec3>,
    uvs: Vec<DVec2>,
    faces: Vec<[u32; 3]>,
    bvh: Bvh,
}

#[allow(dead_code)]
impl Mesh {
    pub fn new(path: impl AsRef<Path>) -> Result<Self, Box<dyn Error>> {
        let path = path.as_ref();
        let (models, _) = tobj::load_obj(path, &tobj::GPU_LOAD_OPTIONS)
            .map_err(|e| format!("{}: {e}", path.display()))?;

        let mut positions = Vec::new();
        let mut uvs = Vec::new();
        let mut faces = Vec::new();

        for model in &models {
            let mesh = &model.mesh;
            let offset = positions.len() as u32;
            let vertex_count = mesh.positions.len() / 3;

            positions.extend(
                mesh.positions
                    .chunks_exact(3)
                    .map(|p| Vec3::from_slice(p).as_dvec3()),
            );

            if mesh.texcoords.is_empty() {
                uvs.resize(uvs.len() + vertex_count, DVec2::ZERO);
            } else {
                uvs.extend(
                    mesh.texcoords
                        .chunks_exact(2)
                        .map(|t| Vec2::from_slice(t).as_dvec2()),
                );
            }

            faces.extend(
                mesh.indices
                    .chunks_exact(3)
                    .map(|f| [f[0] + offset, f[1] + offset, f[2] + offset]),
            );
        }

        if faces.is_empty() {
            return Err(format!("{}: no triangles in file", path.display()).into());
        }

        let tri_bounds: Vec<Aabb> = faces
            .iter()
            .map(|f| {
                let (a, b, c) = (
                    positions[f[0] as usize],
                    positions[f[1] as usize],
                    positions[f[2] as usize],
                );
                Aabb { min: a.min(b).min(c), max: a.max(b).max(c) }
            })
            .collect();
        let bvh = Bvh::build(&tri_bounds);
        Ok(Self { positions, uvs, faces, bvh })
    }

    fn triangle(&self, f: [u32; 3]) -> (DVec3, DVec3, DVec3) {
        (
            self.positions[f[0] as usize],
            self.positions[f[1] as usize],
            self.positions[f[2] as usize],
        )
    }

    pub(super) fn intersect(&self, ray: &Ray, t_min: f64, t_max: f64) -> Option<SurfaceHit> {
        let (t, (i, u, v)) = self.bvh.intersect(ray, t_min, t_max, |i, closest| {
            let (a, b, c) = self.triangle(self.faces[i]);
            intersect_triangle(ray, a, b, c, t_min, closest).map(|(t, u, v)| (t, (i, u, v)))
        })?;

        let f = self.faces[i];
        let (a, b, c) = self.triangle(f);
        let w = 1.0 - u - v;

        let normal = (b - a).cross(c - a).normalize();
        let uv = w * self.uvs[f[0] as usize]
            + u * self.uvs[f[1] as usize]
            + v * self.uvs[f[2] as usize];

        Some(SurfaceHit { t, normal, uv })
    }

    pub(super) fn closest_point(&self, p: DVec3) -> DVec3 {
        self.bvh
            .closest(p, |i| {
                let (a, b, c) = self.triangle(self.faces[i]);
                let q = closest_point_on_triangle(p, a, b, c);
                (p.distance_squared(q), q)
            })
            .map(|(_, q)| q)
            .expect("mesh has at least one face")
    }

    pub(super) fn bounds(&self) -> Aabb {
        self.bvh.bounds()
    }
}

fn intersect_triangle(ray: &Ray, a: DVec3, b: DVec3, c: DVec3, t_min: f64, t_max: f64) -> Option<(f64, f64, f64)> {
    let e1 = b - a;
    let e2 = c - a;
    let pvec = ray.direction.cross(e2);
    let det = e1.dot(pvec);
    if det.abs() < 1e-12 {
        return None; // ray parallel to triangle (or degenerate triangle)
    }
    let inv_det = 1.0 / det;

    let tvec = ray.origin - a;
    let u = tvec.dot(pvec) * inv_det;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }

    let qvec = tvec.cross(e1);
    let v = ray.direction.dot(qvec) * inv_det;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }

    let t = e2.dot(qvec) * inv_det;
    if t < t_min || t > t_max {
        return None;
    }
    Some((t, u, v))
}

fn closest_point_on_triangle(p: DVec3, a: DVec3, b: DVec3, c: DVec3) -> DVec3 {
    let ab = b - a;
    let ac = c - a;

    let ap = p - a;
    let d1 = ab.dot(ap);
    let d2 = ac.dot(ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }

    let bp = p - b;
    let d3 = ab.dot(bp);
    let d4 = ac.dot(bp);
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }

    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return a + ab * (d1 / (d1 - d3)); // edge ab
    }

    let cp = p - c;
    let d5 = ab.dot(cp);
    let d6 = ac.dot(cp);
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }

    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return a + ac * (d2 / (d2 - d6)); // edge ac
    }

    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return b + (c - b) * w; // edge bc
    }

    // inside the face
    let denom = 1.0 / (va + vb + vc);
    a + ab * (vb * denom) + ac * (vc * denom)
}
