# Reel and loaded tape

Main tests: [`tests/package/carrier.rs`](../crates/footprint-tools/tests/package/carrier.rs). Example:
[`component_reel.rs`](../crates/footprint-tools/examples/component_reel.rs).

`carrier::build_reel` draws a [component](COMPONENT.md), from either source, in the first pockets of
its tape, with the tape running off a reel. It is for looking at: it has no part in the component's
STEP file or measurements and claims no compliance with a standard. It needs no feature.

## 1. Frame and groups

- **FP-CAR-1.1** X runs along the tape and Y across it from its lower edge. Z = 0 is the top of the
  web, and pockets go down. The reel hangs below the end of the strip, its axle along Y.
- **FP-CAR-1.2** Input is in integer nanometres, meshes in millimetres.
- **FP-CAR-1.3** Reel, winding, tape, cover film and the package of each pocket are separate groups of
  named meshes. `Loaded::view` joins them for `component::glb`.
- **FP-CAR-1.4** All plastic of the reel is material slot 0, all of the tape slot 1, the first contact
  of every polarized package slot 2 and a cover film slot 3. The package's own slots follow from 4.
- **FP-CAR-1.5** `set_colors` changes the colours of slots 0 to 2 and nothing else. The defaults are
  `#3EB2F2` for the reel and `#444E5A` for the tape.

## 2. Tape

- **FP-CAR-2.1** Pockets and sprocket holes have pitches of their own and open through the web. The
  row of holes is along either edge. Pockets count towards positive or negative X, and the tape
  travels the other way.
- **FP-CAR-2.2** Holes and pockets lie inside the tape and overlap neither each other nor themselves,
  with the largest cavity.
- **FP-CAR-2.3** The walls of a pocket are as thick as the web, or thinner where there is no room
  outside.
- **FP-CAR-2.4** The strip starts after the empty leader. It ends midway between two holes, at least
  half a pocket pitch past the first and last pocket.

## 3. Package

- **FP-CAR-3.1** A package with its bottom up is turned 180° about X. Then every package is turned
  counter-clockwise about Z, moved with its origin to the centre of the pocket and lowered until it
  lies on the floor. It is never scaled.
- **FP-CAR-3.2** A supplied model that does not pass `Supplied::check` is refused. `Package::polarized` says
  whether pin 1 matters: without it a model that fits either way around goes on the tape, and no contact is
  drawn as the first.
- **FP-CAR-3.3** The largest envelope, turned, fits the smallest cavity in X, Y and depth. The envelope
  contains the package that is drawn.
- **FP-CAR-3.4** A marking is left out of parts that lie on it.
- **FP-CAR-3.5** Every pocket comes with its centre, the pose of its package and the place of its first
  contact.

## 4. Reel

- **FP-CAR-4.1** The wound tape is one ring. Its radius is estimated from the area of the tape that is
  left, the parts and the trailer less the strip, or given. It fits inside the flanges with one more
  layer.
- **FP-CAR-4.2** `Molding` has the bore, keyways, clearance, thicknesses and windows.
  `Details::Illustration` fills them in for a typical reel: four slim spokes, or three broad webs from
  250 mm on. `Loaded::illustrated` and `Loaded::estimated` say which figures are not the caller's.
  Windows span 20° or more, and the spokes between them are wider than the ribs on both sides.

## 5. Limits

- **FP-CAR-5.1** `Sample` holds the number of pockets and the caller's limits, 80 pockets and 192 holes
  by default. Beyond them, or beyond 512 pockets, 1024 holes or 4 million triangles of packages, it is
  refused before anything is drawn. `Sample::readable` gives as many pockets as three quarters of the
  flange, at most all parts and at most what these defaults and the tape left on the roll allow.
- **FP-CAR-5.2** Lengths are at most 1 m.

## Known gaps

- Splices, sloping cavity walls, compression of the winding and movement of the parts are not modelled.
