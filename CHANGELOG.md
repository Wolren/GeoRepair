# Changelog

## [Unreleased]

## [0.17.0] - 2026-12-13

### Changed
- A valid `MultiPolygon` now returns unchanged, minus empty components. The old path repaired
  every part and re-noded all components; an 80,000-part valid checkerboard drops from 298 ms
  to 119 ms. `geos_multipolygon_with_empty` still returns one `Polygon`.

### Performance
- Line repair splits repeated vertices before the greedy walk, so every spike survives and each
  piece is vertex-simple. `spaghetti 500v` drops from 1589 us to 76.5 us and `spaghetti 2000v`
  from 11391 us to 468 us.
- The line fallback consumes the noded runs instead of cloning them and skips the segment-dedup
  copy when a run has no retraced segment. Star and spoke rows stay under the CI baseline.
- The `MultiPolygon` validator runs the ring-pair sweep and the nesting probe on Rayon when the
  `parallel` feature is on. On a 78,091-part feature `validate` drops from 85.1 s to 14.6 s
  (ring pairs 46.4 to 8.4 s, nesting 36.1 to 5.7 s). This is per-feature latency: six concurrent
  workers oversubscribe the pool and the 813-feature wall rises from 1688 s to 1983 s. The
  serial build is unchanged.

### Fixed
- Owned and batch Structure repair now applies the same validity and even-odd area gate as the
  borrowed entry. The owned entry returned valid output with the wrong interior (`mut13` area
  7.0008 against the even-odd 1269.282452969912, `geos-590` 24923.6972 against 21322.016175074536).
  `FixOutcome::Repaired` carries the consumed input so the owned arm can validate and call
  `prefer_matching_area`. The validity gate runs at every size. The area gate runs only on the
  paths that can lose area (the merge path and the CDT fallback, where both measured failures
  came from) and is capped at 4096 input vertices because it polygonizes the input at about
  1.5 us per vertex (measured: 7.7 ms on a 5263-vertex ring). The single-pass symdiff path
  carries its own even-odd faces, so it needs no area gate. The owned Fast arm gained the
  extreme-magnitude validation check. Pinned by
  `owned_and_batch_entries_preserve_the_even_odd_area` in `tests/repair_area_oracle.rs`.

### Benchmarks
- The README synthetic table was re-measured on 2026-11-17: 135 rows, now including `mls
  1000x3v` and `mls 10000x3v`. The real set is 2.18 s validation and 2.59 s full pass on
  1,579,028 parts.
- The CI bench baseline was re-recorded from ubuntu-24.04 on the current code, so the gate no
  longer compares against the pre-early-return numbers.

## [0.16.0] - 2026-11-15

### Added
- `host::to_host_zm`, `to_host_wkb_zm` and `to_host_ewkt_zm` deliver geometry and keep Z and M
  beside it in a `zm::ZmGeometry`. `HostReport::lost_zm` counts a delivered coordinate whose
  repaired position matched no source coordinate within 1e-10.
- `host::HostReport::notices` returns one `host::HostNotice` per change that occurred, so a host
  reports each kind of loss once, with its count. `host::HostChange` names the six kinds.
- Conformance check O compares the repaired area with an independent even-odd area: shapely
  polygonizes the delivered boundary and each face is decided by crossing parity. GEOS makeValid
  is not the oracle, because it loses parity on a coincident edge; the corpus carries the two
  walks that exposed this.
- `read_ewkt` and `write_ewkt` handle the PostGIS EWKT dialect: an optional `SRID=<n>;` prefix,
  case-insensitive, with the SRID returned beside the geometry. GDAL refuses that prefix, so it
  stays out of `read_wkt`.
- `host::HostOptions` adds a repair stage. `HostOptions::REPAIR` runs `make_valid` on points, lines
  and polygons that fail validity, on the whole collection rather than part by part, so overlapping
  members are fixed too. It reports `repaired` and `dropped_unrepairable`.
- `host::to_host_wkb` and `host::to_host_ewkt` take bytes or text from a producer, then repair and
  deliver in one call: the path where another tool hands over geometry we can fix.
- Conformance check N compares repair against `shapely.make_valid`: area, length or point count
  must not fall below GEOS, a geometry GEOS calls valid and simple must come back unchanged, and a
  degenerate input may produce nothing. It names the cases where repair fills more than GEOS.
- Conformance check M judges the delivered text with GEOS through shapely and requires both
  `is_valid` and `is_simple`, because GEOS calls a self-crossing line valid but not simple. It
  fails when no case was invalid or non-simple before repair and clean after it.
- `host::to_host_owned` takes the geometry by value. The borrowing form clones once and calls it,
  so a clean polygon costs one move instead of a second copy: 128 ns against 166 ns per polygon
  on 1.58M real polygons.
- `conformance/COVERAGE.md` is the register of every WKT and WKB surface: what is accepted, what is
  refused, and which check or test proves it.
- `host::to_host` reduces a geometry to a closed host model: point, line, polygon and their
  multi forms, finite, no empties, closed rings. It flattens collections, drops what cannot be
  stored, and picks the type from what survives. `HostReport` counts every drop and
  `host_clean` states the invariants.
- `output::sanitize` drops non-finite coordinates, empty members and open rings, so output is
  readable by a host with no empties and no NaN, such as RustGIS. It never moves a coordinate,
  and it keeps the geometry type.

- `write_wkb_iso` and `Encoding`: ISO 13249 type codes (1001 for XYZ, 2001 for XYM, 3001 for
  XYZM) as an explicit output form. `write_ewkb` keeps the PostGIS EWKB flags and its SRID
  field, so the two consumers each get the shape they read.
- `conformance/` harness plus a CI job: 118 WKT cases judged against GDAL over fourteen checks
  covering acceptance, geometry, writer semantics, writer bytes, WKB round trip, repair, and
  repair measure.

### Packaging
- `tests/geos_xml` is out of the package: 210 files and 3.90 MiB compressed, against 385 files
  and 9.3 MiB before, and against the 10 MB cap. The XML suite prints `NO TEST DIR` and passes
  when the fixtures are absent.

### Performance
- Even-odd assembly costs more on overlapping MultiPolygon parts: `overlap mp 100sh` goes from
  72.3 us (the union answer) to 1 484 us, still 10x faster than GEOS makeValid at 15 482 us.
  Dense grid improved (30x30: 2 061 to 996 us). A bowtie pays one extra dissolve overlay:
  2.28 to 3.37 us on the CI runner. The README and `docs/BENCHMARKS.md` rows were re-measured
  2026-11-05, and both CI baselines were re-recorded from the runner.

### Fixed
- The noded line path emitted a `MultiLineString` its own validator rejected (`NotSimple`,
  components intersect at interior points) for a 6-point WKB line near 1e83. Every run set now
  passes the same consistency filter as polygon demotion, bounded to 64 components and 128
  segments so large outputs keep the noder's cost. The scheduled fuzz artifact returns valid
  geometry in `Auto` and `Structure`.
- `Structure` repair no longer under-fills a polygon whose ring walks a segment twice. The
  2000-vertex walk came back valid at area 212.74 against the 1122.27 even-odd interior, and GEOS
  fills 790.49 on the same ring. Such rings now take the CDT path, which resolves parity by
  construction: the 500- and 2000-vertex walks return 193.05 and 1122.27. `tests/repair_area_oracle.rs`
  pins both areas and compares the strategies on random walks; the same change makes the walks
  faster on the bench subset (2000v 29.7 ms to 2.7 ms serial, 5.6 ms to 0.4 ms parallel).
