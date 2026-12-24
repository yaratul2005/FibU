# Hardware Sync, Auto-Detection, Capabilities, Issue Checks, Free-Hand

FibU's hardware layer (`src/hardware.rs`). The mind should know the
machine it lives on, notice when that machine changes, check its own
health, and — only when a human deliberately unlocks it — reach any
driver or hardware tool on the system.

## Auto-detection

`fibu hardware` detects, with the standard library only: OS, CPU
architecture, core count, environment-reported CPU model, host name.
Anything std cannot see (RAM size, GPU model, cameras) is never
guessed — it appears in the capabilities table with an honest status.

## Hardware sync

`fibu hardware sync` writes a snapshot to `fibu-hardware.txt`
(`FIBU_HARDWARE`): inventory summary, capability availability, sync
time, and a DNA fingerprint of the inventory. Later runs compare the
live fingerprint against the snapshot and report `in sync` or `DRIFT`,
so hardware changes are noticed instead of silently absorbed.

## Capabilities framework

Every capability is registered with an ID, a status
(AVAILABLE / DEGRADED / UNAVAILABLE), and a plain detail:

| ID | Capability | Typical status in this build |
|---|---|---|
| HW-CPU | CPU compute | AVAILABLE |
| HW-FS | Filesystem state | AVAILABLE |
| HW-GPU | GPU acceleration | UNAVAILABLE until wgpu milestone (DEGRADED if requested early) |
| HW-CAM | Camera capture | UNAVAILABLE (synthetic/file eye sources) |
| HW-MIC | Microphone | UNAVAILABLE (WAV file analysis) |
| HW-NET | Network egress | DEGRADED (research requires curl and host internet access) |
| HW-SER | Serial ports | DEGRADED/AVAILABLE by device scan |
| HW-TOOL | Rust toolchain | AVAILABLE if cargo on PATH |
| HW-FREE | Free-hand access | DEGRADED until enabled |

New hardware support = a new probe row here plus a core that uses it.

## Issue check framework

`fibu hardware check` runs the base checks (state directory writable,
CPU cores, toolchain) and appends subsystem checks (galaxy pack
verification at The End, escalated sustained errors). Every line is
PASS / WARN / FAIL with a problem-dictionary ID where one applies
(P050-P053 cover hardware; `fibu errors diagnose <text>` explains all).

## Free-hand mode (any driver, any hardware tool)

Free-hand is FibU's open hand: run ANY program — `pnputil`, `devcon`,
`systeminfo`, `hostname`, `lsusb`, vendor CLIs — through the binary,
with output captured and failures sustained into the error log.

```bash
fibu hardware freehand enable     # deliberate, printed warning, persisted
fibu hardware exec hostname
fibu hardware exec pnputil /enum-drivers
fibu hardware freehand disable    # back to guarded default
```

Rules of the hand:

1. **Off by default.** `exec` refuses while off and logs P052.
2. **Program + argv only.** No shell interpolation, ever.
3. **30-second cap.** The started process is killed. Long operations belong in your own terminal (P053).
4. **Every run is logged.** Start and end are appended to
   `fibu-hardware.txt.freehand.log`; nothing runs if that file cannot be
   written. Arguments are logged as typed, so do not pass secrets.
   Failures and timeouts also appear in `fibu errors`.
5. **Your machine, your responsibility.** Free-hand can touch real
   drivers; enable it when you mean it, disable it when done.

State: enabled flag persists next to the hardware snapshot
(`fibu-hardware.txt.freehand`), visible in `fibu self`.
