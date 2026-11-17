use alloc::vec::Vec;
#[cfg_attr(not(test), allow(unused_imports))]
use geo::{
    Coord, Geometry, GeometryCollection, Line, LineString, MultiLineString, MultiPoint,
    MultiPolygon, Point, Polygon, Rect, Triangle,
};

use crate::validation::core::*;

/// It rejects a level once `depth > MAX_COLLECTION_DEPTH` (max_collection_depth).
/// `crate::MakeValid` (crate::makevalid) hands a collection past the limit back
/// verbatim, unless the wrapper levels fold away as `push_repaired_member` does.
pub(crate) const MAX_COLLECTION_DEPTH: usize = 100;

impl GeoValidation for Polygon<f64> {
    type Scalar = f64;

    fn validate(&self) -> ValidationResult {
        let mut errors = Vec::new();

        if self.exterior().0.is_empty() {
            return ValidationResult::valid();
        }

        // regression (3.83s vs 3.17s on the 1.58M dataset)
        let ext_errors = check_ring_validity(&self.exterior().0, true);
        if !ext_errors.is_empty() {
            // ring errors but continued to the holes when only (IsValidOp t2 expects
            // HoleOutsideShell alongside the shell's WrongOrientation).
            let only_orientation = ext_errors
                .iter()
                .all(|e| matches!(e, GeometryValidationError::WrongOrientation));
            errors.extend(ext_errors);
            if !only_orientation {
                return ValidationResult::invalid(errors);
            }
        }

        if self.interiors().is_empty() {
            if errors.is_empty() {
                return ValidationResult::valid();
            }
            return ValidationResult::invalid(errors);
        }

        let interiors: Vec<&[Coord<f64>]> = self.interiors().iter().map(|h| &h.0[..]).collect();

        if has_duplicate_rings(&interiors, &self.exterior().0) {
            errors.push(GeometryValidationError::DuplicatedRings);
            return ValidationResult::invalid(errors);
        }

        for hole in self.interiors() {
            let hole_errors = check_ring_validity(&hole.0, false);
            if !hole_errors.is_empty() {
                errors.extend(hole_errors);
                continue;
            }
        }

        let hole_containment_errors = check_holes_valid(&self.exterior().0, self.interiors());
        errors.extend(hole_containment_errors);

        if errors.is_empty() {
            ValidationResult::valid()
        } else {
            ValidationResult::invalid(errors)
        }
    }
}

/// True when any hole duplicates another hole or the shell (rotated-start duplicates
/// included).
pub(crate) fn has_duplicate_rings(interiors: &[&[Coord<f64>]], shell: &[Coord<f64>]) -> bool {
    if interiors.len() > 1 {
        let mut groups: rustc_hash::FxHashMap<(usize, u64), Vec<usize>> =
            rustc_hash::FxHashMap::with_capacity_and_hasher(interiors.len(), Default::default());
        for (i, h) in interiors.iter().enumerate() {
            groups.entry(ring_dup_fingerprint(h)).or_default().push(i);
        }
        for (_, indices) in groups {
            for (ii, &a) in indices.iter().enumerate() {
                for &b in indices.iter().skip(ii + 1) {
                    if is_rotated_duplicate(interiors[a], interiors[b]) {
                        return true;
                    }
                }
            }
        }
    }
    if interiors.is_empty() {
        return false;
    }
    // The shell fingerprint does not depend on the hole, so compute it once instead of
    // once per hole.
    let shell_fp = ring_dup_fingerprint(shell);
    for h in interiors {
        if ring_dup_fingerprint(h) == shell_fp && is_rotated_duplicate(h, shell) {
            return true;
        }
    }
    false
}

impl GeoValidation for MultiPolygon<f64> {
    type Scalar = f64;

