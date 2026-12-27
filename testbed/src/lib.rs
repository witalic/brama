/// Whether there is nothing to do.
#[allow(clippy::len_zero)]
pub fn is_done(tasks: &[&str]) -> bool {
    tasks.len() == 0
}

pub fn first<'a>(tasks: &[&'a str]) -> Option<&'a str> {
    tasks.first().copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_list_is_done() {
        assert!(is_done(&[]));
        assert!(!is_done(&["one"]));
    }

    #[test]
    fn first_task() {
        assert_eq!(first(&["one", "two"]), Some("one"));
        assert_eq!(first(&[]), None);
    }
}
