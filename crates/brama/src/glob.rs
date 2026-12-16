// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! File patterns with one meaning on every platform (section 3, decision E26).
//!
//! A pattern is a path from the repository root. `*` and `?` stay inside one folder, a
//! whole segment `**` means zero or more folders, a leading dot is an ordinary character
//! and letter case matters everywhere.

use std::fmt;

use crate::paths;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pattern {
    text: String,
    segments: Vec<Segment>,
}

impl fmt::Display for Pattern {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Segment {
    AnyFolders,
    Name(Vec<char>),
}

impl Pattern {
    /// # Errors
    ///
    /// Says why the text is not a valid pattern.
    pub fn parse(text: &str) -> Result<Self, String> {
        paths::check_declared(text)?;
        // These mean something in other pattern languages. Taking them literally would
        // silently match nothing.
        if let Some(c) = text
            .chars()
            .find(|c| matches!(c, '[' | ']' | '{' | '}' | '!'))
        {
            return Err(format!(
                "`{text}`: `{c}` is not supported, only `*`, `?` and `**` are"
            ));
        }
        let mut segments = Vec::new();
        for part in text.split('/') {
            if part == "**" {
                segments.push(Segment::AnyFolders);
            } else if part.contains("**") {
                return Err(format!("`{text}`: `**` must be a whole segment"));
            } else {
                segments.push(Segment::Name(part.chars().collect()));
            }
        }
        if segments.last() == Some(&Segment::AnyFolders) {
            return Err(format!(
                "`{text}`: a pattern names files, so end it with `/**/*`"
            ));
        }
        Ok(Self {
            text: text.into(),
            segments,
        })
    }

    /// `path` is a path from the repository root with `/` between folders.
    #[must_use]
    pub fn matches(&self, path: &str) -> bool {
        let parts: Vec<Vec<char>> = path.split('/').map(|s| s.chars().collect()).collect();
        match_segments(&self.segments, &parts)
    }
}

fn match_segments(pattern: &[Segment], path: &[Vec<char>]) -> bool {
    match pattern.split_first() {
        None => path.is_empty(),
        Some((Segment::AnyFolders, rest)) => {
            (0..=path.len()).any(|skipped| match_segments(rest, &path[skipped..]))
        }
        Some((Segment::Name(name), rest)) => path
            .split_first()
            .is_some_and(|(first, tail)| match_name(name, first) && match_segments(rest, tail)),
    }
}

/// Matches one segment. Remembers the last `*` and returns to it, so the time stays
/// proportional to the product of the two lengths.
fn match_name(pattern: &[char], name: &[char]) -> bool {
    let (mut p, mut n) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    while n < name.len() {
        if p < pattern.len() && pattern[p] == '*' {
            star = Some((p, n));
            p += 1;
        } else if p < pattern.len() && (pattern[p] == '?' || pattern[p] == name[n]) {
            p += 1;
            n += 1;
        } else if let Some((star_p, star_n)) = star {
            star = Some((star_p, star_n + 1));
            p = star_p + 1;
            n = star_n + 1;
        } else {
            return false;
        }
    }
    pattern[p..].iter().all(|c| *c == '*')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn matches(pattern: &str, path: &str) -> bool {
        Pattern::parse(pattern).unwrap().matches(path)
    }

    #[test]
    fn any_folders_means_zero_or_more() {
        assert!(matches("**/*.rs", "lib.rs"));
        assert!(matches("**/*.rs", "src/lib.rs"));
        assert!(matches("**/*.rs", "a/b/c/lib.rs"));
        assert!(matches("src/**/mod.rs", "src/mod.rs"));
        assert!(matches("src/**/mod.rs", "src/a/b/mod.rs"));
        assert!(!matches("src/**/mod.rs", "other/mod.rs"));
    }

    #[test]
    fn case_matters_on_every_platform() {
        assert!(!matches("**/*.rs", "src/LIB.RS"));
        assert!(!matches("src/*.rs", "SRC/lib.rs"));
    }

    #[test]
    fn star_and_question_mark_stay_inside_a_folder() {
        assert!(!matches("*.rs", "src/lib.rs"));
        assert!(!matches("src?lib.rs", "src/lib.rs"));
        assert!(matches("src/*", "src/lib.rs"));
        assert!(!matches("src/*", "src/a/lib.rs"));
        assert!(matches("a?c*e", "abcde"));
        assert!(matches("a*b*c", "a-b-b-c"));
        assert!(!matches("a*b*c", "a-c"));
    }

    #[test]
    fn leading_dot_is_an_ordinary_character() {
        assert!(matches("*", ".hidden"));
        assert!(matches("**/*.toml", ".config/x.toml"));
    }

    #[test]
    fn invalid_patterns() {
        for bad in [
            "", "/a", "a//b", "a**b", "**.rs", "src/**", "a\\b", "../a", "[ab].rs", "{a,b}", "!a",
        ] {
            assert!(Pattern::parse(bad).is_err(), "{bad}");
        }
    }
}
