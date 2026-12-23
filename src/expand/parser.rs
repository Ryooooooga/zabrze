pub fn find_last_command_index(line: &str) -> usize {
    line.rfind([';', '&', '|', '(', '`', '\n'])
        .map(|i| i + 1)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_find_last_command_index() {
        assert_eq!(find_last_command_index("git commit"), 0);
        assert_eq!(find_last_command_index("echo hello; git commit"), 11);
        assert_eq!(find_last_command_index("echo hello && git commit"), 13);
        assert_eq!(find_last_command_index("seq 10 | tail -3 | cat"), 18);
    }
}
