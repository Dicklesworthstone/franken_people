//! Gravity on a relaxed or supported person, checked against closed forms and bookkeeping.
use fp_mbd::{Fall, Person, Plan, Start, loose_stand};
use franken_people::{Body, GRAVITY_M_S2, Pose, parse};

const MAN: &str = "28y man 178cm 78kg";
const WOMAN: &str = "34y woman 165cm 60kg";
const GIRL: &str = "8y girl 128cm 26kg";

fn run(who: &str, plan: Plan) -> (f64, Fall) {
    let body = Body::fit(&parse(who).unwrap()).unwrap();
    let mass = body.mass_model().unwrap();
    let person = Person::new(&body, &mass).unwrap();
    let fall = person.fall(&loose_stand().unwrap(), plan).unwrap();
    (mass.segments.iter().map(|s| s.mass_kg).sum(), fall)
}

/// Relaxed limbs settle on the way down, but nothing inside a body can change how its centre of
/// mass falls. What is left of the difference halves with the step.
#[test]
fn a_free_fall_follows_the_closed_form() {
    let error = |step_s| {
        let plan = Plan {
            start: Start::Drop,
            seconds: 0.5,
            height_m: 3.,
            step_s,
            ..Plan::default()
        };
        let (mass, fall) = run(MAN, plan);
        assert_eq!(fall.landing_s, None);
        assert!(fall.rise_j < 0.05, "{}", fall.rise_j);
        let first = &fall.instants[0];
        let mut worst = 0_f64;
        for now in &fall.instants {
            let t = now.time_s;
            let down = -now.momentum_kg_m_s[2];
            assert!(
                (down - mass * GRAVITY_M_S2 * t).abs() < 1e-3 * mass,
                "{t} {down}"
            );
            let fallen = [0., 0., -0.5 * GRAVITY_M_S2 * t * t];
            for ((now, first), fallen) in now.com_m.iter().zip(first.com_m).zip(fallen) {
                worst = worst.max((now - first - fallen).abs());
            }
        }
        worst
    };
    let (coarse, fine) = (error(1e-3), error(5e-4));
    // Of 1.2 m.
    assert!(coarse < 1e-4, "{coarse}");
    assert!(fine < 0.55 * coarse, "{coarse} {fine}");
}

/// What must hold in every run: no energy from nowhere, no joint past its range, and nothing
/// sinks into the ground or into another limb.
fn keeps_the_rules(fall: &Fall) {
    assert!(fall.rise_j < 0.1, "energy rose by {} J", fall.rise_j);
    assert!(
        fall.worst_gain_j < 0.1,
        "a step gained {} J",
        fall.worst_gain_j
    );
    assert!(fall.deepest_mm < 2., "{} mm in the ground", fall.deepest_mm);
    assert!(
        fall.deepest_overlap_mm < 2.,
        "{} mm in a limb",
        fall.deepest_overlap_mm
    );
    for joint in &fall.joints {
        assert!(joint.most <= 1., "{joint:?}");
    }
}

/// Mean push of the ground over the last half second, over body weight.
fn carried(fall: &Fall) -> f64 {
    let end = fall.instants.last().unwrap().time_s;
    let late: Vec<f64> = fall
        .instants
        .iter()
        .filter(|i| i.time_s > end - 0.5)
        .map(|i| i.push)
        .collect();
    late.iter().sum::<f64>() / late.len() as f64
}

