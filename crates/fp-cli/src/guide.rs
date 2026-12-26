use crate::args::{Cli, DEMOS, Schema};
use clap::CommandFactory;
use franken_people::*;
use serde_json::{Value, json};

pub(crate) const VERSION: &str = env!("CARGO_PKG_VERSION");
pub(crate) const WIRE: &str = "frankenpeople.cli/1";

/// Commit of the program in a few characters.
pub(crate) fn revision() -> String {
    program().source.short()
}

pub(crate) fn capabilities() -> Value {
    let args = Cli::command();
    let commands = args
        .get_subcommands()
        .map(|c| {
            json!({
                "name":c.get_name(),
                "about":c.get_about().map(ToString::to_string),
                "options":c.get_arguments().filter_map(|f|f.get_long()).collect::<Vec<_>>()
            })
        })
        .collect::<Vec<_>>();
    json!({
        "tool":"people","version":VERSION,"schema":WIRE,"commands":commands,
        "examples":[EXAMPLE_ADULT,EXAMPLE_CHILD,EXAMPLE_MUSCULAR],"poses":POSES,"motions":CLIPS,
        "exports":["json","obj","glb"],"units":{"length":"m","mass":"kg","time":"s","angle":"deg","force":"N"},
        "axes":"right handed. +X left, -Y front, +Z up. glTF maps to [X,Z,-Y].",
        "sites":{"schema":"frankenpeople.sites/1","angle":"rad","frame":"body_world_x_left_y_posterior_z_up",
            "addresses":["capture","saved","inverse"],
            "targets":["collider","full_weights","four_weights","person"],
            "unmapped":["light","medium","clothing"],"limits":{"sites":64,"site_samples":8192,"alternatives":16384}},
        "limits":{"keys":MAX_KEYS,"samples":MAX_SAMPLES,"description_bytes":MAX_DESCRIPTION_BYTES,"json_bytes":MAX_INPUT_BYTES,"note_utf8_bytes":MAX_NOTE_BYTES},
        "exits":{"0":"success","2":"usage or invalid input","3":"infeasible or outside model","4":"file, asset or database failure","5":"missing record or conflict","6":"cancelled","70":"internal failure"},
        "persistence":"explicit local FrankenSQLite only","network":false,
        "qualifications":{"pose":"bounded kinematics","mass":"uniform density proxy","body_fat":"requested budget and shape heuristic","injury_prediction":false},
        "start":["people doctor --json","people inspect --example adult --json","people animate --example adult -o squat.glb --dry-run --json"]
    })
}

pub(crate) fn guide() -> Value {
    json!({"examples":DEMOS,"workflow":[
        "Use capabilities, schema and limits for machine-readable discovery.",
        "Pass one description, one example, one set of typed flags or --input. Use --input - for an upstream JSON object.",
        "Use --select /request with parse or load to get the normalized request. Use --select /person/id with inspect for identity.",
        "Inspect fit warnings before using a model. A height median or shape prior remains an estimate.",
        "Generate a new artifact with -o and its extension. Existing files are preserved. Use --dry-run for preflight.",
        "Use --json. Read one object on stdout on success, one error object on stderr on failure. Branch on error.code.",
        "Turnout support plants both feet. Supply symmetric knee and turnout angles. The solver owns the hip and ankle. See peak_left_foot_travel_from_start_m for movement within the clip.",
        "Use people reach for a hand target in metres. An unreachable error names the closest point. Pass --nearest to accept it.",
        "Use --pinch right=index to close a thumb on a finger. With people reach, --site pinch takes the held point to the target.",
        "Use people sites --sites FILE to capture at the first sample. Replay trace.site as saved, or trace.mapping as inverse on the same fit and target. Check alternatives and mapping.coverage before acting.",
        "Use people loads for forces and joint moments. Read unsupported_samples first. Those samples need a contact the model does not have.",
        "Use people muscles for leg muscle paths, moment arms and greatest still force. Read missing and not_drawn before using a joint moment.",
        "Use people strength for the greatest joint torque by angle, speed, age and sex. Read assumes and not_tested before comparing it with the moments of people loads.",
        "Retry a joint_limit only after checking limits. Use a new path after already_exists.",
        "Store requests with save and --db. The database and output files contain sensitive body measurements. Keep them private."
    ],"trial_failure":"people pose --example adult --set left.knee=-10 --json",
    "repair":"people pose --example adult --set left.knee=40 --json",
    "capabilities":capabilities()})
}

fn number(min: f64, max: f64) -> Value {
    json!({"type":"number","minimum":min,"maximum":max})
}
fn optional(min: f64, max: f64) -> Value {
    json!({"anyOf":[number(min,max),{"type":"null"}]})
}