- The WKT reader copies the first vertex's Z and M onto the closure that `Polygon::new` appends,
  so an open ring no longer leaves `extra_coords` one coordinate short. `write_wkt_zm` wrote a NaN
  Z for that closure, and every Z of such a ring was lost on the way out.
- The conformance harness looked for `conformance_dump.exe` on every platform, so the Linux CI
  job failed before running a check. It now picks the executable suffix by platform.
- `make_valid` assembles by even-odd, as GEOS does. `build_area` returned the atomic BuildArea
  faces and the MakeValid loop XORed them by ring fingerprint, so a self-crossing pentagram
  filled 4.667 where GEOS fills 3.333, and a MultiPolygon of two overlapping squares kept the
  union 7 against GEOS's 6. `build_area` now dissolves its faces (internal path) and reports the
  segments on their boundary; the loop subtracts those segments instead of ring windows and XORs
  with a real overlay; a MultiPolygon whose repaired parts overlap goes through one EvenOdd
  overlay call. Check N names no wider fill case, and the pentagram and overlap cases match GEOS.
  `fill_rule` stays accepted and unread: EvenOdd is what repair applies.
- The WKB reader refuses a polygon ring with one or two points as `WkbError::InvalidRing`. Such a
  ring is dropped by the WKT writer, so the round trip silently changed the geometry; 11 of 135,494
  fuzzed blobs hit this. A ring of three points stays readable, because GDAL round trips it.
- `HostReport.dropped_unrepairable` counts a part that `make_valid` consumed without producing a
  replacement. A zero area polygon used to vanish with the counter at zero.
- `host` repair no longer deletes what it cannot improve. When `make_valid` returns nothing for a
  family that has area or length, the reduced geometry is kept unchanged and the repair count is
  corrected; a degenerate family is dropped and counted in `dropped_unrepairable`.
- The WKT reader accepts the dimension modifier welded to the type name (`POINTZ`, `POINTM`,
  `POINTZM`, `MULTIPOLYGONZM`), the form PostGIS and GDAL both accept. A type given two
  modifiers is still refused.

- The WKB reader now reads ISO type codes, not only the EWKB high bits. Standard OGC WKB with
  Z or M used to fail with `UnexpectedGeometryType`; all 55 dimension cases now read.
- `write_wkb` panicked on `MULTIPOLYGON (((...)), EMPTY)`: the size estimate counted a ring
  count for an empty part that the writer does not emit.
- `write_ewkb` panicked on any empty geometry with Z or M, `POINT Z EMPTY` included, because
  an empty point is one coordinate with no extra ordinates. It now writes NaN for those.


### Added

- WKT Z/M support. `read_wkt_zm` returns `WktGeometry { geometry, dims, extra_coords }`,
  with the extra ordinates in flat coordinate order: z then m, exterior before holes,
  members in document order. That is the same layout `EwkbGeometry` uses, and
  `write_wkt_zm` writes the modifier back, so Z and M survive a WKT round trip.
  `read_wkt_zm_from`, `write_wkt_zm_to` and `WktGeometry` complete the surface.
- `Dims` is now the one dimension type behind both codecs, and `EwkbDims` names the same
  type, so a `WktGeometry` converts to an `EwkbGeometry` with no mapping.

### Changed

- Provenance: the ring-touch validator topology (`validation/holes.rs`,
  `validation/holes/cycle.rs`) and the polygonize face walk
  (`structure/fix_ring_graph.rs`) now cite JTS, where `PolygonRing`,
  `PolygonTopologyAnalyzer`, `PolygonNodeTopology`, `Quadrant` and
  `PolygonizeGraph.getEdgeRings` live under the Eclipse Distribution License 1.0.
  A new `NOTICE` carries the Eclipse Foundation copyright and the EDL text.
- Polygon repair core rewritten from `docs/REPAIR-CORE-SPEC.md`. The noded
  boundary goes through one even-odd parity walk over the planar faces instead
  of the BuildArea/XOR loop. The GEOS/rttopo lineage is gone from the source.
- `tests/geos_xml`: 64 files re-imported from the JTS testxml corpus (content-equivalent,
  EDL-1.0). The rest stay GEOS test data under LGPL-2.1-or-later, remain excluded from
  the crate package, and are recorded in `SOURCE.txt` and `JTS-REIMPORT.txt`.
- `tests/jts_xml` runs the JTS testxml cases the GEOS corpus lacks (81 isValid cases, 3 masked by the stricter validator) through the same dispatcher; the JTS PolygonNodeTopologyTest interior/exterior cases are a unit test on the relabelled topology.
- `docs/REPAIR-CORE-SPEC.md` states the even-odd area and MakeValid contracts for an
  independent implementation, with `tests/repair_core_spec.rs` as the acceptance gate.
- `read_wkt` accepts `POINT Z (1 2 3)`, `POINT M (...)` and `POINT ZM (...)` on every
  geometry type, keeps x and y, and drops the extra ordinates. OGR and QGIS write the
  modifier for any Z-enabled layer, so the crate now reads files GEOS reads. A member
  without a modifier inherits its collection dimension, as GEOS does. `infer_wkt_type`
  reports 3 or 4 ordinates for a dimmed geometry.
- `read_ewkb` keeps the M flag instead of reporting every 3-ordinate geometry as XYZ. An
  M geometry read and written back used to come out as Z.

### Removed

- `WktError::UnsupportedDimension`. The parser no longer rejects a dimension modifier;
  `read_wkt_zm` reports `WktError::MixedDimensions` when a collection member disagrees
  with the document dimension.

### Fixed

- The WKT writer no longer writes `EMPTY` inside a ring list. A polygon whose hole held
  no coordinates went out as `POLYGON ((...), EMPTY)`, and a multipolygon part with no
  shell went out as `MULTIPOLYGON (((EMPTY)), ...)`. OGC WKT has no EMPTY below the
  geometry level, and a strict parser rejects both: RustGIS returns `expected Open`. An
  empty ring is now dropped, an empty shell makes its polygon `POLYGON EMPTY`, and an
  empty part leaves its multipolygon, which becomes `MULTIPOLYGON EMPTY` when no part is
  writable. Checked with the RustGIS parser: the failing case now reads as a plain
  polygon.


## [0.15.0] - 2026-11-01

### Added

- `batch` module: `fix_polygon_batch`, `fix_polygon_batch_owned` and
  `fix_polygon_batch_chunked` compile with and without the `parallel`
  feature. With it on they run on the rayon pool; with it off they run a
  serial loop with the same order and the same results, so a host that
  forbids threads keeps the same call site.
- `output` module: `OutputPolicy` (`KeepAll`, `TopDimension`, `ArealOnly`),
  `apply_policy` and `make_valid_with_policy`. The pass flattens collection
  nesting and returns one homogeneous geometry, so a host whose geometry enum
  has no collection type can store the result. `OutputReport` counts kept and
  dropped parts. `KeepAll` is the default and returns the engine output
  untouched.
