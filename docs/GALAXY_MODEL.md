# FibU Galaxy Model

A visual, lifecycle-based model for organizing AI data. The galaxy is the
visual development surface: anyone can look at it and see what the AI knows,
how dense it is, and where it is in its life.

## Core definitions

### Binary base (0, 1)

Everything reduces to bits. A bit is 0 or 1; 8 bits pack into one byte.
The galaxy seed, every chunk, every compressed pack is bytes made of bits.
The C base code (`native/`) implements this layer first.

### Infinity

`Infinity` = unbounded data intake while alive. There is no fixed capacity
in the model: while the lifecycle state is `Expanding`, `extend()` always
accepts new data. Infinity is a property of the living phase, not of the
storage format — data still lands on disk as finite bytes at any moment.

### Solar system (dense cluster)

A `SolarSystem` = one star (core topic) plus planets (data chunks) orbiting
at a distance. Distance = `1 - relevance`, so strongly related chunks sit
close to the star and weak matches drift to the outer rings. A system is
`dense` when its planet count passes the density threshold (8 planets).
The whole point is density: related knowledge packs tightly around its star
instead of living in one flat list.

### Black hole (compression sink)

A `BlackHole` is the compression endpoint for resolving and storing data.
When data crosses the event horizon (`absorb()`), the original text is
replaced by compressed bytes plus a fingerprint digest. From outside you
can verify the fingerprint and measure the compressed size, but the
readable form stays inside. Compression is the run-length + literal codec
in `src/galaxy.rs` (mirrored in C in `native/`).

### Life

The galaxy lives through states:

```
Embryo -> Birth -> Expanding -> Mature -> Collapsing -> TheEnd
 (0/1)    seed     infinity ON   stop       black hole   final
                    while alive   expanding  absorbs all  pack
```

- `Embryo` — only the binary base exists (0/1, seed bytes).
- `Birth` — the seed forms the first solar system.
- `Expanding` — infinity is on: the galaxy grows for as long as it lives.
- `Mature` — `stop_expansion()`: before death, expansion stops by definition.
  New data is refused; existing systems stay readable.
- `Collapsing` — the massive black hole absorbs every system.
- `TheEnd` — see below.

### The End

`The End` is the final definition of a galaxy's life. `the_end()` runs the
massive black-hole compression pack over everything that remains: all
systems, memory, and rules context are packed into one immutable archive
(`fibu-galaxy.end`) with a single singularity fingerprint. After The End:

- the archive never expands again,
- `extend()` always fails with "the end is final",
- the fingerprint is the galaxy's last word — verify it and you verify
  the whole life.

## Visual development

`fibu galaxy visual` renders the galaxy as text: the star at the center,
planets placed on rings by distance, density per system, the black hole's
absorbed byte count, and the lifecycle state. The same structure maps
directly to a canvas/WebGL view later (star = node, planet = node,
distance = radius), which is the AI visual development path.

## Code map

| Layer | Rust (shipping binary) | C / C++ (base code model) |
|---|---|---|
| Bits 0/1, packing | `src/galaxy.rs` helpers | `native/include/galaxy.h`, `native/src/galaxy.c` |
| Lifecycle, systems, black hole | `src/galaxy.rs` | `native/include/galaxy.hpp`, `native/src/galaxy.cpp` |
| CLI / visual | `fibu galaxy ...` in `src/main.rs` | `native/examples/demo.c` |
