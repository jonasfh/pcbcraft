//! Our own interface to a circuit simulation engine, so the engine can be replaced.
//!
//! # Rules
//! - The input is a [`Netlist`], so its node and element bounds always apply.
//! - An implementation runs the topology checks and the run bounds before the engine sees anything.
//! - Times asked for are picoseconds. A source changed at a pause holds its value from there on.
//!
//! # Implementations
//! - crates/sim/src/dune.rs
//!
//! # Dependencies
//! - docs/adr-0001-simulation.md section 10

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::net::Netlist;
use crate::solve::Solution;

/// Shared stop flag for a transient run.
///
/// Clone this before a long `advance_to` so another caller can call [`RunStop::request`]
/// while the advance runs.
#[derive(Clone, Debug)]
pub struct RunStop(Arc<AtomicBool>);

impl RunStop {
    pub(crate) fn from_shared(stop: Arc<AtomicBool>) -> Self {
        Self(stop)
    }

    /// Stops the run at the next step boundary during `advance_to`.
    pub fn request(&self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

/// Why a simulation was refused or failed.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SimError {
    /// The circuit or the run breaks a topology rule or a bound.
    #[error("{0}")]
    Circuit(String),
    /// The name is not a voltage or current source of the circuit.
    #[error("{0} is not a source in this circuit")]
    NotASource(String),
    /// A source was given a level that is not a finite number.
    #[error("{0} needs a finite level")]
    Level(String),
    /// The time asked for is before the time reached or past the end of the run.
    #[error("cannot advance to {asked} ps: the run is at {at} ps and ends at {end} ps")]
    Time {
        /// Picoseconds asked for.
        asked: u64,
        /// Picoseconds reached.
        at: u64,
        /// Picoseconds the run ends at.
        end: u64,
    },
    /// The run needs more time points than may be stored.
    #[error("the run needs more time points than MAX_STEPS or MAX_SAMPLES allow")]
    TooLong,
    /// The engine could not solve the circuit.
    #[error("the simulation could not be solved: {0}")]
    Engine(String),
    /// A cancel request stopped the run before the asked time.
    #[error("the run was cancelled")]
    Cancelled,
}

/// One accepted time point of a transient run.
#[derive(Clone, Debug, PartialEq)]
pub struct Point {
    /// Seconds from the start.
    pub seconds: f64,
    /// Volts at each node; index 0 is ground.
    pub node_volts: Vec<f64>,
}

/// Solves circuits.
///
/// # Implementations
/// - crates/sim/src/dune.rs
pub trait Simulator {
    /// The DC operating point with every source at its DC value.
    fn operating_point(&self, net: &Netlist) -> Result<Solution, SimError>;

    /// Starts a transient from the operating point, to be advanced up to `end_ps`.
    ///
    /// # Rules
    /// - No step is longer than `step_ps`; the bounds are those of [`crate::plan`].
    fn transient(
        &self,
        net: &Netlist,
        step_ps: u64,
        end_ps: u64,
    ) -> Result<Box<dyn Transient>, SimError>;
}

/// A transient held open between calls.
///
/// # Implementations
/// - crates/sim/src/dune.rs
pub trait Transient {
    /// Picoseconds reached.
    fn time_ps(&self) -> u64;

    /// Runs until `ps`.
    ///
    /// # Rules
    /// - Times closer together than a ten thousandth of the step may be one time point.
    /// - A cancel request is checked between steps no longer than the run step.
    fn advance_to(&mut self, ps: u64) -> Result<(), SimError> {
        let mut never = || false;
        self.advance_to_stopping(ps, &mut never)
    }

    /// Like [`Self::advance_to`], but polls `should_stop` between step slices as well as
    /// [`Self::run_stop`].
    fn advance_to_stopping(
        &mut self,
        ps: u64,
        should_stop: &mut dyn FnMut() -> bool,
    ) -> Result<(), SimError>;

    /// Stops the run at the next step boundary during `advance_to`.
    fn request_cancel(&mut self);

    /// Clones the stop flag checked during `advance_to`.
    fn run_stop(&self) -> RunStop;

    /// Holds the source called `name` at `level` volts or amps from the time reached.
    fn set_source(&mut self, name: &str, level: f64) -> Result<(), SimError>;

    /// Volts at `node` at the time reached.
    fn node_volts(&self, node: usize) -> Option<f64>;

    /// The time points accepted since the last call.
    fn take_points(&mut self) -> Vec<Point>;
}