- Error classes: `GeometryValidationError::code()` (stable snake_case key),
  `label()` (short display name) and `class()` (one of six `ValidationClass`
  values), plus `ValidationResult::class_counts()` and `code_counts()`.
  `Display` text is unchanged.

### Changed

- Default features are `std`, `arrange`, `structure`, `validate` and
  `mimalloc`. `parallel` and `io-gpkg` are now opt-in, so a host crate no
  longer inherits a rayon pool or a bundled SQLite build. The previous default
  set is one name: `full`. A consumer that relied on either feature being on
  by default adds `features = ["parallel"]` or `features = ["io-gpkg"]`.
  The Python wheel build, the FFI builds and the GEOS bench features now name
  `parallel` themselves.

### Fixed

- The one-pass line noder no longer calls a line simple when its steps on the monotone
  axis are below the eps gate. The exit compared exactly, so a line whose last vertex
  returned within eps of the first while y rose by denormal amounts passed through
  unchanged and failed its own validation (CI fuzz smoke seed crash-1299f6ac). The exit
  now requires every step on that axis to exceed eps, and a sub-eps step falls through to
  the general noder, which nodes the sliver. The seed is committed to
  `fuzz/corpus/wkb_repair/line_monotone_eps_return.bin`.

### Performance

- `LineString` repair nodes a self-intersecting line in one pass. The old
  path sorted every coordinate by x three times (revisit guard, eps-class
  guard, eps-class guard with nodes), built an R-tree in the validator only
  to decide whether noding was needed, then built a separate segment grid
  in the noder. `noding::line::fast` carries the near-coincidence guard on
  the candidate pairs instead of a second sort, computes each segment's
  grid cell range once for the counting pass, the filling pass and the
  query, and returns the simplicity verdict itself, so `make_valid` no
  longer runs the validator first. A line strictly monotone in x or in y
  is recognised as simple in one linear pass, which is the whole cost for a
  valid line. `NodingFloat::as_f64` borrows the coordinates when the input
  is already f64, so that pass no longer copies the array first.
  Measured serial: 1000-vertex figure-8 235 us to 49 us (GEOS 3.14.1
  `unary_union` in the same run: 31 us); valid 1000-vertex line 15.8 us to
  3.4 us (GEOS 3.7 us). Parallel batch ratio: `self-int ls 1000v` 0.22x to
  0.88x, `self-int ls 500v` 0.21x to 0.92x, `self-int ls 100v` 0.73x to
  1.7x. `BENCH_SERIAL=1` fills the serial column of a GEOS-enabled bench
  run.
- `PolyMethod::Arrange` no longer runs the validator sweep on a polygon that
  needs no repair. It asks the structure fast gate first, which accepts
  exactly what the exit validator accepts for a fraction of the cost, and a
  gate-accepted result is certified so the caller skips `strip_degenerate`.
  The gate was a nested function inside `fix_polygon_owned`; it is now
  module level and shared by both methods. It is consulted only above
  `small_ring_lines`, because below that it runs its quadratic pair path and
  costs more than the sweep it replaces (32 vertices: 7.1 us against 1.6 us;
  64 vertices: 1.8 us against 5.2 us). Serial on a valid 1000-vertex
  polygon: 47 us to 16 us. GEOS 3.14.1 `make_valid` returns a clone in
  11 us, so the remainder is the cost of proving validity. At 100 vertices
  5.1 us to 2.1 us, against GEOS 2.9 us. Parallel batch ratio for
  `arrange valid 1000v`: 0.42x to 1.0x.
- `segments_collinear_overlap` tests the parametric overlap before the two
  robust orientation calls, which only decide when the fast determinant is
  exactly zero.
- The fast gate takes the accumulator dispatch once before the per-vertex
  walk instead of probing three option fields per vertex. Parallel batch, best
  of three runs, GEOS measured in the same runs: a valid 5000-vertex polygon
  12.5 us to 10.6 us (GEOS 10.4, ratio 0.78x to 0.98x) and a valid
  10000-vertex polygon 24.2 us to 21.5 us (GEOS 17.3, ratio 0.71x to 0.80x).
  No predicate changed, only the per-vertex probe is gone.
- The small-ring pair loop skips a segment pair whose bounds cannot meet,
  expanded by the ring eps for a same-ring pair and by zero for a cross-ring
  pair. A proper crossing needs the closed bounds to meet, so no test below
  can fire on a skipped pair. On the 1,579,030-polygon dataset the full pass
  goes from 4.13 s to 3.39 s (GEOS 3.06 s in the same run, ratio 0.86x to
  0.90x).
- The duplicate-ring check hashes the shell once instead of once per hole, and
  the fingerprint steps two cursors instead of taking an integer division per
  coordinate. Hash values and their order are unchanged. On the
  1,579,030-polygon dataset the full pass goes from 3.39 s to 2.10 s (GEOS
  3.25 s in the same run, ratio 0.83x to 1.55x). That row was the crate's
  worst real-world result before the change.

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.14.7] - 2026-10-17

### Added

- CRS WKT2 support for `Crs` (ISO 19162:2019 / OGC 18-010r11):
  - `Crs::to_wkt2()` emits an authoritative WKT2:2019 definition for the
    bundled EPSG CRSs 4326, 4269 and 3857. Other codes return `None`: a
    code-only `Crs` cannot synthesise a correct datum/projection, so it
    declines rather than fabricating one.
  - `Crs::from_wkt()` parses the CRS identifier out of either WKT2
    (`ID["EPSG",4326]`) or WKT1 (`AUTHORITY["EPSG","4326"]`) text using a
    byte-oriented, allocation-free scan that shares the WKT1 reader's
    whitespace/identifier predicates.
    `Crs::from_prj_wkt()` is now an alias for it.

### Fixed

- `Crs::from_prj_wkt()` only recognised WKT1's `AUTHORITY` keyword and so
  silently returned `None` on genuine WKT2 input, which uses `ID`. It is
  now WKT2-aware.
- `Crs::to_esri_wkt()`'s doc comment claimed it produced "OGC-standard
  WKT"; it emits ESRI-flavoured WKT1. Doc corrected (behaviour unchanged).

### Performance

- Valid-shape certification, the path every already-valid geometry takes, is
  about 2.1x faster on large rings and 1.6-1.8x on medium ones. The published
  `valid polygon` rows move from 47.7 to 22.4 µs parallel per polygon at
  10000v, 3.9 to 2.4 at 1000v and 0.714 to 0.396 at 100v.
- The fast-path gate no longer keeps a per-ring duplicate-vertex hash table.
  The repeated-vertex class is closed by the pair predicates themselves, which
  also removes the only per-vertex structure whose working set grew with ring
  size.
- The sub-ULP edge test and the `min_abs` extreme-magnitude reduction moved out
  of the fused per-vertex walk into a single reduction per ring.
- The self-intersecting-line noder replaced its x-active-set scans with a shared
  uniform-grid candidate index: in `crossing_only`, in `run_full`'s
  family-versus-sweep loop (which was quadratic) and in
  `sweep_ring_self_intersects`. Two whole-coordinate radix sorts are gone with
  it. `self-int ls` goes from 6.3 to 3.1 µs at 100v, 43.5 to 15.6 at 500v and
  121 to 28.8 at 1000v, and the cost now grows linearly per input doubling
  instead of quadratically.

