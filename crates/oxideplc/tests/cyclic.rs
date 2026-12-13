mod support {
    pub mod interpreter;
}
use oxide_compiler::{Target, analyze, check, compile, ir::Type};
use oxideplc::cyclic::{
    CyclicLogic, ProcessImage, Scalar, ScalarType, ScanError, Task, TaskRunner,
};
use oxideplc::{Lifecycle, LifecycleEvent};
use std::{cell::RefCell, rc::Rc};
use support::interpreter::{Interpreter, Value};
#[allow(
    clippy::new_without_default,
    reason = "explicit construction is the contract"
)]
mod native {
    include!("../../../examples/cyclic/controller.rs");
    pub fn state(c: &Controller) -> (bool, i16) {
        (c.running, c.sample)
    }
}
const SOURCE: &str = include_str!("../../../examples/cyclic/controller.rs");
const TYPES: [ScalarType; 3] = [ScalarType::Bool, ScalarType::Bool, ScalarType::I16];
struct Native {
    block: native::Controller,
    trace: Rc<RefCell<Vec<String>>>,
}
impl CyclicLogic for Native {
    fn instance(&self) -> &str {
        "CONTROL"
    }
    fn input_types(&self) -> &[ScalarType] {
        &TYPES
    }
    fn output_type(&self) -> ScalarType {
        ScalarType::Bool
    }
    fn startup(&mut self, event: LifecycleEvent) -> Result<(), ScanError> {
        self.trace.borrow_mut().push(format!("startup:{event:?}"));
        self.block.apply_lifecycle(event);
        Ok(())
    }
    fn cycle(&mut self, inputs: &[Scalar]) -> Result<Scalar, ScanError> {
        self.trace.borrow_mut().push(format!("compute:{inputs:?}"));
        let [Scalar::Bool(start), Scalar::Bool(stop), Scalar::I16(value)] = inputs else {
            return Err(ScanError::InvalidInput);
        };
        Ok(Scalar::Bool(self.block.update(*start, *stop, *value)))
    }
}
struct Ir<'a> {
    instance: usize,
    interpreter: Interpreter<'a>,
    trace: Rc<RefCell<Vec<String>>>,
}
impl CyclicLogic for Ir<'_> {
    fn instance(&self) -> &str {
        "CONTROL"
    }
    fn input_types(&self) -> &[ScalarType] {
        &TYPES
    }
    fn output_type(&self) -> ScalarType {
        ScalarType::Bool
    }
    fn startup(&mut self, event: LifecycleEvent) -> Result<(), ScanError> {
        self.trace.borrow_mut().push(format!("startup:{event:?}"));
        let event = match event {
            LifecycleEvent::ColdStart => oxide_compiler::lifecycle::LifecycleEvent::ColdStart,
            LifecycleEvent::WarmRestart => oxide_compiler::lifecycle::LifecycleEvent::WarmRestart,
            LifecycleEvent::Reinitialize => oxide_compiler::lifecycle::LifecycleEvent::Reinitialize,
        };
        self.interpreter
            .lifecycle(self.instance, event)
            .map_err(|_| ScanError::LogicFailed)
    }
    fn cycle(&mut self, inputs: &[Scalar]) -> Result<Scalar, ScanError> {
        self.trace.borrow_mut().push(format!("compute:{inputs:?}"));
        let values = inputs
            .iter()
            .map(|v| match v {
                Scalar::Bool(v) => Value::Bool(*v),
                Scalar::I16(v) => Value::Int(*v),
            })
            .collect::<Vec<_>>();
        match self
            .interpreter
            .try_call(self.instance, &values)
            .map_err(|_| ScanError::LogicFailed)?
        {
            Value::Bool(v) => Ok(Scalar::Bool(v)),
            _ => Err(ScanError::InvalidOutput),
        }
    }
}
fn inputs(image: &mut ProcessImage, start: bool, stop: bool, value: i16) {
    for (name, value) in [
        ("Start", Scalar::Bool(start)),
        ("Stop", Scalar::Bool(stop)),
        ("Value", Scalar::I16(value)),
    ] {
        image.set_input(name, value).unwrap();
    }
}
#[test]
fn startup_sample_compute_commit_traces_match_native_and_ir() {
    let module = analyze(SOURCE).unwrap();
    let task = &module.tasks[0];
    assert_eq!(
        (task.name.as_str(), task.instance, task.period_ms),
        ("SCAN", 1, 10)
    );
    assert_eq!(
        module.blocks[0]
            .cycle
            .parameters
            .iter()
            .map(|p| p.ty)
            .collect::<Vec<_>>(),
        [Type::Bool, Type::Bool, Type::I16]
    );
    assert_eq!(task.inputs, ["Start", "Stop", "Value"]);
    assert_eq!(task.output, "Run");
    let plan = format!(
        "task={}\ninstance={}\nperiod_ms={} (requested, host-driven)\ninputs={}\noutput={}\nstartup=explicit lifecycle hook before sampling\norder=sample all -> compute once -> commit once\n",
        task.name,
        module.instances[task.instance].name,
        task.period_ms,
        task.inputs.join(","),
        task.output
    );
    assert_eq!(
        plan,
        include_str!("../../../docs/snapshots/cyclic-plan.txt").replace("\r\n", "\n")
    );
    assert_eq!(
        format!("{:?}", module.tasks),
        format!("{:?}", analyze(SOURCE).unwrap().tasks)
    );
    let nlog = Rc::new(RefCell::new(vec![]));
    let ilog = Rc::new(RefCell::new(vec![]));
    let mut n = TaskRunner::new(
        native::SCAN,
        Native {
            block: native::CONTROL,
            trace: nlog.clone(),
        },
    )
    .unwrap();
    let channels = task.inputs.iter().map(String::as_str).collect::<Vec<_>>();
    let config = Task::new(
        task.period_ms,
        &module.instances[task.instance].name,
        &channels,
        &task.output,
    );
    let mut ir = TaskRunner::new(
        config,
        Ir {
            instance: task.instance,
            interpreter: Interpreter::new(&module),
            trace: ilog.clone(),
        },
    )
    .unwrap();
    let (mut ni, mut ii) = (ProcessImage::default(), ProcessImage::default());
    assert_eq!(n.scan(&mut ni), Err(ScanError::NotStarted));
    assert!(nlog.borrow().is_empty());
    for event in [
        LifecycleEvent::ColdStart,
        LifecycleEvent::WarmRestart,
        LifecycleEvent::Reinitialize,
    ] {
        n.startup(event, &mut ni).unwrap();
        ir.startup(event, &mut ii).unwrap();
        assert_eq!(native::state(&n.logic().block), (false, 7));
        assert_eq!(
            ir.logic().interpreter.states[task.instance],
            [Value::Bool(false), Value::Int(7)]
        );
        assert_eq!(ni.published(), None);
        assert_eq!(ii.published(), None);
        assert_eq!(
            ni.sample(native::SCAN, &TYPES),
            Err(ScanError::InvalidInput)
        );
        let unbound = native::UNBOUND;
        let mut running = false;
        for (start, stop, value) in [
            (true, false, i16::MIN),
            (false, false, -1),
            (true, true, 0),
            (false, false, i16::MAX),
            (true, false, 123),
        ] {
            running = if stop { false } else { start || running };
            inputs(&mut ni, start, stop, value);
            inputs(&mut ii, start, stop, value);
            let before = nlog.borrow().len();
            assert_eq!(n.scan(&mut ni).unwrap(), Scalar::Bool(running));
            assert_eq!(ir.scan(&mut ii).unwrap(), Scalar::Bool(running));
            assert_eq!(nlog.borrow().len(), before + 1);
            assert_eq!(ni.published(), Some(("Run", Scalar::Bool(running))));
            assert_eq!(ni.published(), ii.published());
            assert_eq!(native::state(&n.logic().block), (running, value));
            assert_eq!(
                ir.logic().interpreter.states[0],
                [Value::Bool(false), Value::Int(7)]
            );
            assert_eq!(native::state(&unbound), (false, 7));
            assert_eq!(
                ir.logic().interpreter.states[task.instance],
                [Value::Bool(running), Value::Int(value)]
            );
        }
        assert_eq!(*nlog.borrow(), *ilog.borrow());
    }
}
#[test]
fn input_snapshot_is_detached_and_conflicting_channels_are_rejected() {
    let mut image = ProcessImage::default();
    inputs(&mut image, true, false, 42);
    let snapshot = image.sample(native::SCAN, &TYPES).unwrap();
    inputs(&mut image, false, true, -42);
    assert_eq!(
        snapshot,
        [Scalar::Bool(true), Scalar::Bool(false), Scalar::I16(42)]
    );
    assert_eq!(
        image.sample(native::SCAN, &TYPES).unwrap(),
        [Scalar::Bool(false), Scalar::Bool(true), Scalar::I16(-42)]
    );
    assert_eq!(
        image.set_input("start", Scalar::Bool(true)),
        Err(ScanError::InvalidBinding)
    );
    assert_eq!(
        image.set_input("%I0.0", Scalar::Bool(true)),
        Err(ScanError::InvalidBinding)
    );
    for config in [
        Task::new(0, "CONTROL", &["Start", "Stop", "Value"], "Run"),
        Task::new(60001, "CONTROL", &["Start", "Stop", "Value"], "Run"),
        Task::new(10, "Other", &["Start", "Stop", "Value"], "Run"),
        Task::new(10, "CONTROL", &["Start", "start", "Value"], "Run"),
        Task::new(10, "CONTROL", &["Start", "Stop", "Value"], "start"),
        Task::new(10, "CONTROL", &["Start"], "Run"),
    ] {
        assert!(matches!(
            TaskRunner::new(
                config,
                Native {
                    block: native::CONTROL,
                    trace: Rc::new(RefCell::new(vec![]))
                }
            ),
            Err(ScanError::InvalidBinding)
        ));
    }
}
#[test]
fn invalid_input_inhibits_compute_and_requires_restart_before_publication() {
    let trace = Rc::new(RefCell::new(vec![]));
    let mut runner = TaskRunner::new(
        native::SCAN,
        Native {
            block: native::CONTROL,
            trace: trace.clone(),
        },
    )
    .unwrap();
    let mut image = ProcessImage::default();
    runner
        .startup(LifecycleEvent::ColdStart, &mut image)
        .unwrap();
    inputs(&mut image, true, false, 1);
    runner.scan(&mut image).unwrap();
    let count = trace.borrow().len();
    let before = native::state(&runner.logic().block);
    image.set_input("Start", Scalar::I16(1)).unwrap();
    assert_eq!(runner.scan(&mut image), Err(ScanError::InvalidInput));
    assert_eq!(image.published(), None);
    assert_eq!(trace.borrow().len(), count);
    assert_eq!(native::state(&runner.logic().block), before);
    inputs(&mut image, true, false, 2);
    assert_eq!(runner.scan(&mut image), Err(ScanError::NotStarted));
    runner
        .startup(LifecycleEvent::Reinitialize, &mut image)
        .unwrap();
    assert_eq!(runner.scan(&mut image), Err(ScanError::InvalidInput));
    runner
        .startup(LifecycleEvent::ColdStart, &mut image)
        .unwrap();
    inputs(&mut image, false, false, 3);
    assert_eq!(runner.scan(&mut image), Ok(Scalar::Bool(false)));
}
#[test]
fn source_plans_reject_conflicts_scheduling_and_target_guarantees() {
    for target in [Target::S7_1200, Target::S7_1500] {
        assert_eq!(check(SOURCE, target).unwrap_err().code, "OXIDE-E0017");
        assert!(compile(SOURCE, target).is_err());
    }
    let canonical = SOURCE
        .replace("use oxideplc as plc;", "")
        .replace("plc::", "oxideplc::");
    assert!(analyze(&canonical).is_ok());
    for source in [
        SOURCE.replace("new(10,", "new(0,"),
        SOURCE.replace("plc::Task", "plc::r#Task"),
        SOURCE.replace("Task::new", "Task::r#new"),
        SOURCE.replace("new(10,", "new(60001,"),
        SOURCE.replace("new(10,", "new(10i16,"),
        SOURCE.replace("new(10,", "new(5+5,"),
        SOURCE.replace("\"CONTROL\", &", "\"Other\", &"),
        SOURCE.replace("\"Stop\"", "\"start\""),
        SOURCE.replace("\"Run\"", "\"Start\""),
        SOURCE.replace("\"Start\"", "\"%I0.0\""),
        SOURCE.replace("\"Stop\", ", ""),
        SOURCE.replace("#[plc::task]", "#[plc::task(interrupt)]"),
        format!(
            "{SOURCE}\n#[plc::task] const SECOND:plc::Task=plc::Task::new(10,\"CONTROL\",&[\"Start\",\"Stop\",\"Value\"],\"Run\");"
        ),
    ] {
        assert_ne!(source, SOURCE);
        let error = analyze(&source).unwrap_err();
        assert!(error.location.line > 0);
    }
    for period in [1, 60000] {
        assert!(analyze(&SOURCE.replace("new(10,", &format!("new({period},"))).is_ok());
    }
}

