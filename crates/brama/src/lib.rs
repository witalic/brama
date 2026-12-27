// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Brama, stage 1: runs the checks a project declares and gives one verdict.
//!
//! Modules that decide (`config`, `table`, `examples`, `changes`, `glob`, `paths`, `finding`,
//! `sarif`, `cargo`, `report`) work on text and values only. Modules that touch the system
//! (`repo`, `history`, `process`, `runner`, `markers`, `tree`, `lock`, `corpus`, `check`,
//! `accept`, `status`, `diff`, `init`, `cli`) call them.

pub mod accept;
pub mod cargo;
pub mod changes;
pub mod check;
pub mod cli;
pub mod config;
pub mod corpus;
pub mod diff;
pub mod examples;
pub mod finding;
pub mod glob;
pub mod history;
pub mod init;
pub mod lock;
pub mod markers;
pub mod paths;
pub mod process;
pub mod repo;
pub mod report;
pub mod runner;
pub mod sarif;
pub mod status;
pub mod table;
pub mod tree;
