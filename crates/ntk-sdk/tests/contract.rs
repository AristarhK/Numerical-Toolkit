use ntk_sdk::execute_json;
use serde_json::{json, Value};

fn call(request: Value) -> Value {
    serde_json::from_str(&execute_json(&serde_json::to_vec(&request).unwrap())).unwrap()
}

#[test]
fn api_v1_preserves_study_shape_and_rejects_bad_requests() {
    let v = call(
        json!({"version":1,"op":"study","job":{"kind":"integrate","method":"simpson","nodes":[[0,0],[1,1],[2,4]]}}),
    );
    assert_eq!(v["version"], 1);
    assert_eq!(v["ok"], true);
    assert_eq!(v["result"]["complete"], true);
    assert!(
        (v["result"]["report"]["report"]["integral"]
            .as_f64()
            .unwrap()
            - 8. / 3.)
            .abs()
            < 1e-14
    );
    for input in [&b"[1]"[..], b"{", b"42", &[255u8]] {
        let v: Value = serde_json::from_str(&execute_json(input)).unwrap();
        assert_eq!(v["error"]["code"], "invalid_request");
    }
    for (req, code) in [
        (json!({"version":2}), "unsupported_version"),
        (json!({"version":1,"op":"unregistered"}), "invalid_request"),
        (
            json!({"version":1,"op":"study","job":{},"misspelling":1}),
            "invalid_request",
        ),
        (
            json!({"version":1,"op":"study","job":{"kind":"missing"}}),
            "calculation_error",
        ),
    ] {
        assert_eq!(call(req)["error"]["code"], code);
    }
}

#[test]
fn root_transcript_survives_serialization_and_rejects_wrong_answers() {
    let start = call(json!({"version":1,"op":"root_start","method":"brent_dekker","bounds":[1,2]}));
    let mut step = start["result"].clone();
    assert_eq!(step["next"], 1.);
    let invalid = call(json!({"version":1,"op":"root_tell","state":step["state"],"x":2,"value":2}));
    assert_eq!(invalid["error"]["code"], "calculation_error");
    let mut broken = step["state"].clone();
    broken["evaluations"] = json!(7);
    assert_eq!(
        call(json!({"version":1,"op":"root_tell","state":broken,"x":1,"value":-1}))["ok"],
        false
    );
    while let Some(x) = step["next"].as_f64() {
        let v =
            call(json!({"version":1,"op":"root_tell","state":step["state"],"x":x,"value":x*x-2.}));
        assert_eq!(v["ok"], true, "{v}");
        step = v["result"].clone();
    }
    assert!((step["report"]["root"].as_f64().unwrap() - 2f64.sqrt()).abs() < 1e-8);
}