#[test]
fn startup_compute_and_result_failures_withhold_output_and_latch_stopped() {
    use std::cell::Cell;
    struct Faulty {
        mode: Rc<Cell<u8>>,
        writes: usize,
    }
    impl CyclicLogic for Faulty {
        fn instance(&self) -> &str {
            "ROOT"
        }
        fn input_types(&self) -> &[ScalarType] {
            &[]
        }
        fn output_type(&self) -> ScalarType {
            ScalarType::Bool
        }
        fn startup(&mut self, _: LifecycleEvent) -> Result<(), ScanError> {
            if self.mode.get() == 2 {
                Err(ScanError::LogicFailed)
            } else {
                self.writes = 0;
                Ok(())
            }
        }
        fn cycle(&mut self, _: &[Scalar]) -> Result<Scalar, ScanError> {
            self.writes += 1;
            match self.mode.get() {
                1 => Err(ScanError::LogicFailed),
                3 => Ok(Scalar::I16(1)),
                _ => Ok(Scalar::Bool(true)),
            }
        }
    }
    let mode = Rc::new(Cell::new(0));
    let mut runner = TaskRunner::new(
        Task::new(1, "ROOT", &[], "Out"),
        Faulty {
            mode: mode.clone(),
            writes: 0,
        },
    )
    .unwrap();
    let mut image = ProcessImage::default();
    runner
        .startup(LifecycleEvent::ColdStart, &mut image)
        .unwrap();
    runner.scan(&mut image).unwrap();
    assert!(image.published().is_some());
    mode.set(1);
    assert_eq!(runner.scan(&mut image), Err(ScanError::LogicFailed));
    assert_eq!(image.published(), None);
    assert_eq!(runner.logic().writes, 2);
    assert_eq!(runner.scan(&mut image), Err(ScanError::NotStarted));
    mode.set(2);
    assert_eq!(
        runner.startup(LifecycleEvent::WarmRestart, &mut image),
        Err(ScanError::LogicFailed)
    );
    assert_eq!(runner.scan(&mut image), Err(ScanError::NotStarted));
    assert_eq!(image.published(), None);
    mode.set(3);
    runner
        .startup(LifecycleEvent::Reinitialize, &mut image)
        .unwrap();
    assert_eq!(runner.scan(&mut image), Err(ScanError::InvalidOutput));
    assert_eq!(image.published(), None);
    assert_eq!(runner.scan(&mut image), Err(ScanError::NotStarted));
    mode.set(0);
    runner
        .startup(LifecycleEvent::ColdStart, &mut image)
        .unwrap();
    assert_eq!(runner.scan(&mut image), Ok(Scalar::Bool(true)));
}
#[test]
fn input_budget_and_zero_argument_entry_points_are_explicit() {
    for count in [0, 32, 33] {
        let params = (0..count)
            .map(|i| format!(",a{i}:bool"))
            .collect::<String>();
        let names = (0..count)
            .map(|i| format!("\"In{i}\","))
            .collect::<String>();
        let source = format!(
            "#[oxideplc::function_block] struct B{{s:i16}} impl B{{const fn new()->Self{{Self{{s:7i16}}}} #[oxideplc::cycle] fn update(&mut self{params})->i16{{self.s}}}} #[oxideplc::data_block] const ROOT:B=B::new(); #[oxideplc::task] const T:oxideplc::Task=oxideplc::Task::new(1,\"ROOT\",&[{names}],\"Out\");"
        );
        if count <= 32 {
            let module = analyze(&source).unwrap();
            assert_eq!(module.tasks[0].inputs.len(), count);
            assert_eq!(module.blocks[0].cycle.result, Type::I16);
        } else {
            assert_eq!(analyze(&source).unwrap_err().code, "OXIDE-E0017");
        }
    }
    let channels = (0..32).map(|i| format!("In{i}")).collect::<Vec<_>>();
    let names = channels.iter().map(String::as_str).collect::<Vec<_>>();
    let config = Task::new(1, "ROOT", &names, "Out");
    let types = vec![ScalarType::Bool; 32];
    let mut image = ProcessImage::default();
    for n in &names {
        image.set_input(n, Scalar::Bool(true)).unwrap();
    }
    assert_eq!(image.sample(config, &types).unwrap().len(), 32);
    assert_eq!(
        image.set_input("Extra", Scalar::Bool(false)),
        Err(ScanError::InvalidBinding)
    );
}