    fn validate(&self) -> ValidationResult {
        let mut errors = Vec::new();
        for p in &self.0 {
            let r = p.validate();
            if !r.valid {
                errors.extend(r.errors);
            }
        }
        let shells: Vec<&[Coord<f64>]> = self.0.iter().map(|p| &p.exterior().0[..]).collect();

        if shells.len() > 1 {
            let mut groups: rustc_hash::FxHashMap<(usize, u64), Vec<usize>> =
                rustc_hash::FxHashMap::with_capacity_and_hasher(shells.len(), Default::default());
            for (i, s) in shells.iter().enumerate() {
                groups.entry(ring_dup_fingerprint(s)).or_default().push(i);
            }
            for (_, indices) in groups {
                for (ii, &a) in indices.iter().enumerate() {
                    for &b in indices.iter().skip(ii + 1) {
                        if is_rotated_duplicate(shells[a], shells[b]) {
                            errors.push(GeometryValidationError::DuplicatedRings);
                            return ValidationResult::invalid(errors);
                        }
                    }
                }
            }
        }

        if shells.len() > 1 {
            let (mut gmin_x, mut gmax_x, mut gmin_y, mut gmax_y) =
                (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
            for s in &shells {
                for c in *s {
                    gmin_x = gmin_x.min(c.x);
                    gmax_x = gmax_x.max(c.x);
                    gmin_y = gmin_y.min(c.y);
                    gmax_y = gmax_y.max(c.y);
                }
            }
            let scale = (gmax_x - gmin_x)
                .abs()
                .max((gmax_y - gmin_y).abs())
                .max(1.0);
            let eps = 1e-12 * scale;

            let mut all_rings: Vec<(usize, bool, &[Coord<f64>])> = Vec::new();
            let mut comp_holes: Vec<Vec<&[Coord<f64>]>> = Vec::with_capacity(self.0.len());
            for (ci, p) in self.0.iter().enumerate() {
                all_rings.push((ci, false, &p.exterior().0[..]));
                let mut holes: Vec<&[Coord<f64>]> = Vec::new();
                for h in p.interiors() {
                    all_rings.push((ci, true, &h.0[..]));
                    holes.push(&h.0[..]);
                }
                comp_holes.push(holes);
            }
            let rb: Vec<[f64; 4]> = all_rings.iter().map(|(_, _, r)| ring_bbox(r)).collect();
            let pairs = overlap_pairs(&rb, 0);
            #[cfg(feature = "parallel")]
            let pair_error = {
                use rayon::prelude::*;
                pairs
                    .par_iter()
                    .enumerate()
                    .filter_map(|(k, pair)| {
                        let (a, b) = *pair;
                        ring_pair_error(a, b, &all_rings, &comp_holes, &rb, eps).map(|e| (k, e))
                    })
                    .min_by_key(|(k, _)| *k)
                    .map(|(_, e)| e)
            };
            #[cfg(not(feature = "parallel"))]
            let pair_error = pairs
                .iter()
                .enumerate()
                .filter_map(|(k, pair)| {
                    let (a, b) = *pair;
                    ring_pair_error(a, b, &all_rings, &comp_holes, &rb, eps).map(|e| (k, e))
                })
                .next()
                .map(|(_, e)| e);
            if let Some(e) = pair_error {
                errors.push(e);
                return ValidationResult::invalid(errors);
            }
            #[cfg(feature = "rstar")]
            {
                struct ShellEnv {
                    idx: usize,
                    env: rstar::AABB<[f64; 2]>,
                }
                impl rstar::RTreeObject for ShellEnv {
                    type Envelope = rstar::AABB<[f64; 2]>;
                    fn envelope(&self) -> Self::Envelope {
                        self.env
                    }
                }
                let mut envs = Vec::with_capacity(shells.len());
                for (i, s) in shells.iter().enumerate() {
                    let first = s.first().map(|c| (c.x, c.y)).unwrap_or((0.0, 0.0));
                    let (mut min_x, mut max_x, mut min_y, mut max_y) =
                        (first.0, first.0, first.1, first.1);
                    for c in *s {
                        min_x = min_x.min(c.x);
                        max_x = max_x.max(c.x);
                        min_y = min_y.min(c.y);
                        max_y = max_y.max(c.y);
                    }
                    envs.push(ShellEnv {
                        idx: i,
                        env: rstar::AABB::from_corners([min_x, min_y], [max_x, max_y]),
                    });
                }
                let tree = rstar::RTree::bulk_load(envs);
                let nested = |i: usize, s2: &[Coord<f64>]| -> bool {
                    let Some(pt) = s2.first().copied() else {
                        return false;
                    };
                    // A component nested inside another may have every vertex on the
                    // parent's boundary (JTS "shell inside shell, all vertices touch").
                    // The interior probe is strictly inside, so it tells nesting from an
                    // island inside a hole, whose boundary vertices may touch the ring.
                    let cand = crate::util::ring_interior_probe(s2).unwrap_or(pt);
                    let mut overlaps = false;
                    let query = rstar::AABB::from_corners([cand.x, cand.y], [cand.x, cand.y]);
                    let _ = tree.locate_in_envelope_intersecting_int(query, |c| {
                        if c.idx != i && point_in_ring_exclusive(cand, shells[c.idx]) {
                            let p_other = &self.0[c.idx];
                            let in_hole = p_other
                                .interiors()
                                .iter()
                                .any(|h| point_in_ring_exclusive(cand, &h.0));
                            if !in_hole {
                                overlaps = true;
                                return core::ops::ControlFlow::Break(());
                            }
                        }
                        core::ops::ControlFlow::<(), ()>::Continue(())
                    });
                    overlaps
                };
                #[cfg(feature = "parallel")]
                let hit = {
                    use rayon::prelude::*;
                    shells.par_iter().enumerate().any(|(i, s2)| nested(i, s2))
                };
                #[cfg(not(feature = "parallel"))]
                let hit = shells.iter().enumerate().any(|(i, s2)| nested(i, s2));
                if hit {
                    errors.push(GeometryValidationError::NestedHoles);
                    return ValidationResult::invalid(errors);
                }
            }
            #[cfg(not(feature = "rstar"))]
            {
                for i in 0..shells.len() {
                    for j in 0..shells.len() {
                        if i == j {
                            continue;
                        }
                        let Some(pt) = shells[j].first().copied() else {
                            continue;
                        };
                        let cand = crate::util::ring_interior_probe(shells[j]).unwrap_or(pt);
                        if !point_in_ring_exclusive(cand, shells[i]) {
                            continue;
                        }
                        let in_hole = self.0[i]
                            .interiors()
                            .iter()
                            .any(|h| point_in_ring_exclusive(cand, &h.0));
                        if !in_hole {
                            errors.push(GeometryValidationError::NestedHoles);
                            return ValidationResult::invalid(errors);
                        }
                    }
                }
            }
        }

        if errors.is_empty() {
            ValidationResult::valid()
        } else {
            ValidationResult::invalid(errors)
        }
    }
}

/// One ring-pair verdict for the component sweep, shared by the serial and parallel paths.
fn ring_pair_error(
    a: usize,
    b: usize,
    all_rings: &[(usize, bool, &[Coord<f64>])],
    comp_holes: &[Vec<&[Coord<f64>]>],
    rb: &[[f64; 4]],
    eps: f64,
) -> Option<GeometryValidationError> {
    if all_rings[a].0 == all_rings[b].0 {
        return None;
    }
    let ra = all_rings[a].2;
    let rb2 = all_rings[b].2;
    if check_rings_intersect(ra, rb2, eps) {
        return Some(GeometryValidationError::SelfIntersection);
    }
    if all_rings[a].1 != all_rings[b].1 {
        if all_rings[a].1 && ring_has_vertex_inside(ra, rb2, rb[b], &comp_holes[all_rings[b].0]) {
            return Some(GeometryValidationError::SelfIntersection);
        }
        if all_rings[b].1 && ring_has_vertex_inside(rb2, ra, rb[a], &comp_holes[all_rings[a].0]) {
            return Some(GeometryValidationError::SelfIntersection);
        }
    }
    None
}

trait ValidateDepth {
    fn validate_at_depth(&self, depth: usize, max_depth: usize) -> ValidationResult;
}

/// Any vertex of `probe` strictly inside `target`'s fill (bbox-prefiltered; vertices
/// inside `exclusions` - the target component's own holes - are excised and do not
fn ring_has_vertex_inside(
    probe: &[Coord<f64>],
    target: &[Coord<f64>],
    target_bbox: [f64; 4],
    exclusions: &[&[Coord<f64>]],
) -> bool {
    'outer: for &v in probe {
        if v.x < target_bbox[0]
            || v.x > target_bbox[2]
            || v.y < target_bbox[1]
            || v.y > target_bbox[3]
        {
            continue;
        }
        for ex in exclusions {
            if point_in_ring_exclusive(v, ex) {
                continue 'outer;
            }
        }
        if point_in_ring_exclusive(v, target) {
            return true;
        }
    }
    false
}

