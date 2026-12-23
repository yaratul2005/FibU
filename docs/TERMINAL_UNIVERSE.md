# Terminal Universe

Open FibU's binary universe directly in a terminal.

```sh
cargo build --release
./target/release/fibu space
```

In Windows CMD use `target\release\fibu.exe space`. The view fills the terminal's alternate screen. Maximize the terminal or use its full-screen shortcut where supported. Press Q to restore the previous screen and exit.

## Navigation

| Key | Action |
| --- | --- |
| + or Enter | Zoom into the selected galaxy, system or planet |
| - or Esc | Zoom out |
| Left/Right or A/D | Select a galaxy, system or planet at the current level |
| 0 | Return to the universe |
| Space | Pause or resume animation |
| R | Refresh stored knowledge |
| Q or Ctrl+C | Exit |

The display polls stored knowledge every two seconds, including while animation is paused. Cosmos groups become solar systems and their active chunks become planets. Groups with more organized data grow brighter and larger. A group with at least two active planets has a formed sun. Cortex's accepted media appears in a separate galaxy.

Text and images keep their orbital positions. Video and audio planets orbit continuously. Text tagged `dynamic` or `live`, or whose source starts with `dynamic:` or `live:`, also orbits. New arrivals briefly brighten in the system view. The binary vortex and neural background animate independently.

## Collect while viewing

Run Cortex in another terminal from the same working directory.

```sh
./target/release/fibu cortex run
./target/release/fibu space
```

The viewer reads the existing data cloud and Cortex archive. It does not start collection itself. Keep the same `FIBU_DATA`, `FIBU_COSMOS` and `FIBU_CORTEX_DIR` settings in both terminals if using custom paths. Review and duplicate items remain outside the active formations.

Use `--fps 10` for a lighter animation. For a non-interactive text snapshot

```sh
./target/release/fibu space --once --width 100 --height 32
```

The snapshot is useful in notebooks and redirected output. Interactive animation requires a terminal with virtual terminal support. Unix terminals also need `stty`.
