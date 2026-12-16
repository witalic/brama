// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Brama, stage 1: runs the checks a project declares and gives one verdict.
//!
//! Modules that decide (`config`, `table`, `examples`, `glob`, `paths`, `finding`, `sarif`,
//! `cargo`, `report`) work on text and values only. Modules that touch the system (`repo`,
//! `process`, `runner`, `markers`, `tree`, `corpus`, `check`, `accept`, `init`, `cli`) call
//! them.

pub mod accept;
pub mod cargo;
pub mod check;
pub mod cli;
pub mod config;
pub mod corpus;
pub mod examples;
pub mod finding;
pub mod glob;
pub mod init;
pub mod markers;
pub mod paths;
pub mod process;
pub mod repo;
pub mod report;
pub mod runner;
pub mod sarif;
pub mod table;
pub mod tree;
