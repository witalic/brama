// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Paths as the files of the gate write them: from the repository root, with `/`.

use std::path::Path;

/// Turns the paths that tools report into paths from the repository root.
#[derive(Debug, Clone)]
pub struct Roots {
    /// The forms of the root that a tool may print: as the gate was started, and with
    /// links and short Windows names resolved. Split into segments.
    roots: Vec<Vec<String>>,
    windows: bool,
}

impl Roots {
    #[must_use]
    pub fn new(root: &Path) -> Self {
        let mut forms = vec![root.to_string_lossy().into_owned()];
        if let Ok(real) = root.canonicalize() {
            forms.push(real.to_string_lossy().into_owned());
        }
        Self::from_text(&forms, cfg!(windows))
    }

    fn from_text<S: AsRef<str>>(roots: &[S], windows: bool) -> Self {
        let split = |root: &S| {
            slashes(root.as_ref(), windows)
                .split('/')
                .filter(|s| !s.is_empty())
                .map(Into::into)
                .collect()
        };
        Self {
            roots: roots.iter().map(split).collect(),
            windows,
        }
    }

    /// `path` is an absolute path or a path from the root.
    ///
    /// # Errors
    ///
    /// The path does not name a file inside the repository.
    pub fn relative(&self, path: &str) -> Result<String, String> {
        let outside = || format!("the path is outside the repository: {path}");
        let plain = slashes(path, self.windows);
        let absolute = plain.starts_with('/') || (self.windows && has_drive(&plain));
        let mut parts: Vec<&str> = Vec::new();
        for part in plain.split('/') {
            match part {
                "" | "." => {}
                ".." => {
                    parts.pop().ok_or_else(outside)?;
                }
                _ => parts.push(part),
            }
        }
        if absolute {
            let root = self
                .roots
                .iter()
                .find(|root| {
                    root.len() < parts.len()
                        && root.iter().zip(&parts).all(|(a, b)| self.same(a, b))
                })
                .ok_or_else(outside)?;
            parts.drain(..root.len());
        }
        if parts.is_empty() {
            return Err(format!("the path does not name a file: {path}"));
        }
        Ok(parts.join("/"))
    }

    /// `uri` is what SARIF has in `artifactLocation.uri`: `file:///…` or relative.
    ///
    /// # Errors
    ///
    /// The address does not name a file inside the repository.
    pub fn relative_uri(&self, uri: &str) -> Result<String, String> {
        let outside = || format!("the path is outside the repository: {uri}");
        let Some((scheme, rest)) = split_scheme(uri) else {
            return self.relative(&decode(uri)?);
        };
        if !scheme.eq_ignore_ascii_case("file") {
            return Err(outside());
        }
        let (host, path) = match rest.strip_prefix("//") {
            Some(rest) => rest.split_at(rest.find('/').unwrap_or(rest.len())),
            None => ("", rest),
        };
        let path = decode(path)?;
        if !host.is_empty() && !host.eq_ignore_ascii_case("localhost") {
            // `file://server/share/…` is a Windows network path.
            return if self.windows {
                self.relative(&format!("//{host}{path}"))
            } else {
                Err(outside())
            };
        }
        match path.strip_prefix('/') {
            Some(with_drive) if self.windows && has_drive(with_drive) => self.relative(with_drive),
            Some(_) => self.relative(&path),
            None => Err(outside()),
        }
        .map_err(|_| outside())
    }

    /// Windows does not tell apart the case of letters in the path to the root.
    fn same(&self, a: &str, b: &str) -> bool {
        a == b || (self.windows && a.to_lowercase() == b.to_lowercase())
    }
}

/// Windows tools print `\`, and the system may add `\\?\` to an absolute path.
fn slashes(path: &str, windows: bool) -> String {
    if !windows {
        return path.into();
    }
    let path = path.replace('\\', "/");
    if let Some(share) = path.strip_prefix("//?/UNC/") {
        return format!("//{share}");
    }
    match path.strip_prefix("//?/") {
        Some(rest) => rest.into(),
        None => path,
    }
}

/// Whether a SARIF address stands on its own, without a base.
pub(crate) fn is_absolute(uri: &str) -> bool {
    uri.starts_with('/') || uri.starts_with('\\') || has_drive(uri) || split_scheme(uri).is_some()
}

/// `C:` is a drive, not a scheme, so a scheme has at least two characters.
fn split_scheme(uri: &str) -> Option<(&str, &str)> {
    let (scheme, rest) = uri.split_once(':')?;
    let valid = scheme.len() > 1
        && scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    valid.then_some((scheme, rest))
}

