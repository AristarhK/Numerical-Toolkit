//! Built-in analytic test adapter. This is synthetic data, not COMSOL/ANSYS output.
#![forbid(unsafe_code)]

pub mod batch;
pub mod mesh;

use std::{collections::BTreeMap, time::Instant};

use ntk_core::{
    ConvergenceInfo, EvaluationRequest, EvaluationResult, EvaluationStatus, Quantity, Solver,
    SolverCapabilities, SolverError,
};

pub const HEATER_TARGET_C: f64 = 500.0;
pub const HEATER_MODEL_ID: &str = "analytic-heater-v1";
pub const HEATER_MODEL_HASH: &str = "T=20+12*P-0.04*P^2;P:kW;T:degC;v1";

/// Synthetic monotone heater model on 1..=100 kW: T(P) = 20 + 12P - 0.04P² °C.
#[derive(Debug, Default)]
pub struct AnalyticHeater;

pub fn heater_request(power: f64) -> EvaluationRequest {
    EvaluationRequest {
        parameters: BTreeMap::from([("P".into(), Quantity::new(power, "kW"))]),
        model_id: HEATER_MODEL_ID.into(),
        model_hash: HEATER_MODEL_HASH.into(),
        requested_accuracy: None,
        study: serde_json::json!({}),
        time_limit_ms: None,
        requested_outputs: vec!["T".into()],
    }
}

/// Independent analytical reference for the root in the physical interval.
pub fn heater_reference_power() -> f64 {
    // Rationalized quadratic formula avoids subtractive cancellation.
    960.0 / (12.0 + (144.0_f64 - 4.0 * 0.04 * 480.0).sqrt())
}

impl Solver for AnalyticHeater {
    fn capabilities(&self) -> SolverCapabilities {
        SolverCapabilities {
            name: "NTK synthetic analytic heater (not a physical solver)".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            supports_batch: false,
            supports_cancellation: false,
        }
    }

    fn validate(&self, request: &EvaluationRequest) -> Result<(), SolverError> {
        request.validate()?;
        if request.model_id != HEATER_MODEL_ID || request.model_hash != HEATER_MODEL_HASH {
            return Err(SolverError::Validation(
                "unsupported analytic heater model identity".into(),
            ));
        }
        if request.study != heater_request(1.0).study {
            return Err(SolverError::Validation(
                "unsupported analytic heater study configuration".into(),
            ));
        }
        if request.parameters.len() != 1 {
            return Err(SolverError::Validation(
                "analytic heater accepts only parameter P".into(),
            ));
        }
        let power = request
            .parameters
            .get("P")
            .ok_or_else(|| SolverError::Validation("missing power P".into()))?;
        if power.unit != "kW" || !(1.0..=100.0).contains(&power.value) {
            return Err(SolverError::Validation(
                "P must be in [1,100] with unit kW".into(),
            ));
        }
        if request.requested_outputs != ["T"] {
            return Err(SolverError::Validation(
                "analytic heater provides only output T in degC".into(),
            ));
        }
        Ok(())
    }

    fn evaluate(&mut self, request: &EvaluationRequest) -> Result<EvaluationResult, SolverError> {
        self.validate(request)?;
        let started = Instant::now();
        let power = request.parameters["P"].value;
        let temperature = 20.0 + 12.0 * power - 0.04 * power * power;
        let result = EvaluationResult {
            inputs: request.parameters.clone(),
            outputs: BTreeMap::from([("T".into(), Quantity::new(temperature, "degC"))]),
            status: EvaluationStatus::Succeeded,
            elapsed_ms: started.elapsed().as_millis().try_into().unwrap_or(u64::MAX),
            convergence: ConvergenceInfo {
                converged: true,
                residual: None,
                iterations: None,
            },
            diagnostics: vec![
                "SYNTHETIC analytical demonstration; no external engineering solver was run".into(),
            ],
            metadata: BTreeMap::from([
                ("adapter".into(), "ntk-analytic-heater".into()),
                ("adapter_version".into(), env!("CARGO_PKG_VERSION").into()),
                ("model_hash".into(), HEATER_MODEL_HASH.into()),
                ("synthetic".into(), "true".into()),
            ]),
        };
        result.validate_for(request)?;
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn analytical_reference_meets_temperature_target() {
        let power = heater_reference_power();
        assert!((1.0..=100.0).contains(&power));
        let result = AnalyticHeater.evaluate(&heater_request(power)).unwrap();
        assert!((result.outputs["T"].value - HEATER_TARGET_C).abs() < 1e-12);
        assert_eq!(result.outputs["T"].unit, "degC");
        assert_eq!(result.metadata["synthetic"], "true");
    }

    #[test]
    fn endpoint_temperatures_bracket_target() {
        let low = AnalyticHeater.evaluate(&heater_request(1.0)).unwrap();
        let high = AnalyticHeater.evaluate(&heater_request(100.0)).unwrap();
        assert!(low.outputs["T"].value < HEATER_TARGET_C);
        assert!(high.outputs["T"].value > HEATER_TARGET_C);
    }

    #[test]
    fn rejects_nonfinite_out_of_range_and_wrong_unit() {
        for power in [f64::NAN, f64::INFINITY, 0.0, 100.1] {
            assert!(AnalyticHeater.evaluate(&heater_request(power)).is_err());
        }
        let mut request = heater_request(10.0);
        request.parameters.get_mut("P").unwrap().unit = "W".into();
        assert!(AnalyticHeater.evaluate(&request).is_err());
    }

    #[test]
    fn rejects_changed_model_or_study_or_outputs() {
        let valid = heater_request(20.0);
        let mut request = valid.clone();
        request.model_hash.push('!');
        assert!(AnalyticHeater.validate(&request).is_err());
        let mut request = valid.clone();
        request.study = serde_json::json!({"unsupported": true});
        assert!(AnalyticHeater.validate(&request).is_err());
        let mut request = valid;
        request.requested_outputs = vec!["unknown".into()];
        assert!(AnalyticHeater.validate(&request).is_err());
    }
}
