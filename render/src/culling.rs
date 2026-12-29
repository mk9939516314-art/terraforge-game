use glam::{Mat4, Vec3, Vec4};

#[derive(Debug, Clone, Copy)]
pub struct Plane {
    pub normal: Vec3,
    pub d: f32,
}

impl Plane {
    fn from_vec4(v: Vec4) -> Self {
        let len = v.truncate().length().max(1e-6);
        Self {
            normal: v.truncate() / len,
            d: v.w / len,
        }
    }

    #[must_use]
    pub fn signed_distance(&self, p: Vec3) -> f32 {
        self.normal.dot(p) + self.d
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Frustum {
    pub planes: [Plane; 6],
}

impl Frustum {
    /// Extracts the 6 view-frustum planes from a column-major view-projection matrix.
    #[must_use]
    pub fn from_view_proj(vp: Mat4) -> Self {
        let r0 = vp.row(0);
        let r1 = vp.row(1);
        let r2 = vp.row(2);
        let r3 = vp.row(3);
        Self {
            planes: [
                Plane::from_vec4(r3 + r0), // Left
                Plane::from_vec4(r3 - r0), // Right
                Plane::from_vec4(r3 + r1), // Bottom
                Plane::from_vec4(r3 - r1), // Top
                Plane::from_vec4(r2),      // Near (Vulkan 0..1 depth)
                Plane::from_vec4(r3 - r2), // Far
            ],
        }
    }

    /// Returns true if the axis-aligned bounding box `[min, max]` intersects or is inside the frustum.
    #[must_use]
    pub fn is_aabb_visible(&self, min: Vec3, max: Vec3) -> bool {
        for plane in &self.planes {
            let p_vertex = Vec3::new(
                if plane.normal.x >= 0.0 { max.x } else { min.x },
                if plane.normal.y >= 0.0 { max.y } else { min.y },
                if plane.normal.z >= 0.0 { max.z } else { min.z },
            );
            if plane.signed_distance(p_vertex) < 0.0 {
                return false;
            }
        }
        true
    }
}