#[test]
fn scalar_i16_result_commits_without_conversion() {
    struct Constant;
    impl CyclicLogic for Constant {
        fn instance(&self) -> &str {
            "ROOT"
        }
        fn input_types(&self) -> &[ScalarType] {
            &[]
        }
        fn output_type(&self) -> ScalarType {
            ScalarType::I16
        }
        fn startup(&mut self, _: LifecycleEvent) -> Result<(), ScanError> {
            Ok(())
        }
        fn cycle(&mut self, _: &[Scalar]) -> Result<Scalar, ScanError> {
            Ok(Scalar::I16(i16::MIN))
        }
    }
    let mut runner = TaskRunner::new(Task::new(1, "ROOT", &[], "Out"), Constant).unwrap();
    let mut image = ProcessImage::default();
    runner
        .startup(LifecycleEvent::ColdStart, &mut image)
        .unwrap();
    assert_eq!(runner.scan(&mut image), Ok(Scalar::I16(i16::MIN)));
    assert_eq!(image.published(), Some(("Out", Scalar::I16(i16::MIN))));
}

#[test]
fn binding_captures_the_signature_once_before_validating_and_copying() {
    use std::cell::Cell;
    struct Changing {
        queries: Rc<Cell<usize>>,
    }
    impl CyclicLogic for Changing {
        fn instance(&self) -> &str {
            "ROOT"
        }
        fn input_types(&self) -> &[ScalarType] {
            let count = self.queries.get();
            self.queries.set(count + 1);
            if count == 0 {
                &[ScalarType::Bool]
            } else {
                &[ScalarType::I16; 33]
            }
        }
        fn output_type(&self) -> ScalarType {
            ScalarType::Bool
        }
        fn startup(&mut self, _: LifecycleEvent) -> Result<(), ScanError> {
            Ok(())
        }
        fn cycle(&mut self, values: &[Scalar]) -> Result<Scalar, ScanError> {
            Ok(values[0])
        }
    }
    let queries = Rc::new(Cell::new(0));
    let mut runner = TaskRunner::new(
        Task::new(1, "ROOT", &["In"], "Out"),
        Changing {
            queries: queries.clone(),
        },
    )
    .unwrap();
    assert_eq!(queries.get(), 1);
    let mut image = ProcessImage::default();
    runner
        .startup(LifecycleEvent::ColdStart, &mut image)
        .unwrap();
    image.set_input("In", Scalar::Bool(true)).unwrap();
    assert_eq!(runner.scan(&mut image), Ok(Scalar::Bool(true)));
    assert_eq!(queries.get(), 1);
}
