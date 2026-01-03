# RVX Architecture

**RISC-V Virtual Platform Simulation Framework**

> Version 1.0 DRAFT | Status: Proposed Architecture

## 1. Executive Summary

### 1.1 Purpose

RVX is a RISC-V Virtual Platform (VP) simulation framework enabling developers to test and debug embedded software targeting NIOS-V and other RISC-V softcores without requiring physical FPGA hardware.

### 1.2 Scope

The framework provides:

- Functional-accurate RISC-V instruction set simulation (RV32I/E with M, C, Zicsr extensions)
- Generic memory-mapped peripheral interface supporting SVD-derived device models
- Time-travel debugging with full state visibility and cycle-accurate replay
- Compile-time configuration for different softcore memory maps
- GDB Remote Serial Protocol server for IDE integration

### 1.3 Testing Classification

This simulation approach is classified as **Virtual Platform Testing** or **Software-in-the-Loop (SIL)** testing. Unlike Processor-in-the-Loop (PIL) testing which uses actual silicon, virtual platform testing executes real compiled code against functionally-accurate models of the target hardware.

---

## 2. System Overview

### 2.1 High-Level Architecture

```
┌─────────────────────────────────────────────────────────────────┐
│                    Debug Interface Layer                        │
│   ┌─────────────┐  ┌─────────────┐  ┌─────────────────────────┐ │
│   │ GDB RSP     │  │ CLI         │  │ Rust API                │ │
│   │ Server      │  │ Debugger    │  │ (programmatic control)  │ │
│   └─────────────┘  └─────────────┘  └─────────────────────────┘ │
├─────────────────────────────────────────────────────────────────┤
│                    Time-Travel Layer                            │
│   ┌─────────────────────────────────────────────────────────┐   │
│   │ Timeline: Snapshots + Trace Log + Replay Engine         │   │
│   └─────────────────────────────────────────────────────────┘   │
├─────────────────────────────────────────────────────────────────┤
│                    Simulation Core                              │
│   ┌───────────────┐  ┌───────────────┐  ┌─────────────────┐    │
│   │   CPU State   │  │   Decoder +   │  │   Interrupt     │    │
│   │   (regs,pc,   │  │   Executor    │  │   Controller    │    │
│   │   csrs)       │  │   RV32I[M][C] │  │                 │    │
│   └───────────────┘  └───────────────┘  └─────────────────┘    │
├─────────────────────────────────────────────────────────────────┤
│                    Memory Subsystem                             │
│   ┌─────────────────────────────────────────────────────────┐   │
│   │ Bus<P: Peripheral>                                      │   │
│   │   ├── ROM Region (configurable base/size)               │   │
│   │   ├── RAM Region (configurable base/size)               │   │
│   │   └── MMIO Regions (peripheral dispatch)                │   │
│   └─────────────────────────────────────────────────────────┘   │
├─────────────────────────────────────────────────────────────────┤
│                    Peripheral Models                            │
│   ┌──────────┐  ┌──────────┐  ┌──────────┐  ┌──────────────┐   │
│   │   UART   │  │  Timer   │  │   GPIO   │  │ Custom FPGA  │   │
│   │   Model  │  │  Model   │  │   Model  │  │ Peripherals  │   │
│   └──────────┘  └──────────┘  └──────────┘  └──────────────┘   │
└─────────────────────────────────────────────────────────────────┘
```

### 2.2 Crate Organization

| Crate | Description |
|-------|-------------|
| `rvx-core` | Generic RISC-V simulator: CPU state, decoder, executor, bus traits, interrupt controller. No target-specific dependencies. |
| `rvx-debug` | Time-travel infrastructure: Timeline, snapshots, trace logging, replay engine. GDB RSP server implementation. |
| `rvx-periph` | Generic peripheral models: UART, Timer, GPIO, Interrupt Controller. SVD parsing utilities. |
| `rvx-niosv` | NIOS-V specific configuration: Memory map, peripheral instantiation, SVD for Intel/Altera peripherals. |

---

## 3. Core Components

### 3.1 CPU State

```rust
/// CPU architectural state - fully serializable for snapshots
#[derive(Clone, Serialize, Deserialize)]
pub struct CpuState {
    /// Program counter
    pub pc: u32,
    
    /// General-purpose registers x0-x31 (x0 hardwired to 0)
    pub regs: [u32; 32],
    
    /// Control and Status Registers
    pub csrs: CsrFile,
    
    /// Cycle counter for timing
    pub cycle_count: u64,
    
    /// Halt state
    pub halted: bool,
    
    /// Wait-for-interrupt state
    pub wfi: bool,
}
```

