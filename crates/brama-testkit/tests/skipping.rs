// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! A test that is always skipped. CI runs it to see that its search for skipped tests works:
//! with one thread the word stands in the middle of a line.

use brama_testkit::tools::skip;

#[test]
#[ignore = "CI runs it by name"]
fn a_skipped_test() {
    skip("a_skipped_test", "to check the search for skipped tests");
}