/// Percent-decoding. A `%` without two digits after it stays as it is: not every tool
/// encodes what it prints.
fn decode(text: &str) -> Result<String, String> {
    let bytes = text.as_bytes();
    let digit = |at: usize| bytes.get(at).and_then(|b| char::from(*b).to_digit(16));
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] == b'%'
            && let (Some(high), Some(low)) = (digit(at + 1), digit(at + 2))
        {
            out.extend(u8::try_from(high * 16 + low));
            at += 3;
        } else {
            out.push(bytes[at]);
            at += 1;
        }
    }
    String::from_utf8(out).map_err(|_| format!("the path is not valid UTF-8: {text}"))
}

/// Checks a path written by hand in `brama.toml`.
///
/// # Errors
///
/// Says why the path is not a plain path from the repository root.
pub fn check_declared(path: &str) -> Result<(), String> {
    if path.is_empty() {
        return Err("the path is empty".into());
    }
    if path.contains('\\') {
        return Err(format!("`{path}`: use `/` between folders"));
    }
    if path.starts_with('/') || has_drive(path) {
        return Err(format!(
            "`{path}`: the path must start at the repository root"
        ));
    }
    if path
        .split('/')
        .any(|s| s.is_empty() || s == "." || s == "..")
    {
        return Err(format!(
            "`{path}`: empty, `.` and `..` segments are not allowed"
        ));
    }
    Ok(())
}

/// `C:` at the start of a path.
fn has_drive(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

#[cfg(test)]
mod tests {
    use super::*;

    fn windows() -> Roots {
        Roots::from_text(
            &[r"C:\Users\RUNNER~1\my repo", r"\\?\C:\Users\runner\my repo"],
            true,
        )
    }

    fn unix() -> Roots {
        Roots::from_text(&["/tmp/my repo", "/private/tmp/my repo"], false)
    }

    #[test]
    fn three_forms_of_a_path_in_sarif() {
        for (uri, roots) in [
            ("file:///C:/Users/runner/my%20repo/src/a.py", windows()),
            ("file:///c%3A/users/RUNNER/my%20repo/src/a.py", windows()),
            ("file:///C:/Users/RUNNER~1/my%20repo/src/a.py", windows()),
            ("file:///tmp/my%20repo/src/a.py", unix()),
            ("file://localhost/private/tmp/my%20repo/src/a.py", unix()),
            ("src/a.py", unix()),
            ("./src/a.py", unix()),
            ("src/a.py", windows()),
            (r"src\a.py", windows()),
        ] {
            assert_eq!(roots.relative_uri(uri).as_deref(), Ok("src/a.py"), "{uri}");
        }
        assert_eq!(
            unix()
                .relative_uri("file:///tmp/my%20repo/%D1%97%23.py")
                .as_deref(),
            Ok("ї#.py")
        );
        assert_eq!(unix().relative_uri("100%.py").as_deref(), Ok("100%.py"));
    }

    #[test]
    fn outside_the_repository() {
        for uri in [
            "file:///tmp/other/a.py",
            "file:///tmp/my%20repository/a.py",
            "file:///tmp/my%20repo/../a.py",
            "file:///tmp/my%20repo",
            "file://server/tmp/my%20repo/a.py",
            "https://example.com/a.py",
            "../a.py",
            "a/../../b.py",
            ".",
            "",
        ] {
            assert!(unix().relative_uri(uri).is_err(), "{uri}");
        }
        assert!(
            windows()
                .relative_uri("file:///D:/Users/runner/my%20repo/a.py")
                .is_err()
        );
        // Letter case matters outside Windows.
        assert!(unix().relative("/TMP/my repo/a.py").is_err());
    }

    #[test]
    fn plain_paths() {
        assert_eq!(
            windows().relative(r"crates\a\src\lib.rs").as_deref(),
            Ok("crates/a/src/lib.rs")
        );
        assert_eq!(
            windows()
                .relative(r"C:\Users\runner\my repo\a.rs")
                .as_deref(),
            Ok("a.rs")
        );
        assert_eq!(
            unix().relative("/tmp/my repo/a/./b.rs").as_deref(),
            Ok("a/b.rs")
        );
        assert_eq!(unix().relative(r"a\b.rs").as_deref(), Ok(r"a\b.rs"));
        let share = Roots::from_text(&[r"\\server\share\repo"], true);
        assert_eq!(
            share
                .relative_uri("file://server/share/repo/a.py")
                .as_deref(),
            Ok("a.py")
        );
    }

    #[test]
    fn declared_paths() {
        for good in ["a", "a/b.txt", ".hidden/x", "with space/y"] {
            assert_eq!(check_declared(good), Ok(()), "{good}");
        }
        for bad in ["", "/a", "a//b", "./a", "a/../b", "a\\b", "C:/a", "a/"] {
            assert!(check_declared(bad).is_err(), "{bad}");
        }
    }
}
