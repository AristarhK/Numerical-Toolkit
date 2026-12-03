use anyhow::Result;
use ntk_optimize::{
    pareto::{nsga2, Constraint, Objective, Problem, Variable},
    Goal,
};
use std::collections::BTreeMap;

#[test]
fn integer_and_continuous_variables_respect_max_goal_and_constraints() -> Result<()> {
    let problem = Problem {
        variables: BTreeMap::from([
            (
                "x".into(),
                Variable {
                    bounds: [0., 3.],
                    integer: false,
                },
            ),
            (
                "n".into(),
                Variable {
                    bounds: [0.3, 4.7],
                    integer: true,
                },
            ),
        ]),
        objectives: vec![
            Objective {
                output: "gain".into(),
                goal: Goal::Maximize,
            },
            Objective {
                output: "cost".into(),
                goal: Goal::Minimize,
            },
        ],
        constraints: vec![Constraint {
            output: "load".into(),
            lower: None,
            upper: Some(4.),
            scale: 1.,
        }],
    };
    let mut measured = Vec::new();
    let report = nsga2(&problem, 24, 107, 42, |p| {
        let n = p["n"];
        let x = p["x"];
        assert!(n.fract() == 0. && (1. ..=4.).contains(&n));
        let out = BTreeMap::from([
            ("load".into(), x + n),
            ("gain".into(), x + 2. * n),
            ("cost".into(), x * x + n),
        ]);
        measured.push(out.clone());
        Ok(out)
    })?;
    assert_eq!(measured.len(), 107);
    assert!(!report.front.is_empty());
    for a in &report.front {
        assert!(a.feasible && a.outputs["load"] <= 4. && measured.contains(&a.outputs));
        assert!(!report
            .front
            .iter()
            .any(|b| b.outputs["gain"] >= a.outputs["gain"]
                && b.outputs["cost"] <= a.outputs["cost"]
                && (b.outputs["gain"] > a.outputs["gain"]
                    || b.outputs["cost"] < a.outputs["cost"])));
    }
    Ok(())
}
