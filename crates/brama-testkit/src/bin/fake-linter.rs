// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match brama_testkit::linter::run(&args) {
        Ok(code) => ExitCode::from(code),
        Err(reason) => {
            eprintln!("fake-linter: {reason}");
            ExitCode::from(2)
        }
    }
}