Compile-time configuration via Cargo features:
- `rv32e`: Reduced register file (16 registers instead of 32)
- `ext_m`: Integer multiply/divide extension
- `ext_c`: Compressed instructions extension
- `ext_zicsr`: CSR instructions (required for interrupts)

### 3.2 Memory Bus and Peripheral Interface

```rust
/// Memory access size for bus transactions
#[derive(Debug, Clone, Copy)]
pub enum AccessSize {
    Byte,      // 8-bit
    HalfWord,  // 16-bit
    Word,      // 32-bit
}

/// Core trait for memory-mapped peripherals
pub trait Peripheral: Send {
    /// Unique name for this peripheral instance
    fn name(&self) -> &str;
    
    /// Address range this peripheral responds to
    fn address_range(&self) -> Range<u32>;
    
    /// Handle a read from offset within peripheral's address space
    fn read(&mut self, offset: u32, size: AccessSize) -> BusResult<u32>;
    
    /// Handle a write to offset within peripheral's address space
    fn write(&mut self, offset: u32, size: AccessSize, value: u32) -> BusResult<()>;
    
    /// Advance peripheral state by N cycles, return interrupt signal if any
    fn tick(&mut self, cycles: u64) -> Option<IrqSignal>;
    
    /// Reset peripheral to power-on state
    fn reset(&mut self);
    
    /// Capture current state for time-travel debugging
    fn snapshot(&self) -> Box<dyn PeripheralSnapshot>;
    
    /// Restore from a previous snapshot
    fn restore(&mut self, snapshot: &dyn PeripheralSnapshot);
}
```

### 3.3 Instruction Decoder

The decoder uses Rust's pattern matching to efficiently decode RISC-V instructions:

```rust
pub enum Instruction {
    // RV32I Base
    Lui { rd: u8, imm: u32 },
    Auipc { rd: u8, imm: u32 },
    Jal { rd: u8, imm: i32 },
    Jalr { rd: u8, rs1: u8, imm: i32 },
    Branch { funct3: u8, rs1: u8, rs2: u8, imm: i32 },
    Load { funct3: u8, rd: u8, rs1: u8, imm: i32 },
    Store { funct3: u8, rs1: u8, rs2: u8, imm: i32 },
    OpImm { funct3: u8, rd: u8, rs1: u8, imm: i32 },
    Op { funct3: u8, funct7: u8, rd: u8, rs1: u8, rs2: u8 },
    // ... etc
    
    Invalid(u32),
}

pub fn decode(bits: u32) -> Instruction;
```

### 3.4 Interrupt Controller

```rust
pub struct InterruptController {
    /// Pending external interrupts
    pending: u32,
    
    /// Priority levels (optional, for PLIC-like behavior)
    priorities: [u8; 32],
    
    /// Threshold (interrupts below this are masked)
    threshold: u8,
}

impl InterruptController {
    /// Check if any interrupt should be taken given current CPU state
    pub fn check_pending(&self, cpu: &CpuState) -> Option<u8>;
    
    /// Signal from peripheral
    pub fn signal(&mut self, irq: IrqSignal);
}
```

---

## 4. Time-Travel Debugging

### 4.1 Design Philosophy

The time-travel debugging system uses a hybrid approach:

- **Snapshots**: Complete system state captured at configurable intervals (e.g., every 10,000 cycles)
- **Trace Log**: Lightweight records of state changes between snapshots
- **Replay**: Deterministic re-execution from snapshot to reach any intermediate state

### 4.2 Snapshot Structure

```rust
#[derive(Clone, Serialize, Deserialize)]
pub struct SystemSnapshot {
    /// Cycle count when snapshot was taken
    pub cycle: u64,
    
    /// CPU architectural state
    pub cpu: CpuState,
    
    /// Complete RAM contents
    pub ram: Vec<u8>,
    
    /// Peripheral states (type-erased)
    pub peripherals: HashMap<String, Vec<u8>>,
}
```

### 4.3 Trace Events

