# CLAUDE.md - Claude Code Guidance for RVX

## Project Overview

RVX is a RISC-V Virtual Platform simulation framework for testing embedded software without physical FPGA hardware. Primary target is Intel NIOS-V softcores, but the architecture is generic for any RV32 target.

**Repository**: `rvx/`  
**Language**: Rust (Edition 2024)  
**Min Rust Version**: 1.85  

## Build Commands

```bash
# Build all crates
cargo build

# Build with all features
cargo build --all-features

# Run tests
cargo test

# Run tests for specific crate
cargo test -p rvx-core

# Check without building
cargo check

# Clippy lints
cargo clippy --all-targets --all-features

# Format code
cargo fmt

# Build release
cargo build --release
```

### Feature Flags

**rvx-core:**
- `rv32i` (default): RV32I base integer ISA
- `rv32e`: RV32E embedded (16 registers)
- `ext_m` (default): Multiply/divide extension
- `ext_c`: Compressed instructions
- `ext_zicsr` (default): CSR instructions
- `trace`: Enable instruction tracing hooks

**rvx-periph:**
- `uart`, `timer`, `gpio` (default): Built-in peripheral models
- `svd`: SVD file parsing support

**rvx-debug:**
- `gdb`: GDB Remote Serial Protocol server

## Architecture Summary

See `ARCHITECTURE.md` for full details. Key abstractions:

```
rvx-core          Core simulation: CpuState, Bus, Peripheral trait, decode/execute
rvx-debug         Time-travel: Timeline, SystemSnapshot, TraceEvent
rvx-periph        Peripheral models: UART, Timer, GPIO, SVD parsing
rvx-niosv         NIOS-V target: config loading, Altera peripherals, CLI
```

### Key Traits

**`Peripheral`** (rvx-core/src/bus.rs): Memory-mapped device interface
```rust
trait Peripheral: Send {
    fn name(&self) -> &str;
    fn address_range(&self) -> Range<u32>;
    fn read(&mut self, offset: u32, size: AccessSize) -> BusResult<u32>;
    fn write(&mut self, offset: u32, size: AccessSize, value: u32) -> BusResult<()>;
    fn tick(&mut self, cycles: u64) -> Option<IrqSignal>;
    fn reset(&mut self);
    fn snapshot(&self) -> Box<dyn PeripheralSnapshot>;
    fn restore(&mut self, snapshot: &dyn PeripheralSnapshot);
}
```

## Implementation Status

### Phase 1: Core Simulator ✅ IN PROGRESS

- [x] Project structure and Cargo workspace
- [x] `CpuState` with registers, PC, CSRs
- [x] `CsrFile` with machine-mode CSRs
- [x] `Bus` with ROM/RAM regions
- [x] `Peripheral` trait definition
- [x] `Instruction` enum and `decode()` function
- [x] `execute()` for RV32I instructions
- [x] `InterruptController`
- [ ] Integration: `Simulator` struct combining all components
- [ ] ELF loading
- [ ] Basic test programs

### Phase 2: Debug Infrastructure ⏳ NOT STARTED

- [ ] `SystemSnapshot` serialization
- [ ] `Timeline` with periodic snapshots
- [ ] `TraceEvent` logging
- [ ] Breakpoints and watchpoints
- [ ] `goto_cycle()` and `step_back()`

### Phase 3: SVD Integration ⏳ NOT STARTED

- [ ] SVD parsing with `svd-parser`
- [ ] Peripheral model code generator
- [ ] UART model
- [ ] Timer model
- [ ] GPIO model

### Phase 4: Debug Interfaces ⏳ NOT STARTED

- [ ] GDB RSP server
- [ ] CLI debugger
- [ ] VCD trace export

### Phase 5: NIOS-V Target ⏳ NOT STARTED

- [ ] TOML configuration parsing
- [ ] Altera Avalon JTAG UART
- [ ] Altera Avalon Timer
- [ ] Integration tests with real NIOS-V firmware

## Code Conventions

### Error Handling

- Use `thiserror` for error types
- Return `Result<T, E>` for fallible operations
- Use `BusResult<T>` for memory operations

### Naming

- Types: `PascalCase`
- Functions/methods: `snake_case`
- Constants: `SCREAMING_SNAKE_CASE`
- Modules: `snake_case`

### Documentation

- All public items must have doc comments
- Use `#![warn(missing_docs)]` in lib.rs
- Include examples in doc comments where helpful

### Testing

- Unit tests in same file as implementation (`#[cfg(test)]` module)
- Integration tests in `tests/` directory
- Use `pretty_assertions` for better diff output
- Test both success and error paths

### no_std Compatibility

- `rvx-core`, `rvx-debug`, `rvx-periph` are `#![no_std]` compatible
- Use `alloc` crate for heap allocations
- Only `rvx-niosv` (the binary) requires `std`

## Current Focus

**Immediate next steps:**

1. Create `Simulator` struct in `rvx-core` that combines:
   - `CpuState`
   - `Bus`
   - `InterruptController`
   
2. Implement the main simulation loop:
   - Fetch instruction from `bus.read(cpu.pc)`
   - Decode with `decode()`
   - Execute with `execute()`
   - Handle result (advance PC, take branch, handle exception)
   - Tick peripherals
   - Check interrupts

3. Add ELF loading using `goblin` crate

4. Create simple test programs (assembly) to verify execution

## Testing Strategy

### Unit Tests
Each module has `#[cfg(test)]` tests for individual functions.

### RISC-V Architectural Tests
Use official `riscv-arch-test` suite:
```bash
# After implementation is complete
cd tests/riscv-arch-test
make RISCV_TARGET=rvx RISCV_DEVICE=I
make RISCV_TARGET=rvx RISCV_DEVICE=M
```

### Integration Tests
Test full system with sample firmware in `examples/`.

## File Organization

```
rvx/
├── ARCHITECTURE.md      # Design documentation
├── CLAUDE.md            # This file
├── Cargo.toml           # Workspace definition
├── crates/
│   ├── rvx-core/        # Core simulation
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── cpu.rs       # CpuState
│   │       ├── csr.rs       # CSR file
│   │       ├── bus.rs       # Bus, Peripheral trait
│   │       ├── decode.rs    # Instruction decoder
│   │       ├── execute.rs   # Instruction executor
│   │       └── interrupt.rs # Interrupt controller
│   ├── rvx-debug/       # Time-travel debugging
│   ├── rvx-periph/      # Peripheral models
│   └── rvx-niosv/       # NIOS-V target
├── examples/            # Sample firmware
├── tests/               # Integration tests
└── tools/               # Code generators, etc.
```

## Useful References

- [RISC-V Unprivileged Spec](https://riscv.org/specifications/)
- [RISC-V Privileged Spec](https://riscv.org/specifications/privileged-isa/)
- [svd2rust documentation](https://docs.rs/svd2rust/)
- [GDB Remote Serial Protocol](https://sourceware.org/gdb/onlinedocs/gdb/Remote-Protocol.html)
- [Intel NIOS-V Processor Reference](https://www.intel.com/content/www/us/en/docs/programmable/683632/)
