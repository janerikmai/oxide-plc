//! Single-task, host-driven scans of symbolic in-memory images. No timers or I/O.
use crate::LifecycleEvent;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scalar {
    Bool(bool),
    I16(i16),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScalarType {
    Bool,
    I16,
}
impl Scalar {
    pub fn ty(self) -> ScalarType {
        match self {
            Self::Bool(_) => ScalarType::Bool,
            Self::I16(_) => ScalarType::I16,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScanError {
    InvalidBinding,
    NotStarted,
    InvalidInput,
    LogicFailed,
    InvalidOutput,
}
fn symbol(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 48
        && name
            .bytes()
            .enumerate()
            .all(|(i, b)| b == b'_' || b.is_ascii_alphabetic() || i > 0 && b.is_ascii_digit())
}
/// Declarative intent. Runner construction validates it; this does not schedule.
#[derive(Clone, Copy, Debug)]
pub struct Task<'a> {
    period_ms: u32,
    instance: &'a str,
    inputs: &'a [&'a str],
    output: &'a str,
}
impl<'a> Task<'a> {
    pub const fn new(
        period_ms: u32,
        instance: &'a str,
        inputs: &'a [&'a str],
        output: &'a str,
    ) -> Self {
        Self {
            period_ms,
            instance,
            inputs,
            output,
        }
    }
    pub const fn period_ms(&self) -> u32 {
        self.period_ms
    }
    pub const fn instance(&self) -> &str {
        self.instance
    }
    pub const fn inputs(&self) -> &[&str] {
        self.inputs
    }
    pub const fn output(&self) -> &str {
        self.output
    }
    fn validate(&self, instance: &str, types: &[ScalarType]) -> Result<(), ScanError> {
        if !(1..=60000).contains(&self.period_ms)
            || self.instance != instance
            || !symbol(instance)
            || types.len() != self.inputs.len()
            || types.len() > 32
        {
            return Err(ScanError::InvalidBinding);
        }
        let mut names = BTreeSet::new();
        for name in self
            .inputs
            .iter()
            .copied()
            .chain(std::iter::once(self.output))
        {
            if !symbol(name) || !names.insert(name.to_ascii_lowercase()) {
                return Err(ScanError::InvalidBinding);
            }
        }
        Ok(())
    }
}
/// An input image and one published output. Failed scans/startup withhold output.
#[derive(Default, Debug)]
pub struct ProcessImage {
    inputs: BTreeMap<String, Scalar>,
    published: Option<(String, Scalar)>,
}
impl ProcessImage {
    pub fn set_input(&mut self, channel: &str, value: Scalar) -> Result<(), ScanError> {
        if !symbol(channel)
            || self
                .inputs
                .keys()
                .any(|s| s != channel && s.eq_ignore_ascii_case(channel))
            || !self.inputs.contains_key(channel) && self.inputs.len() >= 32
        {
            return Err(ScanError::InvalidBinding);
        }
        self.inputs.insert(channel.into(), value);
        Ok(())
    }
    /// Make a detached, typed snapshot. Later input writes cannot change it.
    pub fn sample(&self, task: Task<'_>, types: &[ScalarType]) -> Result<Vec<Scalar>, ScanError> {
        task.validate(task.instance, types)?;
        task.inputs
            .iter()
            .zip(types)
            .map(|(name, ty)| {
                self.inputs
                    .get(*name)
                    .copied()
                    .filter(|v| v.ty() == *ty)
                    .ok_or(ScanError::InvalidInput)
            })
            .collect()
    }
    pub fn published(&self) -> Option<(&str, Scalar)> {
        self.published.as_ref().map(|(n, v)| (n.as_str(), *v))
    }
}
/// Trusted host adapter, separate from analyzed PLC logic and physical bindings.
pub trait CyclicLogic {
    fn instance(&self) -> &str;
    fn input_types(&self) -> &[ScalarType];
    fn output_type(&self) -> ScalarType;
    fn startup(&mut self, event: LifecycleEvent) -> Result<(), ScanError>;
    fn cycle(&mut self, inputs: &[Scalar]) -> Result<Scalar, ScanError>;
}
/// One task and one logic instance. Startup is explicit; scans never wait or repeat.
pub struct TaskRunner<'a, L> {
    task: Task<'a>,
    logic: L,
    types: Vec<ScalarType>,
    output: ScalarType,
    ready: bool,
}
impl<'a, L: CyclicLogic> TaskRunner<'a, L> {
    pub fn new(task: Task<'a>, logic: L) -> Result<Self, ScanError> {
        let types = logic.input_types();
        task.validate(logic.instance(), types)?;
        let types = types.to_vec();
        let output = logic.output_type();
        Ok(Self {
            task,
            logic,
            types,
            output,
            ready: false,
        })
    }
    pub fn logic(&self) -> &L {
        &self.logic
    }
    /// Withhold old output, apply the lifecycle hook, then enable scans on success.
    pub fn startup(
        &mut self,
        event: LifecycleEvent,
        image: &mut ProcessImage,
    ) -> Result<(), ScanError> {
        self.ready = false;
        image.published = None;
        image.inputs.clear();
        self.logic.startup(event)?;
        self.ready = true;
        Ok(())
    }
    /// Invalidate, sample, compute, check, commit. Errors latch the task stopped.
    /// State writes made by a failing adapter are not rolled back; no output commits.
    pub fn scan(&mut self, image: &mut ProcessImage) -> Result<Scalar, ScanError> {
        image.published = None;
        if !self.ready {
            return Err(ScanError::NotStarted);
        }
        self.ready = false;
        let inputs = image.sample(self.task, &self.types)?;
        let result = self.logic.cycle(&inputs)?;
        if result.ty() != self.output {
            return Err(ScanError::InvalidOutput);
        }
        image.published = Some((self.task.output.into(), result));
        self.ready = true;
        Ok(result)
    }
}