```rust
pub enum TraceEvent {
    Instruction { cycle: u64, pc: u32, bits: u32, disasm: String },
    MemoryRead { cycle: u64, addr: u32, size: AccessSize, value: u32 },
    MemoryWrite { cycle: u64, addr: u32, size: AccessSize, old_value: u32, new_value: u32 },
    RegisterWrite { cycle: u64, reg: u8, old_value: u32, new_value: u32 },
    InterruptTaken { cycle: u64, irq: u8, handler_pc: u32 },
    Exception { cycle: u64, cause: u32, tval: u32 },
}
```

### 4.4 Timeline Manager

```rust
pub struct Timeline {
    snapshots: VecDeque<SystemSnapshot>,
    max_snapshots: usize,
    snapshot_interval: u64,
    trace_buffer: Vec<TraceEvent>,
}

impl Timeline {
    /// Navigate to a specific cycle
    pub fn goto_cycle(&self, target: u64, sim: &mut Simulator) -> Result<(), TimelineError>;
    
    /// Step backward by one instruction
    pub fn step_back(&self, sim: &mut Simulator) -> Result<(), TimelineError>;
    
    /// Get memory value at a specific cycle
    pub fn memory_at_cycle(&self, addr: u32, cycle: u64) -> Option<u32>;
}
```

---

## 5. SVD Integration

### 5.1 Pipeline

```
SVD File (XML)
     │
     ▼
┌─────────────────────┐
│   svd-parser crate  │  Parse XML into Rust structures
└─────────────────────┘
     │
     ▼
┌─────────────────────┐
│  Model Generator    │  Generate Rust peripheral model
│  (custom tool)      │  with register layout and stubs
└─────────────────────┘
     │
     ▼
┌─────────────────────┐
│  Generated Model    │  Implements Peripheral trait
│  my_uart.rs         │  Developer fills in behavior
└─────────────────────┘
```

---

## 6. Configuration

### 6.1 TOML Configuration Format

```toml
# niosv_m.toml

[cpu]
isa = "rv32im_zicsr"
reset_vector = 0x0000_0000

[memory.rom]
base = 0x0000_0000
size = 0x0001_0000  # 64 KB

[memory.ram]
base = 0x0002_0000  
size = 0x0000_8000  # 32 KB

[[peripherals]]
name = "jtag_uart"
type = "altera_avalon_jtag_uart"
base = 0x1000_0000
irq = 0

[[peripherals]]
name = "timer0"
type = "altera_avalon_timer"
base = 0x1000_1000
irq = 1
```

---

## 7. Implementation Phases

| Phase | Duration | Deliverables |
|-------|----------|--------------|
| 1 | 2-3 weeks | **Core Simulator**: RV32I decoder/executor, Bus with RAM/ROM, CSR support, Peripheral trait |
| 2 | 2 weeks | **Debug Infrastructure**: State serialization, Timeline with snapshots, Trace logging, Breakpoints |
| 3 | 1-2 weeks | **SVD Integration**: SVD parser, Peripheral model generator, Example models |
| 4 | 2 weeks | **Debug Interfaces**: GDB RSP server, CLI debugger, VCD export |
| 5 | 1-2 weeks | **NIOS-V Target**: Configuration, Altera peripheral models, Integration testing |

---

## 8. Dependencies

| Crate | Purpose |
|-------|---------|
| `serde` | Serialization for snapshots and configuration |
| `toml` | Configuration file parsing |
| `svd-parser` | SVD file parsing |
| `goblin` | ELF binary loading |
| `bitvec` | Efficient interrupt pending/enable bitmaps |
| `thiserror` | Error type derivation |
| `log` | Logging infrastructure |

---

## Appendix A: RISC-V ISA Reference

| Extension | Name | Instructions |
|-----------|------|--------------|
| I | Base Integer | LUI, AUIPC, JAL, JALR, Bxx, Lx, Sx, ALU ops, FENCE, ECALL, EBREAK |
| M | Multiply/Divide | MUL, MULH, MULHSU, MULHU, DIV, DIVU, REM, REMU |
| C | Compressed | 16-bit encodings of common instructions |
| Zicsr | CSR Instructions | CSRRW, CSRRS, CSRRC, CSRRWI, CSRRSI, CSRRCI |

## Appendix B: Glossary

| Term | Definition |
|------|------------|
| CSR | Control and Status Register |
| ISS | Instruction Set Simulator |
| MMIO | Memory-Mapped I/O |
| PAC | Peripheral Access Crate |
| PIL | Processor-in-the-Loop |
| RSP | Remote Serial Protocol (GDB) |
| SIL | Software-in-the-Loop |
| SVD | System View Description |
| VP | Virtual Platform |
