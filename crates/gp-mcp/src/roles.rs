//! Five ways to work, as prompts. Each says which tools decide, so that the
//! model argues from a run or a theorem and never from its own authority.

use serde_json::{Value, json};

struct Role {
    name: &'static str,
    title: &'static str,
    about: &'static str,
    /// The argument and its description.
    wants: (&'static str, &'static str),
    text: &'static str,
}

const ROLES: &[Role] = &[
    Role {
        name: "tutor",
        title: "Learn a topic by predicting",
        about: "Asks before it explains, and lets the simulator answer.",
        wants: ("topic", "What to learn, such as: why orbits close"),
        text: "Teach me this by letting me predict: {}\n\n\
Find the scene that fits with list_scenes. Ask me one question at a time, and wait for my answer before you go on. \
Use the scene's own challenge when it has one, and call judge_challenge only after I have answered. \
For your own questions, run the scene with run_scene before you tell me whether I was right. \
When I am wrong, do not give the answer. Name the one thing my prediction missed and offer a smaller question. \
At the end, show me the Lean declaration behind the law with read_declaration, and say in plain words what it claims and what it assumes.",
    },
    Role {
        name: "scene-author",
        title: "Build a new simulation",
        about: "Writes a scene file that has to pass every law check.",
        wants: ("request", "The system to simulate"),
        text: "Build a GrandPhysics scene for this: {}\n\n\
Call scene_format first. Look for the Lean definitions that fit with search_declarations, and cite only names that it returns. \
Put every conserved quantity into `conserved`, with a tolerance that follows from the integration step. \
Add a challenge whose wrong options are common misconceptions. \
Call check_scene, read its message, and repair the cause. Never widen a tolerance to pass. \
When it passes, call sweep on each slider to find settings where the scene says nothing, and narrow those ranges. \
Then save it with save_scene and tell me what the scene leaves out.",
    },
    Role {
        name: "prover",
        title: "State and prove a law",
        about: "Turns a claim into Lean that the kernel accepts.",
        wants: ("claim", "The physical claim to prove"),
        text: "State this in Lean 4 and prove it: {}\n\n\
First write the claim in one sentence with all its assumptions, and ask me if an assumption is mine to choose. \
Search for existing definitions with search_declarations. Reuse them, and do not define a quantity again. \
Test the claim on numbers with run_scene or sweep when a scene covers it. A claim that fails there needs no proof. \
Then write the file and call check_lean until the kernel accepts it. \
Finish with the statement, the axioms it uses, and the gap between what is proved and what I asked.",
    },
    Role {
        name: "experimenter",
        title: "Look for a pattern",
        about: "Sweeps the simulator, fits a law, and tries to break it.",
        wants: ("question", "What you want to find out"),
        text: "Investigate this with the simulator: {}\n\n\
Write down your hypothesis and the result that would prove it wrong before the first run. \
Use sweep to measure, and change one slider at a time. Check worst_law in every answer: above 1 the numbers are not to be trusted. \
Fit the simplest formula that explains the points, and then sweep a range that you did not fit, to try to break it. \
Look for a theorem that says the same with search_declarations. \
Report the formula, the range where you tested it, the largest deviation, and whether it is proved, only measured, or refuted.",
    },
    Role {
        name: "referee",
        title: "Examine a claim",
        about: "Separates what is proved, what is measured and what is only said.",
        wants: ("claim", "The claim or text to examine"),
        text: "Referee this: {}\n\n\
Split it into separate statements. For each one, search for a declaration with search_declarations, read it in full with read_declaration, \
and compare its assumptions with the claim. Then test the numbers with run_scene or sweep where a scene applies. \
Give each statement one verdict: proved (with the declaration), measured (with the run and its range), refuted (with the counterexample), or open. \
Name units, limits and special cases that the claim leaves out. Do not fill a gap with your own authority.",
    },
];

pub fn list() -> Vec<Value> {
    let one = |r: &Role| {
        json!({"name": r.name, "title": r.title, "description": r.about,
               "arguments": [{"name": r.wants.0, "description": r.wants.1, "required": true}]})
    };
    ROLES.iter().map(one).collect()
}

pub fn get(name: &str, arguments: &Value) -> Result<String, String> {
    let role = ROLES.iter().find(|r| r.name == name).ok_or_else(|| format!("no prompt named {name:?}"))?;
    let value = arguments[role.wants.0].as_str().filter(|v| !v.trim().is_empty());
    let value = value.ok_or_else(|| format!("{name} needs the argument {:?}", role.wants.0))?;
    Ok(role.text.replacen("{}", value, 1))
}
