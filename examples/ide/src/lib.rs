// Native wrapper only: the PLC constructor deliberately has no generated Default.
#[allow(clippy::new_without_default)]
pub mod logic;
use oxideplc::{Lifecycle, LifecycleEvent};

pub fn drive(enabled: bool) -> bool {
    let mut gate = logic::FIRST;
    gate.apply_lifecycle(LifecycleEvent::ColdStart);
    gate.update(enabled)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_instances_and_generated_lifecycle_remain_explicit() {
        let mut a = logic::FIRST;
        let mut b = logic::SECOND;
        assert!(a.update(true));
        assert!(!b.update(false));
        a.apply_lifecycle(LifecycleEvent::Reinitialize);
        assert!(!a.update(false));
        assert!(drive(true));
    }
}
