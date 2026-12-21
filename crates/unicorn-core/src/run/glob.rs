//! Globs simples (`*`, `?`, `[abc]`) a regex, como los usan `find -name`, `--include` y
//! `Get-ChildItem -Filter`.
use regex::{Regex, RegexBuilder};

/// `cross_slash`: `*` también cruza `/` (`find -path`); si no, solo dentro de un nombre.
pub fn to_regex(glob: &str, cross_slash: bool, ignore_case: bool) -> Option<Regex> {
    let mut re = String::from("^");
    let mut chars = glob.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '*' => {
                if chars.peek() == Some(&'*') {
                    chars.next();
                    re.push_str(".*");
                } else if cross_slash {
                    re.push_str(".*");
                } else {
                    re.push_str("[^/]*");
                }
            }
            '?' => re.push_str(if cross_slash { "." } else { "[^/]" }),
            '[' => {
                let mut class = String::from("[");
                if chars.peek() == Some(&'!') {
                    chars.next();
                    class.push('^');
                }
                let mut closed = false;
                for c in chars.by_ref() {
                    if c == ']' {
                        closed = true;
                        break;
                    }
                    if c == '\\' || c == '^' {
                        class.push('\\');
                    }
                    class.push(c);
                }
                if closed {
                    re.push_str(&class);
                    re.push(']');
                } else {
                    re.push_str(r"\[");
                }
            }
            c => re.push_str(&regex::escape(&c.to_string())),
        }
    }
    re.push('$');
    RegexBuilder::new(&re)
        .case_insensitive(ignore_case)
        .build()
        .ok()
}

/// Tiene comodines.
pub fn is_glob(s: &str) -> bool {
    s.contains(['*', '?', '['])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_paths() {
        let name = to_regex("*.rs", false, false).unwrap();
        assert!(name.is_match("a.rs") && !name.is_match("a/b.rs"));
        let path = to_regex("./src/*", true, false).unwrap();
        assert!(path.is_match("./src/a/b.rs"));
        let ci = to_regex("README*", false, true).unwrap();
        assert!(ci.is_match("readme.md"));
        assert!(to_regex("[ab]x", false, false).unwrap().is_match("bx"));
    }
}
