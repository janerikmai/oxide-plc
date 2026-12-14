// The PLC constructor deliberately has no generated Default.
#[allow(clippy::new_without_default)]
pub mod logic;

#[cfg(test)]
mod tests {
    use super::logic;
    use oxideplc::{Lifecycle, LifecycleEvent};
    #[test]
    fn instances_are_owned_and_lifecycle_is_explicit() {
        let mut a = logic::FIRST;
        let mut b = logic::SECOND;
        assert!(a.update(true, true));
        assert!(!b.update(false, true));
        a.apply_lifecycle(LifecycleEvent::Reinitialize);
        assert!(!a.update(false, false));
    }
}