## [0.14.6] - 2026-10-08

### Changed

- README: the hero block's second real-world timing table removed. It still
  carried the 2026-08-07 measurements (validation 3.0-3.2 s, `0.75-0.9x` on a
  GeoRepair/GEOS scale) while `## Performance` holds the 2026-09-18 set
  (2.1 s, `1.4x` on the GEOS/GeoRepair scale): the same 1,579,030-polygon
  dataset appeared twice with opposite ratio conventions. The
  `## Performance` real-world table is the single source and the hero now
  links to it.
- README: geo-ecosystem section cut to a pointer at the new
  `docs/INTEROP.md`, which carries the `geo-traits` interop surface and the
  `GeoRepairValidation` adapter reference with examples.
- README feature table: six `Cargo.toml` features were undocumented
  (`rstar`, `io-wkb`, `io-geojson`, `hotpath`, `hotpath-alloc`,
  `bench-gdal-system`); all are now listed, so the table covers all 30
  features. `proj` no longer reads "placeholder": it transforms through
  `geo/proj`.
- README limitation 5: the derived `~230x` mass-overlap speedup replaced
  with `over 200x` (the CI-gated table reads 217x), so prose claims that
  track a refreshed table are stated as ranges.
- README: `### Run benchmarks` removed (GEOS env-var commands, the CI gate
  command, the measurement-rules paragraph). Bench commands live in
  `docs/GEOS-SETUP.md`, methodology in `docs/BENCHMARKS.md`, which now also
  carries the median-of-three rule for the real-world table.
  `scripts/readme_bench_table.py` had `SECTION_END` pinned to that removed
  heading, so its boundary is now "the next h2/h3 heading"; `--check` and
  `--update` re-verified against all 133 rows.
- README: the Python and C API code blocks replaced with inline install and
  build commands (`docs/BINDINGS.md` keeps the examples). The README now
  carries no fenced code blocks.

### Fixed

- wkb_repair fuzz asserted invalid repairs on three decoded seeds (CI run
  37311463272): `crash_mut_auto_52812` (LineString -> MultiLineString with a
  piece the validator flags NotSimple), `crash_mut_auto_55853` (MLS part
  reduced to two identical points: RepeatedPoint + NotSimple),
  `crash_mut_auto_53657` (GeometryCollection member with a SelfIntersection),
  plus a slice panic in `node_family_1d` (`lo_i > hi_i`, line index starts at
  4 but ends at 0). Root causes: `LineString::make_valid` trusted the
  `simple_subline` fallback's runs without the validator's tiny-span rescale
  or the cross-run conflict filter the MultiLineString path applies (input
  span < 1e-100, subnormal-scale geometry); `run_full` accepted a `[P,P]`
  chain because `check_linestring_self_intersection` early-outs at n < 2; the
  polygon fast gate short-circuited while max/min < 1e100 even though orient
  products at 1.5e82..1.4e166 overflow f64 to inf and the overflowed sweep
  certified a ring that was genuinely self-intersecting; `node_family_1d`
  crossed its partition thresholds when a member's projected span collapsed
  inside the merge band (eps_t = inf from a subnormal len2). Verified: full
  suite green (439 lib / 49 GEOS / 25 ffi), mutation sweep over all 17 wkb
  corpus seeds (61968 bit flips x 2 modes) found=0 panics=0; the four inputs
  are committed as `fuzz/corpus/wkb_repair/regression_*.bin`.
- wkb_repair fuzz invalid output (CI run 37339799584, crash-9c50dad6, 105 b):
  a LineString vertex resting on another segment's interior - 1.24e74 away
  from the endpoint, 235x eps - was never split. `classify`'s fast path
  returned `Hit::None` once all four fast orients were definitive with
  matching signs, so it never reached the vertex-on-edge test, and the
  fall-through bbox used a coordinate-space margin (1e-12 * len^2) that is
  vacuous past len 1e12. `classify` now runs an eps vertex-on-segment screen,
  pairing each tested vertex with the orient computed against the OTHER
  segment's line (the pairing the original screen got wrong). Verified: the
  crash repairs valid in Auto and Structure; committed as
  `fuzz/corpus/wkb_repair/regression_invalid_output_eps_vertex_9c50dad6.bin`.
- The vertex-on-segment screen added for crash-9c50dad6 ran before the
  crossing/collinear tests, and its `Hit::VertexOnEdge` arm bailed
  `crossing_only` to `run_full`: ringing 1000v cost 438.257 us on CI against
  a 227.167 us baseline (limit 295.367 us, +93%, bench-gate red on a5305c2)
  and 78.6 -> 125.4 us locally (+60%). `classify` restored the validator's
  order (crossing -> collinear -> vertex) and reinstated the beyond-endpoint
  condition (Chebyshev > eps from BOTH segment endpoints, the cross-component
  `on_seg` rule), so boundary contacts fall through while the crash-9c50dad6
  contact (distances 5.26e83 / 1.24e74 vs eps 5.26e71) still fires;
  `VertexOnEdge` now splits the host segment in place - the resolution
  `test_pair` already applied - instead of bailing. Verified: ringing 0.97x
  vs the pre-screen head, worst case on a 14-case focus subset 1.25x on a
  3.1 us case (sub-us absolute), real_world fast path 0.95x; CI run
  37760162374 green including bench-gate and fuzz.
- `cargo check --no-default-features` failed: `make_valid` re-exported
  `mp_looks_valid` without the cfg gate for the arrange/structure features
  that define it (red no-std CI job). Verified: `cargo check --locked
  --no-default-features` exit 0; no-std job green.
