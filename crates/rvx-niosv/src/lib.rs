//! # rvx-niosv
//!
//! Intel NIOS-V softcore configuration and peripheral models.
//!
//! This crate provides:
//!
//! - Pre-configured memory maps for NIOS-V/m, NIOS-V/c, NIOS-V/g variants
//! - Models for Altera/Intel Avalon peripherals (JTAG UART, Timer, PIO)
//! - TOML configuration file parsing
//! - ELF binary loading

#![deny(unsafe_code)]
#![cfg_attr(all(not(debug_assertions), not(test)), deny(clippy::all))]
#![cfg_attr(all(not(debug_assertions), not(test)), deny(clippy::pedantic))]
#![cfg_attr(all(not(debug_assertions), not(test)), deny(missing_docs))]
// Allow some pedantic lints that are too strict for this project
#![allow(clippy::module_name_repetitions)]
#![allow(clippy::must_use_candidate)]
#![allow(clippy::missing_errors_doc)]
#![allow(clippy::missing_panics_doc)]
#![allow(dead_code)]

// Modules to be implemented
// pub mod config;
// pub mod avalon;
// pub mod simulator;
