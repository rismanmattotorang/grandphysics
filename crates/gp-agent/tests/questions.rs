//! The known answers of the question set agree with the simulator and the library.

use serde_json::Value;
use std::collections::HashSet;

#[test]
fn known_answers_agree_with_the_simulator() {
    let all: Vec<Value> = serde_json::from_str(include_str!("../eval/questions.json")).unwrap();
    let ids: HashSet<&str> = all.iter().map(|q| q["id"].as_str().unwrap()).collect();
    assert_eq!(ids.len(), all.len());
    let mut wrong = vec![];
    for q in &all {
        let Some(f) = q["formula"].as_str() else { continue };
        let want = gp_sim::dsl::calculate(f).unwrap().last().unwrap().1;
        let s = &q["scene"];
        if s.is_null() {
            continue;
        }
        let params = serde_json::from_value(s["params"].clone()).unwrap();
        let t = s["t"].as_f64().unwrap();
        let run = gp_sim::sample(gp_sim::Source::Id(s["id"].as_str().unwrap()), &params, t).unwrap();
        let reading = s["reading"].as_str().unwrap();
        let got = run.readouts.iter().find(|r| r.label == reading).unwrap_or_else(|| panic!("{reading}")).value;
        let got = if s["percent"] == true { got / 100.0 } else { got };
        // The tolerance of the grader, so that a right reading is graded as right.
        if ((got - want) / want).abs() > q["tolerance"].as_f64().unwrap() {
            wrong.push(format!("{} {reading}: simulator {got}, formula {want}", q["id"]));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
