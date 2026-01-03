//! # rvx-debug
//!
//! Time-travel debugging infrastructure for the rvx RISC-V simulator.
//!
//! ## Features
//!
//! - Periodic state snapshots for fast navigation
//! - Instruction-level trace logging
//! - Deterministic replay from any snapshot
//! - Breakpoints and watchpoints
//! - GDB Remote Serial Protocol server (optional `gdb` feature)
//!
//! ## Architecture
//!
//! The debugging system uses a hybrid approach:
//!
//! 1. **Snapshots**: Complete system state captured at configurable intervals
//! 2. **Trace Log**: Lightweight records of state changes between snapshots
//! 3. **Replay**: Deterministic re-execution from snapshot to reach any state

#![cfg_attr(not(test), no_std)]

extern crate alloc;

// Modules to be implemented
// pub mod timeline;
// pub mod snapshot;
// pub mod trace;
// pub mod breakpoint;
// pub mod gdb;
