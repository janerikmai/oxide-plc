pub mod logic;

#[cfg(test)]
mod tests {
    use super::logic;
    #[test]
    fn gate_requires_both_inputs() {
        assert!(logic::gate(true, true));
        assert!(!logic::gate(false, true));
        assert!(!logic::gate(true, false));
    }
}
