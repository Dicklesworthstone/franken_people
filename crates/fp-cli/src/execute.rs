use crate::{
    args::{Action, Cli, Export},
    artifact::{checkpoint, destination, output, publish},
    guide,
    input::read,
    mechanics,
    store::Store,
};
use asupersync::Cx;
use franken_people::{biomechanics::*, pulse::Pulse, *};
use serde_json::{Value, json};

impl Export {
    pub(crate) fn document(&self) -> Result<Document> {
        let mut d = self.subject.document()?;
        let mut style = json!(d.appearance);
        for (k, val) in [
            ("hair", &self.hair),
            ("tone", &self.tone),
            ("adult", &self.adult),
        ] {
            if let Some(v) = val {
                style[k] = json!(v);
            }
        }
        d.appearance = serde_json::from_value(style).map_err(Error::json)?;
        Ok(d)
    }
}

fn static_figure(
    cx: &Cx,
    export: &Export,
    posture: Option<&crate::args::Posture>,
    dry: bool,
) -> Result<Value> {
    let input = export.document()?;
    let pose = match posture {
        Some(p) => p.evaluate(&input)?,
        None => input.initial_pose()?,
    };
    let body = input.body()?;
    checkpoint(cx)?;
    let frame = body.pose(&pose)?;
    let drift = frame.contact_drift_m(&body)?;
    let sunk = body.ground_penetration_m(&frame)?;
    let touches = posture
        .map_or(Ok(Vec::new()), |p| p.pinches())?
        .into_iter()
        .map(|(side, pinch)| body.touch(&frame, side, pinch))
        .collect::<Result<Vec<_>>>()?;
    let doc = json!({"schema":SUBJECT_SCHEMA,"request":body.person().request,"pose":pose,"appearance":body.appearance(),"model":MODEL_VERSION,"basis_sha256":BASIS_SHA256});
    let artifact = output(cx, export, &body, &[Sample { time_s: 0., frame }], doc, dry)?;
    let mut data = json!({"person":body.person(),"fit":body.report(),"appearance":body.appearance(),"pose":pose,"foot_drift_m":drift,"ground_penetration_m":sunk,"artifact":artifact});
    if !touches.is_empty() {
        data["pinch"] = json!(touches);
    }
    Ok(data)
}

