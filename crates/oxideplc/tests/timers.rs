use oxide_compiler::{
    Target, analyze, check, compile,
    ir::TimerKind,
    lifecycle::LifecycleEvent as IrEvent,
    timers::{TimerError as IrError, TimerMachine},
};
use oxideplc::{
    LifecycleEvent, Timer,
    cyclic::{CyclicLogic, ProcessImage, Scalar, ScalarType, ScanError, Task, TaskRunner},
    timers::{TimerError, TimerOutput},
};
use std::{cell::Cell, rc::Rc};
#[path = "../../../examples/timers/basic.rs"]
mod native;
const SOURCE: &str = include_str!("../../../examples/timers/basic.rs");
fn native_timer(kind: TimerKind, preset: u32) -> Timer {
    match kind {
        TimerKind::Ton => Timer::ton(preset),
        TimerKind::Tof => Timer::tof(preset),
        TimerKind::Tp => Timer::tp(preset),
    }
}
fn event(event: LifecycleEvent) -> IrEvent {
    match event {
        LifecycleEvent::ColdStart => IrEvent::ColdStart,
        LifecycleEvent::WarmRestart => IrEvent::WarmRestart,
        LifecycleEvent::Reinitialize => IrEvent::Reinitialize,
    }
}
fn sample(n: &mut Timer, i: &mut TimerMachine, input: bool, now: u64) -> TimerOutput {
    let n = n.step(input, now).unwrap();
    let i = i.step(input, now).unwrap();
    assert_eq!((n.q, n.et_ms), (i.q, i.et_ms));
    n
}
#[test]
fn reviewed_reference_traces_match_native_ir_and_snapshot() {
    let module = analyze(SOURCE).unwrap();
    assert_eq!(module.timers.len(), 3);
    let traces: &[&[(u64, bool, bool, u32)]] = &[
        &[
            (0, false, false, 0),
            (10, true, false, 0),
            (14, true, false, 4),
            (15, true, true, 5),
            (20, false, false, 0),
            (20, true, false, 0),
            (25, true, true, 5),
        ],
        &[
            (0, false, false, 0),
            (1, true, true, 0),
            (2, false, true, 0),
            (6, false, true, 4),
            (7, false, false, 5),
            (8, true, true, 0),
            (9, false, true, 0),
            (10, true, true, 0),
            (11, false, true, 0),
            (16, false, false, 5),
        ],
        &[
            (0, false, false, 0),
            (1, true, true, 0),
            (2, false, true, 1),
            (3, true, true, 2),
            (6, true, false, 5),
            (7, true, false, 5),
            (8, false, false, 0),
            (9, true, true, 0),
            (10, false, true, 1),
            (14, true, true, 0),
            (19, false, false, 0),
            (20, true, true, 0),
        ],
    ];
    let mut snapshot = String::new();
    for ((definition, mut n), trace) in module
        .timers
        .iter()
        .zip([native::ON_DELAY, native::OFF_DELAY, native::PULSE])
        .zip(traces)
    {
        let mut i = TimerMachine::new(definition).unwrap();
        n.startup(LifecycleEvent::ColdStart).unwrap();
        i.startup(IrEvent::ColdStart);
        assert_eq!(n.preset_ms(), definition.preset_ms);
        snapshot += &format!(
            "{} {:?} PT={}ms\n",
            definition.name, definition.kind, definition.preset_ms
        );
        for &(now, input, q, et) in *trace {
            let out = sample(&mut n, &mut i, input, now);
            assert_eq!(out, TimerOutput { q, et_ms: et });
            snapshot += &format!("t={now} IN={input} Q={} ET={}\n", out.q, out.et_ms);
        }
    }
    assert_eq!(
        snapshot,
        include_str!("../../../docs/snapshots/timer-traces.txt").replace("\r\n", "\n")
    );
    assert_eq!(
        format!("{:?}", module.timers),
        format!("{:?}", analyze(SOURCE).unwrap().timers)
    );
}
#[test]
fn exhaustive_edges_and_irregular_samples_match_independent_machines() {
    let module = analyze(SOURCE).unwrap();
    for definition in &module.timers {
        for preset in [1, 5, 2_147_483_647] {
            for bits in 0..256 {
                let mut d = definition.clone();
                d.preset_ms = preset;
                let mut n = native_timer(d.kind, preset);
                let mut i = TimerMachine::new(&d).unwrap();
                n.startup(LifecycleEvent::ColdStart).unwrap();
                i.startup(IrEvent::ColdStart);
                for (index, now) in [0, 0, 1, 2, 4, 5, 6, 9].into_iter().enumerate() {
                    sample(&mut n, &mut i, bits & (1 << index) != 0, now);
                }
            }
        }
    }
}
#[test]
fn time_regression_is_atomic_and_u64_boundaries_never_wrap() {
    let module = analyze(SOURCE).unwrap();
    for d in &module.timers {
        let mut n = native_timer(d.kind, 5);
        let mut i = TimerMachine::new(d).unwrap();
        n.startup(LifecycleEvent::ColdStart).unwrap();
        i.startup(IrEvent::ColdStart);
        sample(&mut n, &mut i, false, 10);
        sample(&mut n, &mut i, true, 11);
        let (nb, ib) = (n.clone(), i.clone());
        assert_eq!(n.step(false, 10), Err(TimerError::TimeWentBackwards));
        assert_eq!(i.step(false, 10), Err(IrError::TimeWentBackwards));
        assert_eq!(n, nb);
        assert_eq!(i, ib);
        sample(&mut n, &mut i, true, 11);
        sample(&mut n, &mut i, false, 12);
        n.startup(LifecycleEvent::Reinitialize).unwrap();
        i.startup(IrEvent::Reinitialize);
        sample(&mut n, &mut i, false, u64::MAX - 6);
        sample(&mut n, &mut i, true, u64::MAX - 5);
        sample(&mut n, &mut i, false, u64::MAX - 4);
        sample(&mut n, &mut i, true, u64::MAX);
        let (nb, ib) = (n.clone(), i.clone());
        assert_eq!(n.step(true, 0), Err(TimerError::TimeWentBackwards));
        assert_eq!(i.step(true, 0), Err(IrError::TimeWentBackwards));
        assert_eq!(n, nb);
        assert_eq!(i, ib);
    }
}
#[test]
fn every_startup_event_resets_progress_edges_epoch_and_isolates_instances() {
    let module = analyze(SOURCE).unwrap();
    for d in &module.timers {
        for e in [
            LifecycleEvent::ColdStart,
            LifecycleEvent::WarmRestart,
            LifecycleEvent::Reinitialize,
        ] {
            let mut a = native_timer(d.kind, 5);
            let mut b = native_timer(d.kind, 5);
            let mut ia = TimerMachine::new(d).unwrap();
            let mut ib = TimerMachine::new(d).unwrap();
            for n in [&mut a, &mut b] {
                n.startup(LifecycleEvent::ColdStart).unwrap();
            }
            for i in [&mut ia, &mut ib] {
                i.startup(IrEvent::ColdStart);
            }
            sample(&mut a, &mut ia, true, 100);
            sample(&mut b, &mut ib, true, 100);
            sample(&mut a, &mut ia, d.kind != TimerKind::Tof, 102);
            sample(&mut b, &mut ib, d.kind != TimerKind::Tof, 102);
            let (b_before, ib_before) = (b.clone(), ib.clone());
            a.startup(e).unwrap();
            ia.startup(event(e));
            assert_eq!(b, b_before);
            assert_eq!(ib, ib_before);
            assert_eq!(
                sample(&mut a, &mut ia, false, 0),
                TimerOutput { q: false, et_ms: 0 }
            );
            let first = sample(&mut a, &mut ia, true, 1);
            assert_eq!(first.et_ms, 0);
            assert_eq!(first.q, d.kind != TimerKind::Ton);
            sample(&mut b, &mut ib, true, 105);
        }
    }
}
#[test]
fn positive_presets_are_bounded_and_unstarted_instances_return_no_output() {
    let module = analyze(SOURCE).unwrap();
    for d in &module.timers {
        let mut n = native_timer(d.kind, 5);
        let mut i = TimerMachine::new(d).unwrap();
        assert_eq!(n.step(true, 0), Err(TimerError::NotStarted));
        assert_eq!(i.step(true, 0), Err(IrError::NotStarted));
        for preset in [0, 2_147_483_648, u32::MAX] {
            let mut n = native_timer(d.kind, preset);
            let before = n.clone();
            assert_eq!(
                n.startup(LifecycleEvent::ColdStart),
                Err(TimerError::InvalidPreset)
            );
            assert_eq!(n, before);
            let mut bad = d.clone();
            bad.preset_ms = preset;
            assert_eq!(TimerMachine::new(&bad), Err(IrError::InvalidPreset));
        }
        let mut max = d.clone();
        max.preset_ms = 2_147_483_647;
        let mut n = native_timer(d.kind, max.preset_ms);
        let mut i = TimerMachine::new(&max).unwrap();
        n.startup(LifecycleEvent::ColdStart).unwrap();
        i.startup(IrEvent::ColdStart);
        sample(&mut n, &mut i, true, 0);
        sample(&mut n, &mut i, false, 1);
        sample(&mut n, &mut i, false, u64::MAX);
    }
}
#[test]
fn source_rejects_bad_variants_ranges_retention_and_target_guarantees() {
    for target in [Target::S7_1200, Target::S7_1500] {
        assert_eq!(check(SOURCE, target).unwrap_err().code, "OXIDE-E0018");
        assert!(compile(SOURCE, target).is_err());
    }
    assert!(
        analyze(
            &SOURCE
                .replace("use oxideplc as plc;", "")
                .replace("plc::", "oxideplc::")
        )
        .is_ok()
    );
    for preset in [1, 2_147_483_647] {
        assert!(analyze(&SOURCE.replace("(5)", &format!("({preset}u32)"))).is_ok());
    }
    for from_to in [
        ("(5)", "(0)"),
        ("(5)", "(-1)"),
        ("(5)", "(2147483648)"),
        ("(5)", "(2+3)"),
        ("(5)", "(5i16)"),
        ("(5)", "(5,true)"),
        ("Timer::ton", "Timer::tonr"),
        ("#[plc::timer]", "#[plc::timer(retain)]"),
        ("#[plc::timer]", "#[plc::timer]\n#[plc::retain]"),
        ("plc::Timer", "plc::r#Timer"),
        ("Timer::ton", "Timer::r#ton"),
        ("OFF_DELAY", "on_delay"),
    ] {
        let source = SOURCE.replace(from_to.0, from_to.1);
        assert_ne!(source, SOURCE);
        assert!(analyze(&source).unwrap_err().location.line > 0);
    }
    for count in [16, 17] {
        let source = (0..count)
            .map(|i| {
                format!("#[oxideplc::timer] const T{i}:oxideplc::Timer=oxideplc::Timer::ton(1);\n")
            })
            .collect::<String>();
        if count == 16 {
            assert_eq!(analyze(&source).unwrap().timers.len(), 16);
        } else {
            assert_eq!(analyze(&source).unwrap_err().code, "OXIDE-E0010");
        }
    }
}
#[test]
fn cyclic_timer_uses_only_explicit_time_and_faults_without_publication() {
    enum Engine {
        Native(Timer),
        Ir(TimerMachine),
    }
    struct Clocked {
        engine: Engine,
        time: Rc<Cell<u64>>,
    }
    impl CyclicLogic for Clocked {
        fn instance(&self) -> &str {
            "HOST_TIMER"
        }
        fn input_types(&self) -> &[ScalarType] {
            &[ScalarType::Bool]
        }
        fn output_type(&self) -> ScalarType {
            ScalarType::Bool
        }
        fn startup(&mut self, e: LifecycleEvent) -> Result<(), ScanError> {
            match &mut self.engine {
                Engine::Native(n) => n.startup(e).map_err(|_| ScanError::LogicFailed),
                Engine::Ir(i) => {
                    i.startup(event(e));
                    Ok(())
                }
            }
        }
        fn cycle(&mut self, inputs: &[Scalar]) -> Result<Scalar, ScanError> {
            let [Scalar::Bool(input)] = inputs else {
                return Err(ScanError::InvalidInput);
            };
            let q = match &mut self.engine {
                Engine::Native(n) => n
                    .step(*input, self.time.get())
                    .map(|o| o.q)
                    .map_err(|_| ScanError::LogicFailed)?,
                Engine::Ir(i) => i
                    .step(*input, self.time.get())
                    .map(|o| o.q)
                    .map_err(|_| ScanError::LogicFailed)?,
            };
            Ok(Scalar::Bool(q))
        }
    }
    let module = analyze(SOURCE).unwrap();
    let definition = &module.timers[0];
    for period in [1, 60000] {
        let time = Rc::new(Cell::new(0));
        let config = Task::new(period, "HOST_TIMER", &["In"], "Out");
        let mut n = TaskRunner::new(
            config,
            Clocked {
                engine: Engine::Native(native::ON_DELAY),
                time: time.clone(),
            },
        )
        .unwrap();
        let mut i = TaskRunner::new(
            config,
            Clocked {
                engine: Engine::Ir(TimerMachine::new(definition).unwrap()),
                time: time.clone(),
            },
        )
        .unwrap();
        let (mut ni, mut ii) = (ProcessImage::default(), ProcessImage::default());
        n.startup(LifecycleEvent::ColdStart, &mut ni).unwrap();
        i.startup(LifecycleEvent::ColdStart, &mut ii).unwrap();
        for (now, q) in [(0, false), (4, false), (5, true), (5000, true)] {
            time.set(now);
            ni.set_input("In", Scalar::Bool(true)).unwrap();
            ii.set_input("In", Scalar::Bool(true)).unwrap();
            assert_eq!(n.scan(&mut ni), Ok(Scalar::Bool(q)));
            assert_eq!(i.scan(&mut ii), Ok(Scalar::Bool(q)));
            assert_eq!(ni.published(), ii.published());
        }
        time.set(4999);
        assert_eq!(n.scan(&mut ni), Err(ScanError::LogicFailed));
        assert_eq!(i.scan(&mut ii), Err(ScanError::LogicFailed));
        assert_eq!(ni.published(), None);
        assert_eq!(ii.published(), None);
        assert_eq!(n.scan(&mut ni), Err(ScanError::NotStarted));
    }
}