- Fuzz-nightly per-input timeouts on wkt_repair seeds `timeout-aa3d69dc`
  (549 b, run 36844965890: `libFuzzer: timeout after 1427 seconds`) and
  `timeout-251df359` (1456 b, run 37111161330): one pathological
  MULTIPOLYGON component per input (coords mixing 4e-16 with 6.7e7) makes
  the repair pipeline's i_overlay union re-node a few dozen slivers into an
  ~1100-2000 component / 50-77k vertex face explosion, after which
  `geo::algorithm::Validation::is_valid` (geo's relate engine) was called
  on that geometry three times - in `drop_nested_components`'s
  winding-insensitive gate, in `merge_shells`' area-preservation
  `shells_look_valid` probe, and again in the MultiPolygon-level
  `drop_nested_components` - at 30-45 s per call, ~97% of total runtime
  (release: 98.9 s / 63.5 s per call; debug, which CI fuzz runs, >1200 s
  hence the timeouts). New `mp_looks_valid` probes an OGC-winding-
  normalized copy with our own Shewchuk validator instead: ~100 ms per call
  on the same geometry, identical accept/reject verdicts on every seed and
  fixture (the a27dfba6 winding case is why the probe normalizes first - the
  raw-shell probe used to send CW merge output into the polygonizer), and
  it removes the un-caught geo relate `debug_assert` from a non-catching
  site (edge_end_bundle_star.rs:116, fuzz run 35836311392 class). Both
  inputs committed as `regression_timeout_*.wkt`; release now 2.2 s / 4.2 s,
  debug 28-43 s - under the 1200 s CI limit. `corpus_replay` covers 72.
- Fuzz-nightly red on every run since the workflow's first night
  (2026-09-27..10-04, runs 36307822577..37191916307): six new crash
  inputs, four independent root causes. DD normalization:
  `segment_intersection_dd` destructured `normalize_four` but read only the
  first point from the normalized result - the other seven coordinates
  stayed raw - so every "normalized" intersection mixed scales and the
  de-normalized node points came out at raw^2 magnitude (1e167 points for a
  5.3e83 line). The crossing-only split guards then dropped those splits as
  out-of-range and the noder shipped the non-simple input unchanged: debug
  builds hit `crossing-only chains must be simple` (wkb seed 17790c39),
  release shipped `NotSimple` output. Noder contract: `run()` accepted
  `crossing_only`'s chains without re-checking them, and `run_full`
  returned the input unvalidated when clustering left zero pieces, so a
  pathological input came back as its own repair (wkb seed 146242f1: a
  line spanning 1e-231 where the absolute 1e-12 eps floor swallows every
  point and no split survives). Both paths now refuse: the
  crossing-only path audits every split before it is placed and refuses
  the whole fast path whenever a split falls outside its host segment -
  the exact mechanism that dropped the 1e167 node points above, and the
  only residual way a crossing-only chain can come out non-simple, since
  every other pair interaction is classified by the screening itself -
  so such inputs fall back to the full pipeline while clean inputs pay
  only the flag check (a per-chain validation pass was tried first and
  cost 38% on `self-int ls 1000v`, so it was replaced by this audit;
  `self-int ls 1000v` is back at parity, median 1.007 serial / 0.891
  parallel over five alternating pairs). `run_full` returns `None` when
  the pieces are empty but the input still fails the validator, and the
  caller's greedy `simple_subline` fallback therefore actually runs; the
  validator also up-scales subnormal spans (<1e-100) by an exact power
  of two before testing so orientation products cannot underflow to
  zero. Single-shell gate: a MultiPolygon
  that reduced to one surviving component skipped `validity_gate`
  entirely (wkb seed 1da58cf8 shipped a self-intersecting POLYGON that
  exact arithmetic confirms crosses); the survivor is now
  winding-normalized and gated like every other merge result while still
  returning POLYGON, which the GEOS fixtures expect. Panic containment:
  three paths still able to carry a foreign `debug_assert` to the harness
  are wrapped now - the NaN-filtered polygon's `make_valid_impl` call
  (geo relate's "topology position conflict with coordinate", make_valid
  seed 0559eed8), the whole MultiPolygon union/gate pipeline, and the
  single-survivor gate (i_overlay's `extract_ogc` `is_fill_top`
  assertion inside `unary_union`, wkt seeds aa4bb7d2 / 455657db). All
  three degrade to an empty - valid - geometry behind a `warn!`,
  mirroring the existing main-path containment; a valid input returns at
  the idempotency fast path before any of these calls, so
  repair-of-valid-input is unaffected. All six inputs are committed to
  the corpus; `corpus_replay` covers 70 and `regression_fuzz_contract`
  carries the raw-f64 make_valid seed.
- Merged MultiPolygon output could ship crossings: `merge_shells`
  converts a fully-contained component into a hole of its parent but only
  fingerprints rings the parent ALREADY had, so on `wkt_repair` seeds
  3111ecaf / edf6e65b a repaired sliver crossed the quad that had just
  been converted into a hole of the same shell - and the
  `filtered.0.len() <= 1` shortcut returned that single merged polygon
  with no validity check at all, so Auto and Structure both shipped
  output our own validator rejects with `DisconnectedInteriorRing`. The
  early return is gone: every merged result now flows through
  `validity_gate`, which escalates only when the merged geometry is
  invalid (BuildArea face decomposition over the merged edges, then over
  the pre-merge component shells, then the components that validate on
  their own, then the largest single valid component). On both seeds the
  second rung already recovers a valid MULTIPOLYGON with real area, so
  this is a correctness gate, not a data-dropping last resort. Both seeds
  are committed as corpus regressions; `corpus_replay` covers 64 inputs.
- Fuzz-nightly red for seven consecutive days (2026-09-20..26, across
  three SHAs), two independent defect classes. Over-deep collections:
  the validator accepts depths 0..=100 and `make_valid` reproduced a
  190-deep GeometryCollection verbatim, so repair shipped geometry that
  still failed `validate()` ("invalid output in mode Auto"). Members past
  `MAX_COLLECTION_DEPTH` (now one shared constant instead of a literal
  100) are spliced into their parent - an OGC collection is an unordered
  bag, so folding a wrapper level away loses nothing - and the pass is
  idempotent. Escaping assertion: `merge_shells`' area-preservation
  tie-break asked geo's own `Validation::is_valid`, whose relate engine
  carries `debug_assert!("topology position conflict with coordinate")`
  precisely when geo believes the input is valid; cargo-fuzz builds with
  `-Cdebug-assertions`, so it escaped as a fuzz crash ("make_valid
  panicked on WKB in mode Auto"). The probe only breaks a tie, so it is
  now `catch_unwind`-ed and an unanswered question counts as "not valid",
  leaving the union standing. The seven downloaded crash inputs are
  committed to the corpus; `corpus_replay` covers 62.
- Symdiff difference loop: converge instead of running into its guard.
  `make_valid_poly_symdiff` counted `count == 2` internal edges as
  "still to process" and kept them in `remaining` forever, so on the
  bench's spaghetti rings the same five faces were rebuilt on every
  pass, the accumulated area flipped between two values, and control
  fell out of the 64-iteration guard: the answer depended on an
  arbitrary constant (n=500 returned 184.681818 at guard 64 and
  193.681818 at guard 65, with 6 vs 10 rings). Counting every edge on
  the built boundary as consumed matches what the difference step is
  for, and it converges: one or two BuildArea passes instead of 64 at
  every size tested (50-2000 verts), which is where the performance had
  been going - `spaghetti 500v` 4576 -> 1514 us and `spaghetti 2000v`
  34371 -> 9783 us. The guard now panics in test builds so
  non-convergence cannot hide again, and a pinned test runs the
  self-crossing walk at 500 and 2000 verts asserting validity plus the
  converged area. Area parity against GEOS on this class is open and
  NOT claimed here (ours 216.681818 vs GEOS 144.244318 at n=500).
- Fuzz-nightly contract breach (runs 35430371542 and 35703833356,
  2026-09-19 and 2026-09-22): repair no longer collapses polygons our own
  validator accepts. The sub-ULP gate rejects some valid thin rings as
  un-certifiable (a33000-unit edge inside a 4.9e208-magnitude bbox, a
  3.95e-322 edge beside subnormal vertices), the full repair snapped the
  micro-edge away and the pipeline returned GEOMETRYCOLLECTION EMPTY for
  input it had called valid. `make_valid_with_config` now re-checks the
  input with the exit validator only on the collapsed-result path and
  returns the input unchanged (identity, GEOS MakeValid semantics) when
  the repair produced a non-polygonal result for a valid polygon. Both
  seeds replay as `fuzz/corpus/validate/regression_valid_collapse_gc_empty_*.bin`
  and `tests/regression_fuzz_contract.rs`.
- Fuzz-nightly contract breach (run 35578735657, 2026-09-21): the exact
  collinear-overlap test in `edges_intersect_general` compared parameter
  fractions (ratios to the parameterized segment's own length) on the
  a-side only, so the verdict flipped with segment direction: a ring whose
  closing edge doubles back over part of the first edge certified as Fast
  in CW order, then the OGC re-winding flipped every segment and the exit
  validator rejected the shipped output with SelfIntersection on identical
  geometry. The exact-collinear branch now evaluates the overlap span in
  both parameterizations (any span past endpoint-only touching flags, at
  any scale, matching GEOS exact-predicate parity); the near-collinear
  tolerance branch is unchanged. The gate refuses the retrace ring
  (`src/structure/gate_tests.rs`) and both windings agree
  (`src/validation/complex_tests.rs`); seed replays as
  `fuzz/corpus/make_valid/regression_auto_retrace_ring.bin`.
- Fuzz-nightly contract breach (run 35499180884, 2026-09-20): an i_overlay
  `is_fill_top` assertion fired inside `merge_shells`' `unary_union`. The
  containment site (`catch_unwind` at `src/structure/merge.rs:179`) was
  never the problem: local replay shows the panic caught and a valid
  fallback returned. The crash was harness-level: libfuzzer-sys's panic
  hook aborts the process before unwinding, so every contained panic died
  as a deadly signal under cargo-fuzz. `fuzz/fuzz_support.rs` re-installs
  an unwinding hook (all five targets call it first); target-raised and
  escaped panics still abort at libfuzzer-sys's `test_input_wrap`, so
  genuine failures remain crash artifacts while containment works as the
  profile comments promise. No dependency change: the contained i_overlay
  panic needs no upstream bump. Seed replays as
  `fuzz/corpus/make_valid/regression_i_overlay_fill_top_escape.bin`.

### Performance

- MultiPolygon validity gate: `validity_gate` opens with `is_valid_with_geo`,
  so every merged MultiPolygon result paid a second full validity pass even
  though the producing branch (the unary_union accept arm, the precision-retry
  arm) had just validated the exact geometry it hands over - the bench-gate
  row `overlap mp 100sh` ran 220.331 us against the 168.558 us baseline
  (+30.7%, gate limit 219.175). Those branches now set `certified` and the
  gate is skipped, along with the `drop_nested_components` pass on the
  certified precision-retry arm (a no-op: `re_valid` already ruled out
  nesting and invalid components). `enforce_ogc_winding` runs between the
  check and the gate but only rewrites winding toward OGC order, which a
  geometry the validator accepted already has, so the skipped gate would
  return the same verdict; the gate itself is unchanged for the path where a
  branch could not certify its own output. Interleaved A/B on
  `overlap mp 100sh` (serial/parallel us): pre-gate 0944822 255.9/63.8,
  gate c0c2cfa 368.3/95.7, this change 343.0/74.9 (-22% parallel vs the
  gate); release A/B vs 5eab330 on the bench-gate subset: 71.60 -> 69.88
  (0.98x), gate pass (40 cases within +30%).

- Line noder crossing-only fast path: repairs where every interaction is a
  proper interior crossing (figure-8 class) skip the family pass, the 2-D
  sweep, eps clustering and the piece/dedup/reconnect maps. Chains are
  built by a direct walk that reproduces `reconnect` bit-for-bit (parity
  tests in `src/noding/line_tests.rs`). Interleaved A/B: `self-int ls`
  500v 37.7 -> 16.9 us/call (2.2x), 1000v 110.5 -> 41.1 us/call (2.7x),
  `spiral ls` 500v 1.5x, 1000v 1.3x.

- Crossing-only screening guard: inputs whose segments are full-width
  chords (4+ segments spanning >=90% of the bbox on x) route straight to
  the general path. On x-scale-style geometry (coords alternating
  1e12/1e-12) every pair overlaps, so screening exhausted its classify
  budget (~33k DD-escalated pairs) before bailing and paid the general
  path twice: CI `x-scale 1000v` ran 5641-5766 us against the committed
  3487.1 us baseline (the +30% gate limit is 4533.3). With the guard the
  row returns to the pre-fast-path band: local serial A/B 9366-9471 to
  5684-6670 us (baseline era 5612-6633). Fast-path rows are unchanged
  (self-int ls 305 to 310, spiral ls 1739 to 1698, bowtie keeps the fast
  path per `crossing_only_bowtie_parity`). The screen tests x only: the
  sweep is x-driven, and full-height bowtie diagonals must stay on the
  fast path.

- Fast-path gate sweep: the mid-size path walked the rings twice - once
  to validate and collect the lines, then again inside `build_mono_chains`
  over the materialized vector. `ChainSink` now rides along in the same
  walk, `build_mono_chains` is split so a prebuilt index can be handed
  to the sweep (`has_no_intersections_from_chains`, verdict identical
  either way), and the fused path drops the bbox accumulator (the chain
  envelope is the bbox). Ring boundary handling is replicated exactly:
  the reference folds the next ring's first line into the previous
  ring's last chain and ring eps, so the flush is deferred to that line.
  `valid polygon` (parallel): 10000v 51.8 -> 39.2 us (2.63x -> 1.99x vs
  GEOS), 1000v 5.39 -> 4.32 us vs 2.42. Covered by `chain_fusion_tests`:
  8 fixtures plus a 256-case proptest asserting the fused index equals
  `build_mono_chains` and that the sweep verdict is source-blind.
- Fast-path gate line buffer pre-sized: `fast_path_check` collected one
  `Line` per window into a `Vec::new`, so a 10000-vertex ring paid three
  or four reallocations and recopies before the sweep even started; it
  now knows `total_verts` up front and allocates once. Interleaved A/B
  on the same fixture (10000v full path, alternating binary order, three
  rounds): 254.8 -> 235.7 us median. The companion fold of the sub-ULP
  flag and `|coord|` extrema into `ChainSink::push_line` measured
  slower (254.8 -> 260.1 us, 3/3 rounds) and was reverted: moving
  accumulator work into a sink method behind an `Option` deref costs
  more than the branches it removes.

## [0.14.5] - 2026-09-18

### Fixed

- `strip_degenerate` demotion contract: demoted lines are filtered with
  the validator's own predicates (`check_linestring_self_intersection` +
  `check_line_components_intersect`) instead of `prep::has_no_intersections`,
  so no dispatch arm can ship a `NotSimple` LineString/MultiLineString.
  Fixes both fuzz-nightly validity breaches; both inputs replay as
  committed corpus seeds (`fuzz/corpus/make_valid/regression_*.bin`) and
  as `tests/regression_strip_demotion.rs`.
- `strip_degenerate` polygon demotion: the exact-collinearity test
  anchors on the dominant axis's extreme vertex pair, not the first
  edge. A subnormal-length leading edge underflowed every orientation
  to zero, so a real 1000 x 2e-9 sliver (fuzz-nightly crash 2026-09-14)
  read as collinear and was demoted into a line the validator flags
  NotSimple.
- `strip_degenerate` MultiPolygon arm: components below the historical
  absolute area cut are kept when the validator accepts them; a valid
  ~1e-15-area triangle is real geometry (fuzz-nightly crash 2026-09-18
  demoted two of them into raw closed rings that read NotSimple as a
  MULTILINESTRING). Demoted boundaries now emit as open, filtered
  lines.

### Changed

- No synthetic-bench movement: the CI gate subset (40 rows) stays
  within the recorded baseline; demotion-heavy rows (collapsed 1000v,
  near-collinear 1000v, invalid bowtie ladder, sliver 1000v) within
  +/-5%.
- Guard-bound input (uniform large or small magnitude) takes an exact
  preconditioning transform instead of the CDT path: translate to the
  bbox minimum plus a power-of-two scale, with the per-coordinate
  roundtrip identity verified, then the structure fix runs at the
  preconditioned magnitude and the outcome maps back. `Fast` outcomes
  downgrade to `Repaired` so the caller re-validates at native
  magnitude (the gate's sub-ULP checks are absolute); mixed-magnitude
  input keeps the CDT route. Large bowtie at 1e12: 6.5-7.2 us to
  3.9-4.5 us per call (interleaved A/B); README large-coord rows
  unchanged within run noise.
- Per-stage profile clocks moved behind `reset_profile`: the two
  `Instant::now` calls per `fix_polygon_owned` call and their counter
  updates are skipped unless profiling is enabled (one relaxed atomic
  load remains on the default path).

## [0.14.4] - 2026-08-09

### Changed

- Valid-input fast path: the plausibility gate now records each ring's
  extremal index, so OGC winding is an O(1) orient + conditional reversal
  and `strip_degenerate` + the NaN tail are skipped for certified
  results. Valid polygon 5000v: 27.2 to 19.0-19.3 us (1.74x vs GEOS).
- Pinch-table scratch buffer moved to a thread-local (no 256-512 KB
  alloc+memset per polygon on the fast path).
- Synthetic bench: GEOS reference now routes by geometry class (lines to
  UnaryUnion, polygons/MultiPolygons to makeValid). The label-prefix
  routing had silently swapped the MP rows to UnaryUnion (~46x cheaper
  on overlapping shells), collapsing dense-grid ratios to 4-16x; they
  are back to 190-281x.
- Synthetic bench: full size ladders (91 to 133 rows). Every family now
  reaches at least 1000 vertices (or the equivalent shell/part/hole
  count) so size-scaling regressions are measurable; arrange ladder
  extended to 100/500/1000v.
- README: internal-monologue sections removed; the full 133-row
  synthetic table is restored and gated in CI
  (`scripts/readme_bench_table.py --check` fails when any bench row is
  missing from the README table).

## [0.14.3] - 2026-08-09

### Changed

- Fast-path regression fix: the LARGE-ring certifier no longer runs the
  full validator's continuation and the extreme-span extrema are fused
  into the gate accumulator (full pass 5.76-6.06s to 3.75-3.80s, 0
  invalid on the real-world set).

## [0.14.2] - 2026-08-07

### Added

- `geo-traits` feature: `make_valid_geometry`, `is_valid_geometry`,
  `validate_geometry` over the `geo-traits` `GeometryTrait`/`GeometryCollectionTrait`
  abstractions, plus a `GeoRepairValidation` newtype implementing the geo
  `validation::Validation` interface.
- Differential fuzz harness against GEOS (`tests/geos_differential.rs`).
- Fuzzing targets: `fuzz/` with `make_valid`, `validate`, `wkt_repair`,
  `wkb_repair`, and `roundtrip` entry points and a committed corpus; CI
  smoke run for each target.
- CI jobs: `cargo-semver-checks` (API compatibility gate), `cargo-audit`,
  `cargo-deny` (license/advisory/source policy in `deny.toml`), rustdoc with
  `-D warnings`, and a Python bindings job (maturin wheel + pytest).
- `docs/ARCHITECTURE.md` documenting the repair pipeline, routing rules,
  NaN/Inf policy, `keep_collapsed` semantics, and the error model.
- CI coverage for MSRV 1.88 and `no_std` builds.
- wasm32 support with runtime tests: `tests/wasm.rs` runs in Node via
  wasm-bindgen-test-runner in CI; the `wasm` feature adds browser fetch
  (synchronous XHR). The mimalloc global-allocator use site is gated to
  non-wasm targets.
- `io-gpkg` is now a DEFAULT feature (bundled SQLite, module gated out
  on wasm32); `geo_repair::io::load("*.gpkg")` works out of the box.
- `BENCH_OUTPUT=<path.gpkg>`: the real-world bench exports the repaired
  full pass as a QGIS-ready GPKG (original input order preserved).
- **C FFI maturity** (`ffi` feature): every result now carries a
  `GeoRepairErrorCode` (None/Parse/InvalidInput/InvalidGeometry/Encode/
  Panic) so C callers branch programmatically; WKT entry points
  (`geo_repair_make_valid_wkt`, `geo_repair_validate_wkt`,
  `geo_repair_validate_and_fix_wkt`, ...) over a new
  `GeoRepairStringResult`; a batch API
  (`geo_repair_make_valid_batch`, parallel flag, per-item error
  semantics, `GeoRepairWkbBuffer`); `staticlib` added to crate-type for
  static linking. Struct layouts and error codes are ABI-frozen from
  this version. New test layers: `tests/ffi.rs` (25 runtime tests
  exercised in CI on every platform) and `tests/c/test_geo_repair.c` (a
  dependency-free C harness compiled and run against the built library
  on Linux, Windows, and macOS).
- **Python bindings maturity** (`python` feature): complete WKB + WKT
  surface parity - `repair_*`, `repair_*_batch`, `par_repair_*_batch`
  (both formats), `repair_validate_*(_batch)`, `is_valid_*(_batch)`,
  `validate_*(_batch)`, `validate_and_fix_*(_batch)` (WKT batch forms
  added), `keep_collapsed` on every config-taking function, and
  `version()`. abi3 wheels (`pyo3 abi3-py38` -> `cp38-abi3`, one wheel
  per platform serves Python 3.8+); typing stubs shipped in the wheel
  (`geo_repair/__init__.pyi` + `py.typed` + package `__init__.py` shim);
  Production/Stable classifier. `tests/test_python.py` expanded from
  17 WKT-only tests to 41 covering the full surface.
- `docs/BINDINGS.md`: full API reference for both bindings. README
  gained Python and C API sections.

### Changed

- `Cargo.lock`: crossbeam-epoch 0.9.18 -> 0.9.20 (RUSTSEC-2026-0204).
- `[profile.release]` now uses `panic = "unwind"` (was "abort"): the C
  FFI's documented panic containment relies on `catch_unwind`, which is
  dead under abort - a release-built FFI would abort the host process on
  any internal panic. The bench profile keeps `panic = "abort"`.
- GEOS XML suite pinned to GEOS 24ec89dc3; the three remaining
  validator parity gaps closed with index-based checks: disconnected
  interior via ring-touch graph cycle detection (exact orient2d == 0
  touches only), nested holes sharing boundary vertices (incident-
  segment topology port), and a MultiPolygon component crossing
  another component's hole (cross-component ring pairs with
  hole-in-shell-FILL probes). Suite now 937/937 dispatched, 3,629
  overlay cases skipped, 0 unparseable.
- Validation performance (2026-08-06): per-hole shell checks moved to
  one shared shell-edge tree with exact touch probes - full-dataset
  validation 18.06s -> 4.15s (2.6 us/poly, 1.08x GEOS isValid);
  radix-sorted sweep replaces the per-ring R-tree for giants (320ms ->
  50ms); size-partitioned two-pass batch with round-robin interleave.
  Full pass: 3.8-4.0s (1.16x GEOS).
- Documentation drift fixed: GEOS suite counts in README/RELEASE.md/
  lib.rs updated to the measured 937/937 + 213 masked + 3,629 skipped
  (were 934/209/1,565 and a stale "2490/2490" lib.rs claim); RELEASE.md
  fuzz gate corrected (cargo-fuzz has no UBSan; 5 smokes + ASan).

### Fixed

- Zero-orient false positive in the proper-crossing predicate: the product
  form `o1 * o2 < 0` treated a `-0.0` orient (an exact collinear touch,
  common on snapped vertices) as a crossing. Both the full validator
  (`edges_intersect_general`) and the sweep (`segments_properly_cross`,
  `has_no_intersections`) now use a zero-safe strict opposite-sign test.
  This had inflated the real-world invalid count on the 1,579,030-part
  dataset from the true 1 non-winding defect to 2,298, and made the light
  validity gate flag every Structure output.
- `has_no_intersections` no longer skips the closing edge pair, catching
  collinear backtracking closures (a genuine self-intersection class).
- Light-gate hole containment (`holes_contained_cheap`): a hole bbox
  exceeding the shell bbox, or two distinct hole vertices touching the
  shell, now routes the polygon to repair instead of passing it through.
  Closes the DisconnectedInteriorRing passthrough-to-empty gap exposed by
  the zero-orient fix.
- Fuzz-found LineString false NotSimple: `check_linestring_self_intersection`
  used a global bbox eps (1e-12 * scale) that inflates to an absolute
  length at large coordinate magnitude (measured: 1e15-scale line, eps =
  1000 units, flagged a vertex 1 unit from another segment as on-edge).
  Non-adjacent pairs now use the ring path's per-pair predicates
  (`edges_intersect_general` with the relative collinear gate +
  segment-local `edges_vertex_on_edge`), plus an explicit vertex-revisit
  check for shared endpoints (GEOS TestSimple "interior intersection at
  vertices" cases).
- Fuzz-found strip demotion of valid slivers: the magnitude-based noise
  gate (EPS * m^2 * n * 8, m = max |coord|) demoted genuine slivers at
  large coordinate magnitude (measured: 1e15-scale ring, real area 5e14,
  computed shoelace below the worst-case cancellation bound). Replaced
  with an exact-collinearity test (robust orient == 0): only rings whose
  stored coordinates lie bit-exactly on one line are demoted, matching
  GEOS IsValid behavior.
- CI: corrected the cargo-deny arguments (explicit `check` subcommand)
  and the cargo-audit action name (`rustsec/audit-action`); fixed the
  `is_multiple_of` lint site in the GML reader found by the CI's newer
  clippy (rust 1.97).
- Fuzz harness profile: the crate's `panic = "abort"` release profile
  made `catch_unwind` dead in the cargo-fuzz build, so the library's own
  containment guards (arrange `build_cdt_safe`) never ran and the spade
  CDT "vertex insertion failed: TooLarge" panic on mixed-magnitude
  inputs escaped as a libFuzzer deadly signal. The fuzz workspace now
  overrides `[profile.release] panic = "unwind"`; the smoke + ASan
  passes exercise the real containment path.
- Fuzz-found CDT panic (crash during corpus replay): spade rejects
  coordinates whose magnitude exceeds its internal grid
  (`InsertionError::TooLarge`); `cdt::build` previously unwrapped the
  insertion and panicked. With panic = "abort" builds that panic killed
  the process. Insert errors now map to
  `MakeValidError::ConstraintFailure` and the existing `build_cdt_safe`
  fallback routes to the boolean path, so repair succeeds instead of
  aborting. Panic containment is a backstop, not the primary mechanism.
- Fuzz-found valid-polygon destruction (crash-eaab5472): three
  degeneracy gates compared extents against the ring's MAX BBOX SPREAD,
  so one distant coordinate dominated the others. A valid ring with a
  4.9e208 spike and a 1-unit base (8 ULPs at 1e15, fully representable)
  was emptied by the make_valid bbox pre-gate, then demoted to a
  LINESTRING by strip_degenerate, in every repair mode - while both our
  validator and GEOS IsValid keep it. All three gates (make_valid
  pre-gate, strip bbox_ok, has_sub_ulp_edge) now use per-axis/per-edge
  LOCAL thresholds (extent vs the coordinate rounding at that axis's own
  magnitude), and `arrange_chain` passes valid inputs through unchanged.
  Valid in, polygonal out is now enforced by regression tests for both
  fuzz-discovered rings.
- Fuzz-found WKT parser panics (crash-5909cb82): input ending
  mid-document reached unchecked `self.s[self.i]` sites in the reader
  (ring loop, multipolygon loop, parse_point peek, EMPTY checks) and
  panicked with index-out-of-bounds. All sites now guard `i < len`;
  truncated documents return `Err(WktError)`. Regression test covers the
  crash input plus 15 truncation classes; artifact committed to the
  wkt_repair corpus.
- Parser hardening follow-up: the element-loop audit found the same
  comma-then-EOF index bug in three more WKT sites (GEOMETRYCOLLECTION
  loop, MULTILINESTRING loop, MULTIPOLYGON inner ring loop - a trailing
  comma advanced `i` past the buffer end before the EMPTY check
  indexed). All guarded; truncation regression extended with those
  cases. Both readers also gained a 256-level nesting cap (WKB and WKT
  recurse per container level; a crafted document could previously
  overflow the stack - an uncatchable abort). Deep-nesting seeds added
  to both fuzz corpora.
- Fuzz-found WKB OOM abort: a crafted count field (MultiPoint/ring/
  geometry count) drove `Vec::with_capacity` into a 120 GB allocation
  that aborted the process - uncatchable by panic containment. All
  count-driven allocations now go through `read_bounded_count`, which
  rejects counts that cannot fit the remaining buffer as
  `UnexpectedEof` (a count promising more elements than the buffer
  holds IS truncation; no new public error variant at patch level). A
  new `wkb_repair` fuzz target runs the parse + repair pipeline over
  arbitrary bytes in CI (OOM-class seeds committed); the parser stress
  regression runs 200k random buffers plus every truncation of valid
  documents through both readers under panic containment.
- FFI empty-output contract: `GeoRepairResult::success`/batch success
  now return null pointers for empty outputs (the previous dangling
  Vec pointer violated the "non-null iff len > 0" contract).
- Python wheel packaging: `python/geo_repair/__init__.py` (the
  extension re-export shim) was excluded from wheels because the repo's
  `*.py` gitignore rule also drives maturin's source walker. Added a
  `!python/geo_repair/__init__.py` negation so the shim ships (and is
  committed).

## [0.14.1] - 2026-08-03

### Changed

- README refresh for crates.io: compressed validator-gap narrative,
  removed validator-comparison and giant-anatomy sections.

## [0.14.0] - 2026-08-03

### Added

- `docs.rs` metadata for publish; lockfile version sync.
- Documented the validator strictness policy: exact Shewchuk predicates
  plus a deliberate noise gate (collinear epsilon), and the exact
  predicate divergence from GEOS in the light-gate fast path.

### Fixed

- GeoPackage I/O now strips the GP binary blob header before WKB parsing;
  the real-world benchmark reads the original `data_0.gpkg`.