pub(crate) fn execute(cli: &Cli, cx: &Cx) -> Result<(&'static str, Value)> {
    checkpoint(cx)?;
    if cli.robot_triage {
        return Ok(("capabilities", guide::capabilities()));
    }
    let dry = cli.dry_run;
    let Some(command) = &cli.action else {
        return Ok(("capabilities", guide::capabilities()));
    };
    let file = match command {
        Action::Create(e)
        | Action::Portrait { export: e, .. }
        | Action::Animate { export: e, .. }
        | Action::Reach { export: e, .. }
        | Action::Pose { export: e, .. } => e.out.as_deref(),
        Action::Anatomy(a) => a.out.as_deref(),
        _ => None,
    };
    let saves = file.is_some() || matches!(command, Action::Save { .. });
    if cli.select.is_some() && !dry && saves {
        return Err(Error::new(
            "usage",
            "A field selector cannot accompany publication",
            "Select fields in a read command or pass --dry-run first.",
        ));
    }
    // A detailed person can take minutes. Say at once that nothing can be written there.
    if let Some(path) = file {
        destination(path)?;
    }
    Ok(match command {
        Action::Version => (
            "version",
            json!({"version":guide::VERSION,"schema":guide::WIRE,"program":program(),"assets":{
                "body":BASIS_SHA256,"portrait":portrait::PORTRAIT_SHA256,"anatomy":atlas::ATLAS_SHA256}}),
        ),
        Action::Capabilities => ("capabilities", guide::capabilities()),
        Action::Guide => ("robot-docs", guide::guide()),
        Action::Doctor => ("doctor", guide::doctor()?),
        Action::Schema { kind } => ("schema", guide::schema(*kind)),
        Action::Presets => (
            "presets",
            json!({"poses":POSES,"motions":CLIPS,"examples":{"adult":EXAMPLE_ADULT,"child":EXAMPLE_CHILD,"woman":"26y woman 165cm 60kg","boy":"8y boy 128cm 26kg","muscular":EXAMPLE_MUSCULAR}}),
        ),
        Action::Limits => (
            "limits",
            json!({"units":"deg","controls":controls(),"face":face_actions(),"policy":"Conservative authoring limits. Combined elevation bounds also apply. No individual medical inference."}),
        ),
        Action::Parse(subject) => {
            let (doc, units) = subject.source()?;
            let person = doc.request.resolve()?;
            (
                "parse",
                json!({"source_units":units,"request":person.request,"id":person.id,"height_m":person.height_m,"height_source":person.height_source}),
            )
        }
        Action::Inspect(subject) => {
            let b = subject.body()?;
            ("inspect", json!({"person":b.person(),"fit":b.report()}))
        }
        Action::Measure {
            subject,
            paths,
            section,
            normal,
            preset,
        } => {
            let doc = subject.document()?;
            let b = doc.body()?;
            let data = if section.is_empty() {
                json!(b.measure(*paths)?)
            } else {
                let xyz = |v: &[f64]| -> Result<Point> {
                    v.try_into().map_err(|_| {
                        Error::new(
                            "usage",
                            "Expected exactly three coordinates",
                            "Use --section 0,0,1 --normal 0,0,1.",
                        )
                    })
                };
                let plane = Plane {
                    origin_m: xyz(section)?,
                    normal: if normal.is_empty() {
                        [0., 0., 1.]
                    } else {
                        xyz(normal)?
                    },
                };
                let posed = match preset.as_deref() {
                    Some("saved") => Some(("saved", doc.initial_pose()?)),
                    Some(name) => Some((name, Pose::preset(name)?)),
                    None => None,
                };
                json!(b.section_report(&plane, *paths, posed)?)
            };
            ("measure", data)
        }
        Action::Anatomy(a) => ("anatomy", crate::anatomy::run(a, cx, dry)?),
        Action::Sites {
            subject,
            posture,
            timeline,
            sites,
        } => (
            "sites",
            crate::sites::run(cx, subject, posture, timeline, sites)?,
        ),
        Action::Probe {
            subject,
            posture,
            point,
        } => {
            let (points, tail) = point.as_chunks::<3>();
            if points.is_empty() || !tail.is_empty() || points.len() > 10000 {
                return Err(Error::new(
                    "usage",
                    "Expected 1 to 10000 complete coordinate triples",
                    "Try --point 0,-0.35,1.2 in metres.",
                ));
            }
            let (b, p) = subject.posed(posture)?;
            let collider = b.collider(&b.pose(&p)?)?;
            let contacts = points
                .iter()
                .map(|&x| {
                    checkpoint(cx)?;
                    collider.query(x)
                })
                .collect::<Result<Vec<_>>>()?;
            (
                "probe",
                json!({"id":b.person().id,"pose":p,"axes":"X left, Y posterior, Z up","units":"m","sign":"negative for nonzero winding, positive outside","bounds_m":collider.bounds_m(),"contacts":contacts}),
            )
        }
        Action::Joints {
            subject,
            posture,
            bind,
            name,
        } => {
            let input = subject.document()?;
            let body = input.body()?;
            let (pose, frame) = if *bind {
                (None, body.bind_frame())
            } else {
                let pose = posture.evaluate(&input)?;
                let frame = body.pose(&pose)?;
                (Some(pose), frame)
            };
            let landmarks = match name {
                Some(key) => vec![frame.landmark(&body, key)?],
                None => body
                    .joints()
                    .iter()
                    .map(|j| frame.landmark(&body, &j.name))
                    .collect::<Result<Vec<_>>>()?,
            };
            (
                "joints",
                json!({"id":body.person().id,"axes":"X left, Y posterior, Z up","units":"m",
                    "frame":if *bind {"fitted_bind"} else {"posed"},"pose":pose,"landmarks":landmarks,
                    "model":body.report().model,"basis_sha256":body.report().basis_sha256,
                    "qualification":"Authored rig transforms. Anatomical joint centre uncertainty is unknown."}),
            )
        }
        Action::Create(export) => ("create", static_figure(cx, export, None, dry)?),
        Action::Portrait {
            export,
            posture,
            timeline,
            look_at,
        } => {
            if export.detail.is_some() {
                return Err(Error::new(
                    "usage",
                    "A portrait always shows the detailed head",
                    "Use people pose or people animate with --detail person for the whole figure.",
                ));
            }
            let input = export.document()?;
            let moving = timeline.given() || (input.clip.is_some() && !posture.given());
            let target = if look_at.is_empty() {
                None
            } else if moving {
                return Err(Error::new(
                    "usage",
                    "A moving portrait cannot take --look-at",
                    "Use look.at_m in the clip, or choose a single pose.",
                ));
            } else {
                Some(mechanics::triple(look_at, "--look-at")?)
            };
            let mut pose = posture.evaluate(&input)?;
            let body = input.body()?;
            let (samples, motion) = if moving {
                let (samples, report) =
                    mechanics::portrait_motion(cx, &input, &body, posture, timeline)?;
                (samples, json!(report))
            } else {
                if let Some(at_m) = target {
                    pose = body.look_at(&pose, at_m)?;
                }
                let frame = body.pose(&pose)?;
                (vec![Sample { time_s: 0., frame }], Value::Null)
            };
            let artifact = if let Some(path) = export.out.as_deref() {
                if !path
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("glb"))
                {
                    return Err(Error::new(
                        "invalid_format",
                        "A portrait needs a GLB file",
                        "Use people portrait --example adult -o face.glb.",
                    ));
                }
                checkpoint(cx)?;
                let data = body.portrait_glb(&samples)?;
                publish(cx, path, &data, dry)?
            } else {
                Value::Null
            };
            let mut data = json!({"person":body.person(),"appearance":body.appearance(),"artifact":artifact,
                "portrait_sha256":portrait::PORTRAIT_SHA256,"detail":"head_and_neck","qualification":"appearance study"});
            if motion.is_null() {
                data["pose"] = json!(pose);
                if let Some(at_m) = target {
                    data["look_at_m"] = json!(at_m);
                }
            } else {
                data["motion"] = motion;
                franken_people::add_playback(&mut data, &samples)?;
            }
            ("portrait", data)
        }
        Action::Pose { export, posture } => {
            ("pose", static_figure(cx, export, Some(posture), dry)?)
        }
        Action::Animate {
            export,
            timeline,
            verify_sole_hold,
        } => (
            "animate",
            mechanics::animate(cx, export, timeline, *verify_sole_hold, dry)?,
        ),
        Action::Reach {
            export,
            posture,
            reach,
        } => ("reach", mechanics::reach(cx, export, posture, reach, dry)?),
        Action::Mass { subject, segment } => ("mass", mechanics::mass(subject, segment)?),
        Action::Balance { subject, posture } => ("balance", mechanics::balance(subject, posture)?),
        Action::Muscles {
            subject,
            posture,
            sweep,
        } => (
            "muscles",
            mechanics::muscles(subject, posture, sweep.as_deref())?,
        ),
        Action::Strength {
            subject,
            action,
            angle,
            speed,
        } => (
            "strength",
            mechanics::strengths(subject, action, angle, speed)?,
        ),
        Action::Loads(l) => ("loads", mechanics::loads(cx, l)?),
        Action::Breathe { phrase } => {
            let segments: Vec<BreathSegment> = match phrase {
                Some(path) => read(path)?,
                None => PHRASE.to_vec(),
            };
            ("breathe", json!(breathe(&segments)?))
        }
        Action::Finger {
            depth_mm,
            speed_m_s,
        } => ("finger", json!(fingertip(*depth_mm / 1000., *speed_m_s)?)),
        Action::Pulse {
            subject,
            delta_v,
            pulse_ms,
            slack_mm,
            history,
        } => {
            let person = subject.request()?.resolve()?;
            let pulse = Pulse {
                delta_v_m_s: *delta_v,
                pulse_s: *pulse_ms / 1000.,
                slack_m: *slack_mm / 1000.,
                observe_s: 0.45_f64.max(*pulse_ms / 1000. + 0.2),
                ..Pulse::default()
            };
            let mut data = json!(pulse.simulate(person.request.mass_kg)?);
            if !history && let Some(o) = data.as_object_mut() {
                o.remove("history");
            }
            data["id"] = json!(person.id);
            ("pulse", data)
        }
        Action::Save { subject, db } => {
            let person = subject.request()?.resolve()?;
            checkpoint(cx)?;
            let created = if dry {
                None
            } else {
                Some(Store::open(db, true)?.save(&person)?)
            };
            (
                "save",
                json!({"id":person.id,"created":created,"stored":!dry,"backend":"frankensqlite"}),
            )
        }
        Action::Load { db, id } => {
            let p = Store::open(db, false)?.get(id)?;
            let mut result = json!({"request":p.request,"id":p.id,"height_m":p.height_m,"height_source":p.height_source});
            if p.id != *id {
                // Keep the lookup key explicit when an old spelling of zero
                // had its own store entry. Reading does not migrate that row.
                result["stored_id"] = json!(id);
            }
            ("load", result)
        }
        Action::List { db, limit } => (
            "list",
            json!({"ids":Store::open(db,false)?.list(*limit as usize)?,"limit":limit}),
        ),
    })
}
