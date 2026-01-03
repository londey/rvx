# RVX - RISC-V Virtual Platform

A Rust-based RISC-V instruction set simulator with time-travel debugging, designed for testing embedded software targeting NIOS-V and other RISC-V softcores.

## Features

- **Functional-accurate simulation** of RV32I/E with M, C, Zicsr extensions
- **Memory-mapped peripheral interface** with SVD support for device modeling
- **Time-travel debugging** with state snapshots and cycle-accurate replay
- **GDB integration** via Remote Serial Protocol
- **`no_std` compatible** core for embedded use cases

## Quick Start

```bash
# Build all crates
cargo build

# Run tests
cargo test

# Run the NIOS-V simulator (once implemented)
cargo run -p rvx-niosv -- --config niosv_m.toml --elf firmware.elf
```

## Crate Structure

| Crate | Description |
|-------|-------------|
| `rvx-core` | CPU state, decoder, executor, memory bus, peripheral trait |
| `rvx-debug` | Time-travel debugging, snapshots, GDB server |
| `rvx-periph` | UART, Timer, GPIO models, SVD parsing |
| `rvx-niosv` | NIOS-V configuration and CLI |

## Documentation

- [ARCHITECTURE.md](ARCHITECTURE.md) - Detailed design documentation
- [CLAUDE.md](CLAUDE.md) - Development guidance for Claude Code

## Status

🚧 **Under Development** - Core instruction execution is implemented, working toward a complete simulator.

## License

MIT OR Apache-2.0
