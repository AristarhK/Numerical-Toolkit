//! Bracketed scalar root finding, independent of any solver or operating system.
//!
//! An iteration is one interior function evaluation; the two initial endpoint
//! evaluations count against the evaluation budget but not the iteration budget.
//! Interval bounds assume a continuous function and an actual sign change. They
//! cannot distinguish a zero from a discontinuity. A small residual alone does
//! not imply a small argument error for an ill-conditioned function.

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    Bisection,
    BrentDekker,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RootOptions {
    pub x_abs_tol: f64,
    pub x_rel_tol: f64,
    pub f_abs_tol: f64,
    pub max_iterations: usize,
    pub max_evaluations: usize,
}

impl Default for RootOptions {
    fn default() -> Self {
        Self {
            x_abs_tol: 1e-8,
            x_rel_tol: 1e-10,
            f_abs_tol: 1e-8,
            max_iterations: 100,
            max_evaluations: 200,
        }
    }
}

impl RootOptions {
    pub fn validate(&self) -> Result<(), RootError> {
        if [self.x_abs_tol, self.x_rel_tol, self.f_abs_tol]
            .iter()
            .any(|v| !v.is_finite() || *v < 0.0)
        {
            return Err(RootError::InvalidOptions(
                "tolerances must be finite and nonnegative".into(),
            ));
        }
        if self.x_abs_tol == 0.0 && self.x_rel_tol == 0.0 {
            return Err(RootError::InvalidOptions(
                "at least one argument tolerance must be positive".into(),
            ));
        }
        if self.max_iterations == 0 || self.max_evaluations == 0 {
            return Err(RootError::InvalidOptions(
                "iteration and evaluation budgets must be positive".into(),
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StopReason {
    ResidualTolerance,
    BracketTolerance,
    MaxIterations,
    MaxEvaluations,
    Stagnation,
    InvalidBracket,
    Cancelled,
}

impl StopReason {
    pub fn converged(self) -> bool {
        matches!(self, Self::ResidualTolerance | Self::BracketTolerance)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepKind {
    Endpoint,
    Bisection,
    Secant,
    InverseQuadratic,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Iteration {
    pub evaluation: usize,
    pub iteration: usize,
    pub x: f64,
    pub value: f64,
    pub bracket: Option<[f64; 2]>,
    pub step: StepKind,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RootReport {
    pub method: Method,
    pub root: Option<f64>,
    pub residual: Option<f64>,
    pub iterations: usize,
    pub evaluations: usize,
    pub stop_reason: Option<StopReason>,
    pub bracket: Option<[f64; 2]>,
    /// Conservative absolute argument error for the reported evaluated point,
    /// conditional on continuity. Absent without a valid finite-width bracket.
    pub error_bound: Option<f64>,
    pub history: Vec<Iteration>,
}

#[derive(Clone, Debug, Error, PartialEq)]
pub enum RootError {
    #[error("invalid root options: {0}")]
    InvalidOptions(String),
    #[error("endpoints must be finite and lower < upper")]
    InvalidInterval,
    #[error("no function evaluation is pending; call ask first")]
    NoPendingEvaluation,
    #[error("unexpected point: expected {expected}, received {received}")]
    UnexpectedPoint { expected: f64, received: f64 },
    #[error("function value at {x} must be finite")]
    NonFiniteValue { x: f64 },
    #[error("invalid saved session: {0}")]
    InvalidState(String),
    #[error("objective evaluation failed: {0}")]
    EvaluationFailed(String),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Pending {
    x: f64,
    step: StepKind,
    bisected: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct BracketState {
    a: f64,
    b: f64,
    fa: f64,
    fb: f64,
    c: f64,
    fc: f64,
    d: f64,
    bisected: bool,
}

impl BracketState {
    fn interval(&self) -> [f64; 2] {
        [self.a.min(self.b), self.a.max(self.b)]
    }

    fn update(&mut self, x: f64, value: f64, bisected: bool) {
        self.d = self.c;
        self.c = self.b;
        self.fc = self.fb;
        if opposite_sign(self.fa, value) || value == 0.0 {
            self.b = x;
            self.fb = value;
        } else {
            self.a = x;
            self.fa = value;
        }
        if self.fa.abs() < self.fb.abs() {
            std::mem::swap(&mut self.a, &mut self.b);
            std::mem::swap(&mut self.fa, &mut self.fb);
        }
        self.bisected = bisected;
    }

    fn next(&self, method: Method, tolerance: f64) -> Pending {
        let midpoint = midpoint(self.a, self.b);
        if method == Method::Bisection {
            return Pending {
                x: midpoint,
                step: StepKind::Bisection,
                bisected: true,
            };
        }

        // Normalize ordinates before interpolation to avoid overflow in products.
        let scale = self.fa.abs().max(self.fb.abs()).max(self.fc.abs());
        let fa = self.fa / scale;
        let fb = self.fb / scale;
        let fc = self.fc / scale;
        let (candidate, step) = if fa != fc && fb != fc {
            (
                self.a * (fb / (fa - fb)) * (fc / (fa - fc))
                    + self.b * (fa / (fb - fa)) * (fc / (fb - fc))
                    + self.c * (fa / (fc - fa)) * (fb / (fc - fb)),
                StepKind::InverseQuadratic,
            )
        } else {
            // Opposite signs make these interpolation weights nonnegative.
            let weight_a = fb / (fb - fa);
            (
                self.a * weight_a + self.b * (1.0 - weight_a),
                StepKind::Secant,
            )
        };
        // Brent-Dekker safeguards: accept interpolation only inside the
        // contracted bracket and when it improves on the previous step.
        let inner = self.a * 0.75 + self.b * 0.25;
        let in_contracted_bracket = candidate > inner.min(self.b) && candidate < inner.max(self.b);
        let movement = distance(candidate, self.b);
        let previous = if self.bisected {
            distance(self.b, self.c)
        } else {
            distance(self.c, self.d)
        };
        if !candidate.is_finite()
            || !in_contracted_bracket
            || movement >= previous * 0.5
            || previous <= tolerance
        {
            Pending {
                x: midpoint,
                step: StepKind::Bisection,
                bisected: true,
            }
        } else {
            Pending {
                x: candidate,
                step,
                bisected: false,
            }
        }
    }
}

/// A deterministic, serializable ask/tell state machine.
///
/// `ask` is idempotent while a point is pending. Rejected `tell` calls leave
/// the state unchanged, so a failed manual/solver evaluation can be retried.
/// Call `validate` after deserializing untrusted or persisted state.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RootSession {
    method: Method,
    options: RootOptions,
    initial: [f64; 2],
    lower_value: Option<f64>,
    bracket: Option<BracketState>,
    pending: Option<Pending>,
    iterations: usize,
    evaluations: usize,
    stop_reason: Option<StopReason>,
    history: Vec<Iteration>,
}

impl RootSession {
    pub fn new(
        method: Method,
        lower: f64,
        upper: f64,
        options: RootOptions,
    ) -> Result<Self, RootError> {
        options.validate()?;
        if !lower.is_finite() || !upper.is_finite() || lower >= upper {
            return Err(RootError::InvalidInterval);
        }
        Ok(Self {
            method,
            options,
            initial: [lower, upper],
            lower_value: None,
            bracket: None,
            pending: None,
            iterations: 0,
            evaluations: 0,
            stop_reason: None,
            history: Vec::new(),
        })
    }

    pub fn ask(&mut self) -> Result<Option<f64>, RootError> {
        if self.stop_reason.is_some() {
            return Ok(None);
        }
        if let Some(pending) = &self.pending {
            return Ok(Some(pending.x));
        }
        let pending = if self.evaluations < 2 {
            Pending {
                x: self.initial[self.evaluations],
                step: StepKind::Endpoint,
                bisected: true,
            }
        } else {
            let bracket = self
                .bracket
                .as_ref()
                .ok_or_else(|| RootError::InvalidState("missing active bracket".into()))?;
            let pending = bracket.next(self.method, self.argument_tolerance(bracket.b));
            let interval = bracket.interval();
            if pending.x <= interval[0] || pending.x >= interval[1] {
                self.stop_reason = Some(StopReason::Stagnation);
                return Ok(None);
            }
            pending
        };
        let point = pending.x;
        self.pending = Some(pending);
        Ok(Some(point))
    }

    pub fn tell(&mut self, x: f64, value: f64) -> Result<(), RootError> {
        let pending = self
            .pending
            .as_ref()
            .ok_or(RootError::NoPendingEvaluation)?;
        if !x.is_finite() || x != pending.x {
            return Err(RootError::UnexpectedPoint {
                expected: pending.x,
                received: x,
            });
        }
        if !value.is_finite() {
            return Err(RootError::NonFiniteValue { x });
        }
        let pending = self.pending.take().expect("pending was checked above");
        self.evaluations += 1;
        if self.evaluations == 1 {
            self.lower_value = Some(value);
        } else if self.evaluations == 2 {
            let lower_value = self
                .lower_value
                .ok_or_else(|| RootError::InvalidState("missing lower endpoint value".into()))?;
            if opposite_sign(lower_value, value) || value == 0.0 || lower_value == 0.0 {
                let mut bracket = BracketState {
                    a: self.initial[0],
                    b: self.initial[1],
                    fa: lower_value,
                    fb: value,
                    c: self.initial[0],
                    fc: lower_value,
                    d: self.initial[0],
                    bisected: true,
                };
                if bracket.fa.abs() < bracket.fb.abs() {
                    std::mem::swap(&mut bracket.a, &mut bracket.b);
                    std::mem::swap(&mut bracket.fa, &mut bracket.fb);
                }
                // c must hold the previous best endpoint for Brent's safeguards.
                bracket.c = bracket.a;
                bracket.fc = bracket.fa;
                bracket.d = bracket.a;
                self.bracket = Some(bracket);
            }
        } else {
            self.iterations += 1;
            self.bracket
                .as_mut()
                .ok_or_else(|| RootError::InvalidState("missing active bracket".into()))?
                .update(x, value, pending.bisected);
        }
        self.history.push(Iteration {
            evaluation: self.evaluations,
            iteration: self.iterations,
            x,
            value,
            bracket: self.bracket.as_ref().map(BracketState::interval),
            step: pending.step,
        });
        if value.abs() <= self.options.f_abs_tol {
            self.stop_reason = Some(StopReason::ResidualTolerance);
        } else if self.evaluations >= 2 && self.bracket.is_none() {
            self.stop_reason = Some(StopReason::InvalidBracket);
        } else if let Some(bracket) = &self.bracket {
            if distance(bracket.a, bracket.b) <= self.argument_tolerance(bracket.b) {
                self.stop_reason = Some(StopReason::BracketTolerance);
            }
        }
        if self.stop_reason.is_none() {
            if self.evaluations >= self.options.max_evaluations {
                self.stop_reason = Some(StopReason::MaxEvaluations);
            } else if self.iterations >= self.options.max_iterations {
                self.stop_reason = Some(StopReason::MaxIterations);
            }
        }
        Ok(())
    }

    fn argument_tolerance(&self, x: f64) -> f64 {
        (self.options.x_abs_tol + self.options.x_rel_tol * x.abs()).min(f64::MAX)
    }

    pub fn cancel(&mut self) {
        if self.stop_reason.is_none() {
            self.pending = None;
            self.stop_reason = Some(StopReason::Cancelled);
        }
    }

    pub fn is_finished(&self) -> bool {
        self.stop_reason.is_some()
    }

    pub fn options(&self) -> &RootOptions {
        &self.options
    }

    pub fn report(&self) -> RootReport {
        let best = if let Some(bracket) = &self.bracket {
            self.history.iter().rev().find(|point| point.x == bracket.b)
        } else {
            self.history
                .iter()
                .min_by(|a, b| a.value.abs().total_cmp(&b.value.abs()))
        };
        let bracket = self.bracket.as_ref().map(BracketState::interval);
        // Even a floating-point zero can result from cancellation in an
        // external evaluator, so residual convergence never implies zero
        // argument error. Only a genuine bracket supplies a bound.
        let error_bound = best.and_then(|point| {
            bracket.and_then(|range| {
                let bound = distance(point.x, range[0]).max(distance(point.x, range[1]));
                if bound.is_finite() && bound < f64::MAX {
                    // Outward rounding also covers subtraction rounding down.
                    Some(f64::from_bits(bound.to_bits() + 1))
                } else {
                    None
                }
            })
        });
        RootReport {
            method: self.method,
            root: best.map(|point| point.x),
            residual: best.map(|point| point.value),
            iterations: self.iterations,
            evaluations: self.evaluations,
            stop_reason: self.stop_reason,
            bracket,
            error_bound,
            history: self.history.clone(),
        }
    }

    /// Replays the complete transcript and checks every internal field. This
    /// catches edited/corrupt state, inconsistent counts and pending requests.
    pub fn validate(&self) -> Result<(), RootError> {
        let mut replay = Self::new(
            self.method,
            self.initial[0],
            self.initial[1],
            self.options.clone(),
        )?;
        if self.history.len() > self.options.max_evaluations {
            return Err(RootError::InvalidState("history exceeds budget".into()));
        }
        for item in &self.history {
            let expected = replay.ask()?.ok_or_else(|| {
                RootError::InvalidState("history continues past termination".into())
            })?;
            if expected != item.x {
                return Err(RootError::InvalidState("history point mismatch".into()));
            }
            replay.tell(item.x, item.value)?;
        }
        if self.stop_reason == Some(StopReason::Cancelled) {
            replay.cancel();
        } else if self.pending.is_some() || self.stop_reason == Some(StopReason::Stagnation) {
            replay.ask()?;
        }
        if replay != *self {
            return Err(RootError::InvalidState("state differs from replay".into()));
        }
        Ok(())
    }
}

/// Automatic execution uses the same state machine as manual ask/tell.
pub fn solve<F>(
    method: Method,
    lower: f64,
    upper: f64,
    options: RootOptions,
    mut objective: F,
) -> Result<RootReport, RootError>
where
    F: FnMut(f64) -> Result<f64, String>,
{
    let mut session = RootSession::new(method, lower, upper, options)?;
    while let Some(x) = session.ask()? {
        let value = objective(x).map_err(RootError::EvaluationFailed)?;
        session.tell(x, value)?;
    }
    Ok(session.report())
}

fn opposite_sign(a: f64, b: f64) -> bool {
    a != 0.0 && b != 0.0 && a.is_sign_negative() != b.is_sign_negative()
}

fn midpoint(a: f64, b: f64) -> f64 {
    // Same-sign subtraction is finite; opposite-sign halving avoids overflow.
    if a.is_sign_negative() == b.is_sign_negative() {
        a + (b - a) * 0.5
    } else {
        a * 0.5 + b * 0.5
    }
}

fn distance(a: f64, b: f64) -> f64 {
    (a - b).abs()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn precise() -> RootOptions {
        RootOptions {
            x_abs_tol: 1e-12,
            x_rel_tol: 1e-12,
            f_abs_tol: 0.0,
            max_iterations: 200,
            max_evaluations: 250,
        }
    }

    fn run(method: Method, f: impl FnMut(f64) -> f64, a: f64, b: f64) -> RootReport {
        let mut f = f;
        solve(method, a, b, precise(), |x| Ok(f(x))).unwrap()
    }

    #[test]
    fn polynomial_and_transcendental_reference_values() {
        for method in [Method::Bisection, Method::BrentDekker] {
            let quadratic = run(method, |x| x * x - 2.0, 0.0, 2.0);
            assert!((quadratic.root.unwrap() - std::f64::consts::SQRT_2).abs() < 3e-12);
            let fixed_point = run(method, |x| x.cos() - x, 0.0, 1.0);
            assert!((fixed_point.root.unwrap() - 0.739_085_133_215_160_7).abs() < 3e-12);
            let exponential = run(method, |x| x.exp() - 3.0, 0.0, 2.0);
            assert!((exponential.root.unwrap() - 3.0_f64.ln()).abs() < 3e-12);
            for report in [quadratic, fixed_point, exponential] {
                assert!(report.stop_reason.unwrap().converged());
                assert_eq!(report.history.len(), report.evaluations);
                assert_eq!(report.evaluations, report.iterations + 2);
            }
        }
    }

    #[test]
    fn multiple_roots_and_repeated_roots_obey_bracketing_requirements() {
        for method in [Method::Bisection, Method::BrentDekker] {
            let multiple = run(method, |x| (x - 1.0) * (x - 2.0) * (x - 3.0), 0.5, 1.5);
            assert!((multiple.root.unwrap() - 1.0).abs() < 3e-12);
            let triple = run(method, |x| (x - 1.0).powi(3), 0.0, 3.0);
            assert!((triple.root.unwrap() - 1.0).abs() < 3e-12);
            let even = run(method, |x| (x - 1.0).powi(2), 0.0, 2.0);
            assert_eq!(even.stop_reason, Some(StopReason::InvalidBracket));
            let endpoint = run(method, |x| (x - 1.0).powi(2), 1.0, 2.0);
            assert_eq!(endpoint.root, Some(1.0));
            assert_eq!(endpoint.evaluations, 1);
            assert_eq!(endpoint.error_bound, None);
        }
    }

    #[test]
    fn ill_conditioned_problem_does_not_infer_argument_error_from_residual() {
        let report = solve(Method::BrentDekker, 0.0, 2.0, RootOptions::default(), |x| {
            Ok(1e-20 * (x - 1.2345))
        })
        .unwrap();
        assert_eq!(report.stop_reason, Some(StopReason::ResidualTolerance));
        assert_eq!(report.root, Some(0.0));
        assert_eq!(report.error_bound, None);
        let strict = run(Method::BrentDekker, |x| 1e-20 * (x - 1.2345), 0.0, 2.0);
        assert!((strict.root.unwrap() - 1.2345).abs() < 3e-12);
    }

    #[test]
    fn floating_zero_does_not_claim_zero_argument_error() {
        let report = run(Method::BrentDekker, |x| (1e16 + x) - 1e16 - 2.0, 1.5, 3.0);
        assert_eq!(report.root, Some(1.5));
        assert_eq!(report.residual, Some(0.0));
        assert_eq!(report.error_bound, None);
    }

    #[test]
    fn brent_reduces_evaluations_for_analytic_heater_at_equal_accuracy() {
        let heater = |p: f64| 20.0 + 12.0 * p - 0.04 * p * p - 500.0;
        let bisection = run(Method::Bisection, heater, 1.0, 100.0);
        let brent = run(Method::BrentDekker, heater, 1.0, 100.0);
        let reference = (300.0 - 42_000.0_f64.sqrt()) * 0.5;
        assert!((brent.root.unwrap() - reference).abs() < 1e-10);
        assert!((bisection.root.unwrap() - reference).abs() < 1e-10);
        assert!(brent.evaluations < bisection.evaluations);
        assert!(brent
            .history
            .iter()
            .any(|item| item.step == StepKind::Secant));
        assert!(brent
            .history
            .iter()
            .any(|item| item.step == StepKind::InverseQuadratic));
    }

    #[test]
    fn cross_check_many_monotone_equations_against_analytic_roots() {
        for index in 1..100 {
            let q = -900.0 + index as f64 * 18.1;
            let reference = q.cbrt();
            for method in [Method::Bisection, Method::BrentDekker] {
                let report = run(method, |x| x.powi(3) - q, -10.0, 10.0);
                let root = report.root.unwrap();
                assert!(report.stop_reason.unwrap().converged(), "{method:?}, {q}");
                assert!((root - reference).abs() < 2e-11, "{method:?}, {q}, {root}");
                if let Some(bound) = report.error_bound {
                    assert!((root - reference).abs() <= bound + 2e-14);
                }
            }
        }
    }

    #[test]
    fn discontinuity_is_only_an_interval_stop_without_small_residual() {
        for method in [Method::Bisection, Method::BrentDekker] {
            let report = run(
                method,
                |x| {
                    if x < std::f64::consts::SQRT_2 {
                        -1.0
                    } else {
                        1.0
                    }
                },
                0.0,
                2.0,
            );
            assert_eq!(report.stop_reason, Some(StopReason::BracketTolerance));
            assert_eq!(report.residual.unwrap().abs(), 1.0);
        }
    }

    #[test]
    fn overflow_and_underflow_safe_brackets() {
        for method in [Method::Bisection, Method::BrentDekker] {
            let huge = run(method, |x| x / f64::MAX, -f64::MAX, f64::MAX);
            assert_eq!(huge.root, Some(0.0));
            let positive = run(method, |x| x / f64::MAX - 0.75, f64::MAX * 0.5, f64::MAX);
            assert_eq!(positive.stop_reason, Some(StopReason::ResidualTolerance));
            let mut options = precise();
            options.x_abs_tol = f64::from_bits(1);
            options.x_rel_tol = 0.0;
            let tiny = solve(method, -1e-310, 1e-310, options, Ok).unwrap();
            assert_eq!(tiny.root, Some(0.0));
        }
    }

    #[test]
    fn adjacent_floats_stop_for_stagnation_when_tolerance_is_unattainable() {
        for method in [Method::Bisection, Method::BrentDekker] {
            let lower = 1.0;
            let upper = f64::from_bits(1.0_f64.to_bits() + 1);
            let options = RootOptions {
                x_abs_tol: f64::from_bits(1),
                x_rel_tol: 0.0,
                f_abs_tol: 0.0,
                ..precise()
            };
            let report = solve(method, lower, upper, options, |x| {
                Ok(if x == lower { -1.0 } else { 1.0 })
            })
            .unwrap();
            assert_eq!(report.stop_reason, Some(StopReason::Stagnation));
            assert_eq!(report.evaluations, 2);
        }
    }

    #[test]
    fn rejects_invalid_intervals_and_options() {
        for (lower, upper) in [
            (0.0, 0.0),
            (1.0, 0.0),
            (f64::NAN, 1.0),
            (0.0, f64::INFINITY),
        ] {
            assert!(matches!(
                RootSession::new(Method::Bisection, lower, upper, precise()),
                Err(RootError::InvalidInterval)
            ));
        }
        for options in [
            RootOptions {
                x_abs_tol: -1.0,
                ..precise()
            },
            RootOptions {
                x_rel_tol: f64::NAN,
                ..precise()
            },
            RootOptions {
                f_abs_tol: f64::INFINITY,
                ..precise()
            },
            RootOptions {
                max_iterations: 0,
                ..precise()
            },
            RootOptions {
                max_evaluations: 0,
                ..precise()
            },
            RootOptions {
                x_abs_tol: 0.0,
                x_rel_tol: 0.0,
                ..precise()
            },
        ] {
            assert!(matches!(
                RootSession::new(Method::Bisection, 0.0, 1.0, options),
                Err(RootError::InvalidOptions(_))
            ));
        }
    }

    #[test]
    fn nonfinite_or_unexpected_results_are_rejected_without_state_change() {
        let mut session = RootSession::new(Method::BrentDekker, 0.0, 2.0, precise()).unwrap();
        assert!(matches!(
            session.tell(0.0, -2.0),
            Err(RootError::NoPendingEvaluation)
        ));
        assert_eq!(session.ask().unwrap(), Some(0.0));
        let original = session.clone();
        for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert!(matches!(
                session.tell(0.0, value),
                Err(RootError::NonFiniteValue { .. })
            ));
            assert_eq!(session, original);
        }
        assert!(matches!(
            session.tell(1.0, -1.0),
            Err(RootError::UnexpectedPoint { .. })
        ));
        assert_eq!(session, original);
        assert_eq!(session.ask().unwrap(), Some(0.0));
        session.tell(0.0, -2.0).unwrap();
        session.validate().unwrap();
    }

    #[test]
    fn budgets_count_initial_evaluations_and_interior_iterations_separately() {
        for method in [Method::Bisection, Method::BrentDekker] {
            let options = RootOptions {
                max_evaluations: 1,
                ..precise()
            };
            let report = solve(method, 0.0, 2.0, options, |x| Ok(x * x - 2.0)).unwrap();
            assert_eq!(report.stop_reason, Some(StopReason::MaxEvaluations));
            assert_eq!((report.evaluations, report.iterations), (1, 0));
            let options = RootOptions {
                max_iterations: 1,
                ..precise()
            };
            let report = solve(method, 0.0, 2.0, options, |x| Ok(x * x - 2.0)).unwrap();
            assert_eq!(report.stop_reason, Some(StopReason::MaxIterations));
            assert_eq!((report.evaluations, report.iterations), (3, 1));
        }
    }

    #[test]
    fn solver_failure_is_an_error_not_a_function_value() {
        let result = solve(Method::Bisection, 0.0, 2.0, precise(), |_| {
            Err("solver failed".into())
        });
        assert_eq!(
            result,
            Err(RootError::EvaluationFailed("solver failed".into()))
        );
    }

    #[test]
    fn manual_serialization_roundtrip_reproduces_automatic_transcript() {
        for method in [Method::Bisection, Method::BrentDekker] {
            let mut session = RootSession::new(method, 0.0, 2.0, precise()).unwrap();
            while let Some(x) = session.ask().unwrap() {
                session.validate().unwrap();
                let saved = serde_json::to_string(&session).unwrap();
                let mut restored: RootSession = serde_json::from_str(&saved).unwrap();
                restored.validate().unwrap();
                assert_eq!(restored.ask().unwrap(), Some(x));
                restored.tell(x, x * x - 2.0).unwrap();
                restored.validate().unwrap();
                session = restored;
            }
            let reference = run(method, |x| x * x - 2.0, 0.0, 2.0);
            assert_eq!(session.report(), reference);
        }
    }

    #[test]
    fn saved_state_corruption_is_detected_by_replay() {
        let mut session = RootSession::new(Method::Bisection, 0.0, 2.0, precise()).unwrap();
        session.ask().unwrap();
        session.tell(0.0, -2.0).unwrap();
        session.validate().unwrap();
        let mut changed_count = session.clone();
        changed_count.evaluations = 10;
        assert!(changed_count.validate().is_err());
        let mut changed_history = session.clone();
        changed_history.history[0].iteration = 1;
        assert!(changed_history.validate().is_err());
        session.ask().unwrap();
        session.pending.as_mut().unwrap().x = 1.0;
        assert!(session.validate().is_err());
    }

    #[test]
    fn cancellation_clears_pending_and_is_serializable() {
        let mut session = RootSession::new(Method::BrentDekker, 0.0, 2.0, precise()).unwrap();
        session.ask().unwrap();
        session.cancel();
        assert!(session.is_finished());
        assert_eq!(session.ask().unwrap(), None);
        assert_eq!(session.report().stop_reason, Some(StopReason::Cancelled));
        session.validate().unwrap();
    }
}