impl ValidateDepth for Geometry<f64> {
    fn validate_at_depth(&self, depth: usize, max_depth: usize) -> ValidationResult {
        match self {
            Geometry::GeometryCollection(gc) => gc.validate_at_depth(depth, max_depth),
            _ => self.validate(),
        }
    }
}

impl ValidateDepth for GeometryCollection<f64> {
    fn validate_at_depth(&self, depth: usize, max_depth: usize) -> ValidationResult {
        if depth > max_depth {
            return ValidationResult::invalid(vec![GeometryValidationError::ExcessiveNesting]);
        }
        let mut errors = Vec::new();
        for g in &self.0 {
            let r = g.validate_at_depth(depth + 1, max_depth);
            if !r.valid {
                for e in r.errors {
                    if !matches!(e, GeometryValidationError::NotSimple) {
                        errors.push(e);
                    }
                }
            }
        }
        for i in 0..self.0.len() {
            for j in (i + 1)..self.0.len() {
                if self.0[i] == self.0[j] {
                    errors.push(GeometryValidationError::DuplicatedRings);
                }
            }
        }
        if errors.is_empty() {
            ValidationResult::valid()
        } else {
            ValidationResult::invalid(errors)
        }
    }
}

impl GeoValidation for Geometry<f64> {
    type Scalar = f64;

    fn validate(&self) -> ValidationResult {
        match self {
            Geometry::Point(g) => g.validate(),
            Geometry::Line(g) => g.validate(),
            Geometry::LineString(g) => g.validate(),
            Geometry::Polygon(g) => g.validate(),
            Geometry::MultiPoint(g) => g.validate(),
            Geometry::MultiLineString(g) => g.validate(),
            Geometry::MultiPolygon(g) => g.validate(),
            Geometry::GeometryCollection(g) => g.validate(),
            Geometry::Rect(g) => g.validate(),
            Geometry::Triangle(g) => g.validate(),
        }
    }
}

impl GeoValidation for GeometryCollection<f64> {
    type Scalar = f64;

    fn validate(&self) -> ValidationResult {
        self.validate_at_depth(0, MAX_COLLECTION_DEPTH)
    }
}

#[cfg(test)]
#[path = "complex_tests.rs"]
mod tests;
