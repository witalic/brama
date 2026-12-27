// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Test support for brama. Nothing here goes into the `brama` binary.

mod folder;
pub mod gate;
pub mod linter;
mod repo;
pub mod tools;

pub use folder::{TempFolder, link_folder, snapshot};
pub use repo::{Output, Started, TestRepo, fake_linter};
