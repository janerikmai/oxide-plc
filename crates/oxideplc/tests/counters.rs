use oxide_compiler::{
    Target, analyze, check, compile,
    counters::{CounterError as IrError, CounterInputs as IrInputs, CounterMachine},
    ir::{CounterDeclaration, CounterKind},
    lifecycle::LifecycleEvent as IrEvent,
};
use oxideplc::{
    Counter, LifecycleEvent,
    counters::{CounterError, CounterInputs, CounterOutput},
    cyclic::{CyclicLogic, ProcessImage, Scalar, ScalarType, ScanError, Task, TaskRunner},
};
#[path = "../../../examples/counters/basic.rs"]
mod native;
const SOURCE: &str = include_str!("../../../examples/counters/basic.rs");
fn input(bits: u8) -> CounterInputs {
    CounterInputs {
        cu: bits & 1 != 0,
        cd: bits & 2 != 0,
        reset: bits & 4 != 0,
        load: bits & 8 != 0,
    }
}
fn ir_input(bits: u8) -> IrInputs {
    let n = input(bits);
    IrInputs {
        cu: n.cu,
        cd: n.cd,
        reset: n.reset,
        load: n.load,
    }
}
fn counter(kind: CounterKind, pv: i16) -> Counter {
    match kind {
        CounterKind::Ctu => Counter::ctu(pv),
        CounterKind::Ctd => Counter::ctd(pv),
        CounterKind::Ctud => Counter::ctud(pv),
    }
}
fn event(e: LifecycleEvent) -> IrEvent {
    match e {
        LifecycleEvent::ColdStart => IrEvent::ColdStart,
        LifecycleEvent::WarmRestart => IrEvent::WarmRestart,
        LifecycleEvent::Reinitialize => IrEvent::Reinitialize,
    }
}
fn sample(n: &mut Counter, i: &mut CounterMachine, bits: u8) -> CounterOutput {
    let n = n.step(input(bits)).unwrap();
    let i = i.step(ir_input(bits)).unwrap();
    assert_eq!((n.cv, n.qu, n.qd), (i.cv, i.qu, i.qd));
    n
}
fn pair(definition: &CounterDeclaration) -> (Counter, CounterMachine) {
    let mut n = counter(definition.kind, definition.preset);
    let mut i = CounterMachine::new(definition);
    n.startup(LifecycleEvent::ColdStart);
    i.startup(IrEvent::ColdStart);
    (n, i)
}
#[test]
fn reference_traces_cover_held_edges_reset_load_priority_and_cancellation() {
    let module = analyze(SOURCE).unwrap();
    assert_eq!(module.counters.len(), 3);
    let traces: &[&[(u8, i16)]] = &[
        &[
            (0, 0),
            (1, 1),
            (1, 1),
            (0, 1),
            (1, 2),
            (0, 2),
            (1, 3),
            (5, 0),
            (5, 0),
            (1, 0),
            (0, 0),
            (1, 1),
        ],
        &[
            (0, 0),
            (10, 2),
            (10, 2),
            (2, 2),
            (0, 2),
            (2, 1),
            (2, 1),
            (0, 1),
            (2, 0),
            (0, 0),
            (2, -1),
        ],
        &[
            (0, 0),
            (8, 2),
            (0, 2),
            (3, 2),
            (1, 2),
            (3, 1),
            (0, 1),
            (1, 2),
            (0, 2),
            (15, 0),
            (11, 2),
            (3, 2),
            (0, 2),
            (2, 1),
            (0, 1),
            (2, 0),
            (0, 0),
            (2, -1),
        ],
    ];
    let mut snapshot = String::new();
    for ((d, mut n), trace) in module
        .counters
        .iter()
        .zip([native::UP, native::DOWN, native::UP_DOWN])
        .zip(traces)
    {
        let mut i = CounterMachine::new(d);
        n.startup(LifecycleEvent::ColdStart);
        i.startup(IrEvent::ColdStart);
        assert_eq!(n.preset(), d.preset);
        snapshot += &format!("{} {:?} PV={}\n", d.name, d.kind, d.preset);
        for &(bits, cv) in *trace {
            let out = sample(&mut n, &mut i, bits);
            assert_eq!(
                out,
                CounterOutput {
                    cv,
                    qu: cv >= d.preset,
                    qd: cv <= 0
                }
            );
            let flags = input(bits);
            snapshot += &format!(
                "CU={} CD={} R={} LD={} CV={} QU={} QD={}\n",
                flags.cu, flags.cd, flags.reset, flags.load, out.cv, out.qu, out.qd
            );
        }
    }
    assert_eq!(
        snapshot,
        include_str!("../../../docs/snapshots/counter-traces.txt").replace("\r\n", "\n")
    );
    assert_eq!(
        format!("{:?}", module.counters),
        format!("{:?}", analyze(SOURCE).unwrap().counters)
    );
}
#[test]
fn exhaustive_control_sequences_match_independent_native_ir_models() {
    let module = analyze(SOURCE).unwrap();
    for original in &module.counters {
        let controls: &[u8] = match original.kind {
            CounterKind::Ctu => &[0, 1, 4, 5],
            CounterKind::Ctd => &[0, 2, 8, 10],
            CounterKind::Ctud => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
        };
        for pv in [i16::MIN, -1, 0, 1, i16::MAX] {
            let mut d = original.clone();
            d.preset = pv;
            for mut sequence in 0..controls.len().pow(4) {
                let (mut n, mut i) = pair(&d);
                for _ in 0..4 {
                    let bits = controls[sequence % controls.len()];
                    sequence /= controls.len();
                    sample(&mut n, &mut i, bits);
                }
            }
        }
    }
}
#[test]
fn signed_boundaries_saturate_without_wrapping_or_clamping_to_preset() {
    let module = analyze(SOURCE).unwrap();
    let mut d = module.counters[0].clone();
    d.preset = i16::MAX;
    let (mut n, mut i) = pair(&d);
    for count in 1..=32769 {
        sample(&mut n, &mut i, 0);
        let out = sample(&mut n, &mut i, 1);
        assert_eq!(i32::from(out.cv), count.min(32767));
    }
    for kind in [CounterKind::Ctd, CounterKind::Ctud] {
        d.kind = kind;
        d.preset = i16::MIN;
        let (mut n, mut i) = pair(&d);
        assert_eq!(sample(&mut n, &mut i, 8).cv, i16::MIN);
        assert_eq!(sample(&mut n, &mut i, 2).cv, i16::MIN);
        sample(&mut n, &mut i, 0);
        assert_eq!(sample(&mut n, &mut i, 2).cv, i16::MIN);
    }
    d.kind = CounterKind::Ctud;
    d.preset = i16::MAX;
    let (mut n, mut i) = pair(&d);
    sample(&mut n, &mut i, 8);
    assert_eq!(sample(&mut n, &mut i, 3).cv, i16::MAX);
    assert_eq!(sample(&mut n, &mut i, 1).cv, i16::MAX);
    assert_eq!(sample(&mut n, &mut i, 3).cv, i16::MAX - 1);
    d.preset = i16::MIN;
    let (mut n, mut i) = pair(&d);
    sample(&mut n, &mut i, 8);
    sample(&mut n, &mut i, 2);
    assert_eq!(sample(&mut n, &mut i, 3).cv, i16::MIN + 1);
}
#[test]
fn unsupported_controls_and_unstarted_calls_are_atomic() {
    let module = analyze(SOURCE).unwrap();
    for d in &module.counters {
        let mut n = counter(d.kind, d.preset);
        let mut i = CounterMachine::new(d);
        let (before_n, before_i) = (n.clone(), i.clone());
        assert_eq!(n.step(input(0)), Err(CounterError::NotStarted));
        assert_eq!(i.step(ir_input(0)), Err(IrError::NotStarted));
        assert_eq!((n.clone(), i.clone()), (before_n, before_i));
        n.startup(LifecycleEvent::ColdStart);
        i.startup(IrEvent::ColdStart);
        let invalid: &[u8] = match d.kind {
            CounterKind::Ctu => &[2, 3, 8, 9],
            CounterKind::Ctd => &[1, 3, 4, 12],
            CounterKind::Ctud => &[],
        };
        for &bits in invalid {
            let (before_n, before_i) = (n.clone(), i.clone());
            assert_eq!(n.step(input(bits)), Err(CounterError::UnsupportedControl));
            assert_eq!(i.step(ir_input(bits)), Err(IrError::UnsupportedControl));
            assert_eq!(n, before_n);
            assert_eq!(i, before_i);
        }
        let out = sample(
            &mut n,
            &mut i,
            if d.kind == CounterKind::Ctd { 2 } else { 1 },
        );
        assert_eq!(out.cv, if d.kind == CounterKind::Ctd { -1 } else { 1 });
    }
}
#[test]
fn startup_resets_count_and_edges_without_loading_pv_or_touching_other_instances() {
    let module = analyze(SOURCE).unwrap();
    for d in &module.counters {
        for e in [
            LifecycleEvent::ColdStart,
            LifecycleEvent::WarmRestart,
            LifecycleEvent::Reinitialize,
        ] {
            let (mut a, mut ia) = pair(d);
            let (mut b, mut ib) = pair(d);
            for bits in if d.kind == CounterKind::Ctu {
                [0, 1]
            } else if d.kind == CounterKind::Ctd {
                [8, 2]
            } else {
                [8, 1]
            } {
                sample(&mut a, &mut ia, bits);
                sample(&mut b, &mut ib, bits);
            }
            let (before_b, before_ib) = (b.clone(), ib.clone());
            a.startup(e);
            ia.startup(event(e));
            assert_eq!(b, before_b);
            assert_eq!(ib, before_ib);
            let first = sample(
                &mut a,
                &mut ia,
                if d.kind == CounterKind::Ctd { 2 } else { 1 },
            );
            assert_eq!(first.cv, if d.kind == CounterKind::Ctd { -1 } else { 1 });
            a.startup(e);
            ia.startup(event(e));
            assert_eq!(
                sample(&mut a, &mut ia, 0),
                CounterOutput {
                    cv: 0,
                    qu: 0 >= d.preset,
                    qd: true
                }
            );
        }
    }
}
#[test]
fn source_presets_modes_budgets_and_physical_gate_are_checked() {
    for target in [Target::S7_1200, Target::S7_1500] {
        assert_eq!(check(SOURCE, target).unwrap_err().code, "OXIDE-E0019");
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
    for pv in [i16::MIN, -1, 0, 1, i16::MAX] {
        let source = SOURCE.replace("(2)", &format!("({pv}i16)"));
        let module = analyze(&source).unwrap();
        assert!(module.counters.iter().all(|d| d.preset == pv));
    }
    for (from, to) in [
        ("(2)", "(32768)"),
        ("(2)", "(-32769)"),
        ("(2)", "(2u16)"),
        ("(2)", "(1+1)"),
        ("(2)", "(true)"),
        ("(2)", "(2,true)"),
        ("Counter::ctu", "Counter::hsc"),
        ("#[plc::counter]", "#[plc::counter(retain)]"),
        ("#[plc::counter]", "#[plc::counter]\n#[plc::retain]"),
        ("plc::Counter", "plc::r#Counter"),
        ("Counter::ctu", "Counter::r#ctu"),
        ("DOWN", "up"),
    ] {
        let source = SOURCE.replace(from, to);
        assert_ne!(source, SOURCE);
        assert!(analyze(&source).unwrap_err().location.line > 0);
    }
    for count in [16, 17] {
        let source=(0..count).map(|id|format!("#[oxideplc::counter] const C{id}:oxideplc::Counter=oxideplc::Counter::ctud(0);\n")).collect::<String>();
        if count == 16 {
            assert_eq!(analyze(&source).unwrap().counters.len(), 16);
        } else {
            assert_eq!(analyze(&source).unwrap_err().code, "OXIDE-E0010");
        }
    }
    let mixed = format!(
        "{SOURCE}\n{}",
        include_str!("../../../examples/timers/basic.rs").replace("use oxideplc as plc;", "")
    );
    let module = analyze(&mixed).unwrap();
    assert_eq!((module.counters.len(), module.timers.len()), (3, 3));
}
#[test]
fn cyclic_adapters_count_sampled_edges_and_withhold_output_on_bad_control() {
    enum Engine {
        Native(Counter),
        Ir(CounterMachine),
    }
    struct Logic(Engine);
    impl CyclicLogic for Logic {
        fn instance(&self) -> &str {
            "HOST_COUNTER"
        }
        fn input_types(&self) -> &[ScalarType] {
            &[ScalarType::Bool; 4]
        }
        fn output_type(&self) -> ScalarType {
            ScalarType::I16
        }
        fn startup(&mut self, e: LifecycleEvent) -> Result<(), ScanError> {
            match &mut self.0 {
                Engine::Native(n) => n.startup(e),
                Engine::Ir(i) => i.startup(event(e)),
            };
            Ok(())
        }
        fn cycle(&mut self, values: &[Scalar]) -> Result<Scalar, ScanError> {
            let [
                Scalar::Bool(cu),
                Scalar::Bool(cd),
                Scalar::Bool(reset),
                Scalar::Bool(load),
            ] = values
            else {
                return Err(ScanError::InvalidInput);
            };
            let out = match &mut self.0 {
                Engine::Native(n) => n
                    .step(CounterInputs {
                        cu: *cu,
                        cd: *cd,
                        reset: *reset,
                        load: *load,
                    })
                    .map(|o| o.cv)
                    .map_err(|_| ScanError::LogicFailed)?,
                Engine::Ir(i) => i
                    .step(IrInputs {
                        cu: *cu,
                        cd: *cd,
                        reset: *reset,
                        load: *load,
                    })
                    .map(|o| o.cv)
                    .map_err(|_| ScanError::LogicFailed)?,
            };
            Ok(Scalar::I16(out))
        }
    }
    let module = analyze(SOURCE).unwrap();
    for period in [1, 60000] {
        let config = Task::new(
            period,
            "HOST_COUNTER",
            &["Up", "Down", "Reset", "Load"],
            "CV",
        );
        let mut n = TaskRunner::new(config, Logic(Engine::Native(native::UP))).unwrap();
        let mut i = TaskRunner::new(
            config,
            Logic(Engine::Ir(CounterMachine::new(&module.counters[0]))),
        )
        .unwrap();
        let (mut ni, mut ii) = (ProcessImage::default(), ProcessImage::default());
        n.startup(LifecycleEvent::ColdStart, &mut ni).unwrap();
        i.startup(LifecycleEvent::ColdStart, &mut ii).unwrap();
        for (bits, cv) in [(1, 1), (1, 1), (0, 1), (1, 2), (4, 0), (1, 1)] {
            for image in [&mut ni, &mut ii] {
                for (index, name) in ["Up", "Down", "Reset", "Load"].into_iter().enumerate() {
                    image
                        .set_input(name, Scalar::Bool(bits & (1 << index) != 0))
                        .unwrap();
                }
            }
            assert_eq!(n.scan(&mut ni), Ok(Scalar::I16(cv)));
            assert_eq!(i.scan(&mut ii), Ok(Scalar::I16(cv)));
            assert_eq!(ni.published(), ii.published());
        }
        ni.set_input("Down", Scalar::Bool(true)).unwrap();
        ii.set_input("Down", Scalar::Bool(true)).unwrap();
        assert_eq!(n.scan(&mut ni), Err(ScanError::LogicFailed));
        assert_eq!(i.scan(&mut ii), Err(ScanError::LogicFailed));
        assert_eq!(ni.published(), None);
        assert_eq!(ii.published(), None);
        assert_eq!(n.scan(&mut ni), Err(ScanError::NotStarted));
    }
}
