# FibU native base code (C / C++)

The Galaxy Model's foundation layer, mirroring `src/galaxy.rs` so the
compressed pack format (`FIBUEND1`, literal/run codec, FNV-1a digest)
is identical in Rust, C, and C++.

| File | Layer |
|---|---|
| `include/galaxy.h` + `src/galaxy.c` | Bits 0/1, byte packing, black-hole codec, lifecycle enum (C) |
| `include/galaxy.hpp` + `src/galaxy.cpp` | Solar systems, BlackHole, Galaxy lifecycle (C++) |
| `include/dna.h` + `src/dna.c` | Genes, DNA fingerprint, RNA transcription and match (C) |
| `include/dna.hpp` + `src/dna.cpp` | Dna class, anti-duplication, solar-system match (C++) |
| `examples/demo.c` | Runnable demo: bit roundtrip, codec, DNA/RNA, life states |

## Build

```bash
gcc -std=c11 -Iinclude -c src/galaxy.c -o galaxy_c.o
gcc -std=c11 -Iinclude examples/demo.c galaxy_c.o -o fibu_demo
./fibu_demo

g++ -std=c++17 -Iinclude -c src/galaxy.cpp -o galaxy_cpp.o
```

Or with Make: `make -C native demo`

Status: the Rust binary (`cargo build --release`) is the shipping,
continuously verified build. The native code follows the same format
and tests conceptually; compile it with any C11/C++17 toolchain.