pub(crate) fn schema(kind: Schema) -> Value {
    let mut props = serde_json::Map::new();
    for ctrl in controls() {
        props.insert(ctrl.name.clone(), number(ctrl.min_deg, ctrl.max_deg));
    }
    let mut face = serde_json::Map::new();
    for action in face_actions() {
        face.insert(action.name.clone(), number(0., 1.));
    }
    let pose = json!({"type":"object","additionalProperties":false,"properties":{
        "support":{"enum":["both","turnout","left","right","free"]},
        "translation_m":{"type":"array","minItems":3,"maxItems":3,"items":number(-1000.,1000.)},
        "rotation_xyzw":{"type":"array","minItems":4,"maxItems":4,"items":number(-1.,1.)},
        "angles_deg":{"type":"object","additionalProperties":false,"properties":props},
        "expression":{"type":"object","additionalProperties":false,"properties":face},
        "breath_l":number(0.,3.)
    }});
    let mut shape = serde_json::Map::new();
    for field in [
        "arms",
        "shoulders",
        "chest",
        "waist",
        "hips",
        "thigh",
        "calf",
        "neck",
        "torso",
    ] {
        shape.insert(field.to_string(), number(-1., 1.));
    }
    let mut data = match kind {
        Schema::Request => json!({"type":"object","additionalProperties":false,
            "required":["sex","age_years","mass_kg"],
            "properties":{
                "sex":{"enum":["male","female"]},
                "age_years":number(2.,110.),"mass_kg":number(5.,350.),
                "height_m":optional(0.55,2.65),"body_fat_percent":optional(0.5,75.),
                "muscularity":optional(0.,1.),"legs":{"enum":["short","average","long"]},
                "build":{"type":"object","properties":shape,"additionalProperties":false},
                "face":{"type":"integer","minimum":0,"maximum":u32::MAX}
            },
            "if":{"properties":{"age_years":{"exclusiveMinimum":5}}},
            "then":{"required":["height_m"],"properties":{"height_m":{"type":"number"}}},
            "examples":[{"sex":"female","age_years":3.5,"mass_kg":17.009713875},{"sex":"male","age_years":34.,"height_m":1.8034,"mass_kg":83.91458845,"body_fat_percent":12.,"legs":"long"}]
        }),
        Schema::Pose => pose,
        Schema::Clip => {
            let triple =
                json!({"type":"array","minItems":3,"maxItems":3,"items":number(-1000.,1000.)});
            let goal = json!({"type":"object","additionalProperties":false,"required":["side","target_m"],
                "properties":{"side":{"enum":["left","right"]},"target_m":triple,
                    "site":{"enum":["palm","wrist","index","pinch"]},"palm":triple,"elbow":triple}});
            json!({"type":"object","additionalProperties":false,"required":["keys"],
            "properties":{"keys":{"type":"array","minItems":2,"maxItems":MAX_KEYS,"items":{
                "type":"object","additionalProperties":false,"required":["time_s","pose"],
                "properties":{"time_s":number(0.,120.),"pose":pose}
            }},"easing":{"enum":["smooth","linear"]},
            "holds":{"type":"array","items":{
                "type":"object","additionalProperties":false,"required":["goals"],
                "properties":{"goals":{"type":"array","minItems":1,"maxItems":2,"items":goal},
                    "from_s":number(0.,120.),"to_s":optional(0.,120.),"blend_s":number(0.,120.)}
            }},"balance":{"type":"boolean"},
            "alive":{"type":"object","additionalProperties":false,"required":["seed"],"properties":{
                "seed":{"type":"integer","minimum":0,"maximum":u64::MAX},"shifts":{"type":"boolean"},
                "sway":number(0.,5.),"breaths_per_min":optional(0.,60.)}},
            "look":{"type":"object","additionalProperties":false,"required":["seed"],"properties":{
                "seed":{"type":"integer","minimum":0,"maximum":u64::MAX},
                "at_m":{"anyOf":[triple,{"type":"null"}]},
                "wander":number(0.,2.),"blinks_per_min":number(0.,40.)}},
            "note":{"type":"string","maxLength":MAX_NOTE_BYTES,"x-maxUtf8Bytes":MAX_NOTE_BYTES,
            "description":"Up to 2000 UTF-8 bytes after JSON escape decoding. Travels in asset.extras.note with the sampled clip."}},
            "description":"Begin at zero. Separate times by at least 1 ms. Support mode must be constant. Each key describes a complete pose. Smooth easing stops at every key. A hold keeps hands on fixed targets and eases onto them over blend_s. Balance leans the ankles, hips and trunk to keep the weight over both planted feet. Alive lets a stand sway, breathe and shift its weight. Look lets the eyes wander and blink in any clip."})
        }
    };
    data["$schema"] = json!("https://json-schema.org/draft/2020-12/schema");
    data
}

pub(crate) fn doctor() -> Result<Value> {
    let mut reports = Vec::new();
    for text in [EXAMPLE_ADULT, EXAMPLE_CHILD] {
        let b = Body::fit(&parse(text)?)?;
        let (_, motion) = Clip::preset("squat", 2.5)?.sample(&b, 12)?;
        reports.push(json!({"id":b.person().id,"fit":b.report(),"max_foot_drift_m":motion.peak_left_foot_drift_m.max(motion.peak_right_foot_drift_m)}));
    }
    Ok(
        json!({"tool":"people","version":VERSION,"model":MODEL_VERSION,"basis_sha256":BASIS_SHA256,
        "runtime":"asupersync","store":"fsqlite","math":"f3d-math","contact":"fs-biomech",
        "verified":"embedded model, subject fitting and squat sampling","reports":reports}),
    )
}