/// The clip must lay the rig where the solver put the links. Skin may only go into the ground
/// as far as flesh would flatten.
#[test]
fn a_relaxed_person_slumps_and_the_clip_shows_it() {
    let body = Body::fit(&parse(MAN).unwrap()).unwrap();
    let person = Person::new(&body, &body.mass_model().unwrap()).unwrap();
    let plan = Plan {
        seconds: 3.,
        ..Plan::default()
    };
    let fall = person.fall(&loose_stand().unwrap(), plan).unwrap();
    keeps_the_rules(&fall);
    let (first, end) = (&fall.instants[0], fall.instants.last().unwrap());
    assert!(end.com_m[2] < 0.35 * first.com_m[2], "{:?}", end.com_m);
    assert!((carried(&fall) - 1.).abs() < 0.02, "{}", carried(&fall));

    let (clip, gap) = person.clip(&fall).unwrap();
    assert_eq!(clip.keys.len(), fall.instants.len());
    let note = clip.note.as_ref().unwrap();
    assert!(note.contains("not injury predictions"), "{note}");
    assert_eq!(note, fall.qualification);
    // Follow the solver's warning through the public high-level playback
    // path. Reopen the GLB without consulting the command's report.
    let (samples, _) = clip.sample(&body, plan.fps).unwrap();
    let mut expected = None;
    let mut inspect = |bytes: Vec<u8>| {
        let word = |i| u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap()) as usize;
        assert_eq!(&bytes[..4], b"glTF");
        assert_eq!((word(4), word(8)), (2, bytes.len()));
        assert_eq!(&bytes[16..20], b"JSON");
        let end = 20 + word(12);
        assert_eq!((end % 4, word(end)), (0, bytes.len() - end - 8));
        assert_eq!(&bytes[end + 4..end + 8], b"BIN\0");
        let doc: serde_json::Value = serde_json::from_slice(&bytes[20..end]).unwrap();
        let extras = &doc["asset"]["extras"];
        assert_eq!(extras["note"], fall.qualification);
        let playback = &extras["playback"];
        assert_eq!(playback["scope"], "kinematics_only");
        assert_eq!(playback["source"]["kind"], "bare");
        assert_eq!(playback["fit_id"], body.person().id);
        assert_eq!(playback["inherited_evidence"], false);
        assert_eq!(playback["samples"], samples.len());
        assert_eq!(playback["fps"], plan.fps);
        assert!(extras.get("loads").is_none());
        assert_eq!(expected.get_or_insert_with(|| playback.clone()), playback);
    };
    inspect(body.glb(&samples, franken_people::Weights::Four).unwrap());
    inspect(body.glb(&samples, franken_people::Weights::All).unwrap());
    inspect(body.portrait_glb(&samples).unwrap());
    inspect(body.person_glb(&samples).unwrap());
    assert!(gap.worst_offset.offset_m < 0.08, "{gap:?}");
    assert!(gap.deepest_skin_mm < 30., "{gap:?}");
}

/// The standing preset has straight knees, at the very end of their range. They must not start
/// with a loaded stop that throws the person into the air.
#[test]
fn a_dropped_girl_ends_up_lying_down() {
    let body = Body::fit(&parse(GIRL).unwrap()).unwrap();
    let person = Person::new(&body, &body.mass_model().unwrap()).unwrap();
    let plan = Plan {
        start: Start::Drop,
        seconds: 2.5,
        height_m: 0.3,
        ..Plan::default()
    };
    let fall = person.fall(&Pose::preset("stand").unwrap(), plan).unwrap();
    keeps_the_rules(&fall);
    let (first, end) = (&fall.instants[0], fall.instants.last().unwrap());
    assert!(
        fall.instants
            .iter()
            .all(|i| i.com_m[2] <= first.com_m[2] + 1e-6)
    );
    // Hardly thicker than her chest.
    assert!(end.com_m[2] < 0.13, "{:?}", end.com_m);
    assert!((carried(&fall) - 1.).abs() < 0.02, "{}", carried(&fall));
}

#[test]
fn supported_joints_keep_a_person_standing() {
    let plan = Plan {
        start: Start::Stand,
        seconds: 1.5,
        ..Plan::default()
    };
    let (_, stand) = run(WOMAN, plan);
    keeps_the_rules(&stand);
    let lost = stand.instants[0].com_m[2] - stand.instants.last().unwrap().com_m[2];
    assert!(lost < 0.01, "{lost}");
    assert!((carried(&stand) - 1.).abs() < 0.01, "{}", carried(&stand));
}

#[test]
fn half_the_step_lands_at_the_same_time() {
    let landing = |step_s| {
        let plan = Plan {
            start: Start::Drop,
            seconds: 0.35,
            height_m: 0.4,
            step_s,
            ..Plan::default()
        };
        run(MAN, plan).1.landing_s.unwrap()
    };
    let (coarse, fine) = (landing(1e-3), landing(5e-4));
    assert!((coarse - fine).abs() < 0.01 * fine, "{coarse} {fine}");
}
