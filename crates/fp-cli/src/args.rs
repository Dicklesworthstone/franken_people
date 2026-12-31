use clap::{Args, Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

pub(crate) const DEMOS: &str = r#"Examples

  people create "34 year old male, height 5'11, weight 185 pounds, 12% body fat, long legs" -o adult.glb
  people inspect "3.5 year old girl weighing 37.5 pounds and normal height" --json
  people portrait --example adult -o head.glb
  people create --example muscular -o muscular.glb
  people pose --example adult --preset seated --set left.knee=95 -o seated.glb
  people pose --example adult --pinch right=index -o pinch.glb
  people animate --example adult --motion squat --fps 24 --seconds 2.5 -o squat.glb
  people animate --example woman --motion walk --speed 1.3 -o walk.glb
  people reach --example adult --left 0.2,-0.4,1.2 -o reach.glb
  people loads --example adult --motion squat --carry both=10 --json
  people parse "26y woman 165cm 60kg" --json | people create --input - -o person.json
  people limits --json

Lengths in metres and masses in kg in JSON. Text quantities require units.
New files only. No network access or automatic subject storage.
Use people robot-docs for workflow examples and people schema for input formats."#;

#[derive(Parser)]
#[command(name="people",version,disable_help_subcommand=false,after_long_help=DEMOS,after_help=DEMOS,
    about="Fit, pose and animate a human body. Inspect joints, loads and provenance offline.")]
pub(crate) struct Cli {
    #[command(subcommand)]
    pub action: Option<Action>,
    /// One stable JSON object. Failures use stderr with a nonzero exit.
    #[arg(long, global = true, visible_alias = "robot")]
    pub json: bool,
    /// JSON pointer under data. Use /person/id on inspect or /id on parse and load.
    #[arg(long, global = true, value_name = "POINTER")]
    pub select: Option<String>,
    /// Show discovery and next steps in JSON without running a job.
    #[arg(long, global = true)]
    pub robot_triage: bool,
    /// Validate and compute the result without publishing a file or writing a database.
    #[arg(long, global = true)]
    pub dry_run: bool,
}

#[derive(Subcommand)]
pub(crate) enum Action {
    /// Discover commands, bounds, output formats, version and qualifications.
    #[command(visible_alias = "discover")]
    Capabilities,
    /// Learn by example, including pipes, validation failures and exit codes.
    #[command(name = "robot-docs", visible_alias = "guide")]
    Guide,
    /// Print JSON Schema for a request, pose or keyframe clip.
    Schema {
        #[arg(default_value = "request", value_enum)]
        kind: Schema,
    },
    /// Verify the embedded shape digest and fit the two documented examples.
    #[command(visible_alias = "check")]
    Doctor,
    /// Normalize a description into a reusable SI request. Does not generate geometry.
    Parse(Subject),
    /// Fit a body. Write a reusable JSON request, rigged GLB or posed OBJ.
    #[command(visible_aliases=["generate","make"])]
    Create(Export),
    /// Export the detailed head study with procedural materials as a GLB.
    #[command(
        visible_alias = "face",
        after_help = "people portrait --example woman --tone brown -o face.glb\npeople portrait --example adult --set gaze=12 --look-at 0,-1,1.68 --json -o turned.glb\npeople portrait --example woman --hair ponytail --motion walk -o moving.glb"
    )]
    Portrait {
        #[command(flatten)]
        export: Export,
        #[command(flatten)]
        posture: Posture,
        #[command(flatten)]
        timeline: Timeline,
        /// Aim both eyes in a still portrait. Metres in body space. The head stays where you put it.
        #[arg(
            long,
            value_name = "X,Y,Z",
            value_delimiter = ',',
            allow_hyphen_values = true
        )]
        look_at: Vec<f64>,
    },
    /// Evaluate constraints, surface mass proxy, leg length and fit warnings.
    #[command(visible_alias = "fit")]
    Inspect(Subject),
    /// Measure the fitted surface or take a plane section. Units are metres.
    #[command(
        visible_alias = "tapes",
        after_help = "people measure --example adult --select /values/waist_m\npeople measure --example woman --section 0,0,1.0 --paths --json"
    )]
    Measure {
        #[command(flatten)]
        subject: Subject,
        /// Include ordered contour and taut tape paths in the report.
        #[arg(long)]
        paths: bool,
        /// Slice the reference surface through x,y,z. Returns every closed loop.
        // A signed CSV triple is not a single negative number to clap.
        // Each component is still parsed as f64.
        #[arg(
            long,
            value_name = "X,Y,Z",
            value_delimiter = ',',
            allow_hyphen_values = true
        )]
        section: Vec<f64>,
        /// Plane normal. Defaults to 0,0,1.
        #[arg(
            long,
            requires = "section",
            value_name = "X,Y,Z",
            value_delimiter = ',',
            allow_hyphen_values = true
        )]
        normal: Vec<f64>,
        /// Use a pose name or "saved" for the input document. Defaults to fitted bind.
        #[arg(long, requires = "section")]
        preset: Option<String>,
    },
    /// Find anatomical parts or export a reference, posed or animated anatomy GLB.
    #[command(
        visible_alias = "atlas",
        after_help = "people anatomy --search femur --json\npeople anatomy --layer bone --example adult --overlay -o skeleton.glb\npeople anatomy --reference --id femur_L -o femur.obj"
    )]
    Anatomy(Anatomy),
    /// Capture or replay material sites on a fitted body through a pose or clip.
    #[command(after_help = "people sites --example adult --sites pads.json --motion squat --json")]
    Sites {
        #[command(flatten)]
        subject: Subject,
        #[command(flatten)]
        posture: Posture,
        #[command(flatten)]
        timeline: Timeline,
        /// JSON addresses or acquisition points in metres. Use - for stdin.
        #[arg(long, value_name = "FILE")]
        sites: PathBuf,
    },
    /// Query signed clearance, nearest point, face ID and dominant joint. Metres.
    #[command(
        visible_alias = "distance",
        after_help = "people probe --example adult --point 0,-0.3,1.2 --json"
    )]
    Probe {
        #[command(flatten)]
        subject: Subject,
        #[command(flatten)]
        posture: Posture,
        /// One or more x,y,z triples, in world metres.
        #[arg(
            long,
            value_name = "X,Y,Z",
            value_delimiter = ',',
            required = true,
            allow_hyphen_values = true
        )]
        point: Vec<f64>,
    },
    /// List supported controls, signs and joint limits in degrees.
    #[command(visible_alias = "controls")]
    Limits,
    /// List poses, timed motions and example inputs.
    Presets,
    /// Get world-space landmarks and local rotations for one joint or the fitted hierarchy.
    #[command(visible_alias = "rig")]
    Joints {
        #[command(flatten)]
        subject: Subject,
        #[command(flatten)]
        posture: Posture,
        /// Inspect the unposed fitted skeleton, ignoring any saved pose.
        #[arg(long, conflicts_with_all = ["preset", "edits", "pose_file"])]
        bind: bool,
        /// A fitted joint, e.g. lowerleg01.L or finger2-2.R.
        #[arg(long, visible_alias = "joint")]
        name: Option<String>,
    },
    /// Apply an authored pose and joint overrides. Invalid requests fail before export.
    Pose {
        #[command(flatten)]
        export: Export,
        #[command(flatten)]
        posture: Posture,
    },
    /// Sample a motion and optionally export an animated GLB or a motion JSON file.
    #[command(
        visible_alias = "motion",
        after_help = "people animate --example woman --motion walk --speed 1.3 -o walk.glb\npeople animate --example adult --motion squat --left 0.2,-0.36,1.05 --right=-0.2,-0.36,1.05 -o rail.glb"
    )]
    Animate {
        #[command(flatten)]
        export: Export,
        #[command(flatten)]
        timeline: Timeline,
        /// Require a bound on both planted soles throughout playback. Surface GLB only.
        #[arg(long)]
        verify_sole_hold: bool,
    },
    /// Place hands on targets in metres. Feet stay planted and joint limits hold.
    #[command(
        visible_alias = "ik",
        after_help = "people reach --example adult --left 0.2,-0.4,1.2 --json\npeople reach --example child --right=-0.1,-0.25,0.7 --site index --facing 0,0,-1 -o point.glb"
    )]
    Reach {
        #[command(flatten)]
        export: Export,
        #[command(flatten)]
        posture: Posture,
        #[command(flatten)]
        reach: Reach,
    },
    /// Report the mass, centre and inertia of fifteen body segments.
    #[command(
        visible_alias = "segments",
        after_help = "people mass --example adult --json\npeople mass --example adult --segment left.shank=2.1 --segment left.foot=0.7 --json"
    )]
    Mass {
        #[command(flatten)]
        subject: Subject,
        /// Fix one segment's mass in kg. The others share the rest. Repeatable.
        #[arg(long, value_name = "NAME=KG")]
        segment: Vec<String>,
    },
    /// Compare the centre of mass with the skin that touches the ground.
    #[command(
        visible_alias = "stability",
        after_help = "people balance --example adult --preset squat --json"
    )]
    Balance {
        #[command(flatten)]
        subject: Subject,
        #[command(flatten)]
        posture: Posture,
    },
    /// Report where the leg muscles pull and the greatest moment they can hold.
    #[command(
        after_help = "people muscles --example adult --set knee=60 --json\npeople muscles 'woman 165cm 60kg' --set hip=80 --sweep knee=0:120:5 --json"
    )]
    Muscles {
        #[command(flatten)]
        subject: Subject,
        #[command(flatten)]
        posture: Posture,
        /// Repeat the report over a range of one joint, in degrees, e.g. knee=0:120:5.
        #[arg(long, value_name = "JOINT=FROM:TO:STEP")]
        sweep: Option<String>,
    },
    /// Report the greatest joint torques that people of this age, sex and size reached in tests.
    #[command(
        after_help = "people strength --example man --json\npeople strength '70y woman 160cm 62kg' --action knee_extension --angle 30,60,90 --speed 0,60 --json"
    )]
    Strength {
        #[command(flatten)]
        subject: Subject,
        /// Report these actions, e.g. knee_extension. All of them by default.
        #[arg(long, value_delimiter = ',', value_name = "NAME")]
        action: Vec<String>,
        /// Joint angles in degrees with the signs of the pose controls. The strongest by default.
        // A list such as -30,-25 is no number as a whole, so allow_negative_numbers would refuse it.
        #[arg(long, value_delimiter = ',', allow_hyphen_values = true)]
        angle: Vec<f64>,
        /// Degrees per second. Negative while the muscle is stretched.
        #[arg(long, value_delimiter = ',', default_values_t = [0.], allow_hyphen_values = true)]
        speed: Vec<f64>,
    },
    /// Work out the ground force and joint moments that a motion needs.
    #[command(
        visible_alias = "forces",
        after_help = "people loads --example adult --motion squat --seconds 1.5 --json\npeople loads --example woman --motion walk --carry left=8 --fps 60 --history --json\npeople loads --example man --motion walk --seconds 3 --fps 100 --against gait --json"
    )]
    Loads(Loads),
    /// Evaluate the layered FrankenSim fingertip pressure and contact force.
    #[command(visible_alias = "contact")]
    Finger {
        /// Contact depth in millimetres.
        #[arg(long, default_value_t = 1., allow_negative_numbers = true)]
        depth_mm: f64,
        /// Compression rate in metres per second.
        #[arg(long, default_value_t = 0., allow_negative_numbers = true)]
        speed_m_s: f64,
    },
    /// Run the lip and lung trainer with an optional JSON array of pressure segments.
    #[command(visible_alias = "breath")]
    Breathe {
        #[arg(long, value_name = "FILE")]
        phrase: Option<PathBuf>,
    },
    /// Inspect a one-dimensional cabin pulse and restraint loads. No injury prediction.
    #[command(visible_aliases=["crash","impact"])]
    Pulse {
        #[command(flatten)]
        subject: Subject,
        /// Cabin speed loss in metres per second.
        #[arg(long, default_value_t = 10.)]
        delta_v: f64,
        /// Braking pulse duration in milliseconds.
        #[arg(long, default_value_t = 120.)]
        pulse_ms: f64,
        /// Initial slack in millimetres.
        #[arg(long, default_value_t = 18.)]
        slack_mm: f64,
        /// Include the bounded force and motion trace.
        #[arg(long)]
        history: bool,
    },
    /// Save a normalized subject in an explicit local FrankenSQLite store.
    Save {
        #[command(flatten)]
        subject: Subject,
        #[arg(long, value_name = "FILE", required = true)]
        db: PathBuf,
    },
    /// Read and verify a person by a full fp1_ identifier.
    Load {
        #[arg(long, value_name = "FILE")]
        db: PathBuf,
        #[arg(long)]
        id: String,
    },
    /// List stored IDs in deterministic order, without revealing measurements.
    List {
        #[arg(long, value_name = "FILE")]
        db: PathBuf,
        #[arg(long,default_value_t=100,value_parser=clap::value_parser!(u32).range(1..=1000))]
        limit: u32,
    },
    /// Print version and wire format.
    Version,
}

#[derive(Clone, Copy, ValueEnum)]
pub(crate) enum Hand {
    Palm,
    Wrist,
    Index,
    /// Between the thumb and the pad nearest to it.
    Pinch,
}
#[derive(Clone, Copy, ValueEnum)]
pub(crate) enum Schema {
    Request,
    Pose,
    Clip,
}
#[derive(Clone, Copy, ValueEnum)]
pub(crate) enum Example {
    Adult,
    Muscular,
    Child,
    Man,
    Woman,
    Boy,
    Girl,
}

#[derive(Args)]
pub(crate) struct Subject {
    /// A quoted description with explicit units, e.g. "34y man 5'11 185lb long legs".
    #[arg(value_name = "DESCRIPTION")]
    pub description: Option<String>,
    /// Equivalent named description.
    #[arg(long, visible_alias = "person", value_name = "TEXT")]
    pub describe: Option<String>,
    /// Read request JSON or a previous CLI envelope. Use - for stdin.
    #[arg(short, long, value_name = "FILE")]
    pub input: Option<PathBuf>,
    /// Use one of the built-in synthetic subjects.
    #[arg(long, value_enum)]
    pub example: Option<Example>,
    /// Structured flags must include sex, age in years and mass with a unit.
    #[arg(long, value_name = "MODEL")]
    pub sex: Option<String>,
    #[arg(long, visible_alias = "age-years", value_name = "YEARS")]
    pub age: Option<f64>,
    /// E.g. 5'11, 168cm or 1.68m. Ages 2–5 also support normal.
    #[arg(long, value_name = "VALUE")]
    pub height: Option<String>,
    /// E.g. 185lb or 74kg.
    #[arg(long, visible_alias = "mass", value_name = "VALUE")]
    pub weight: Option<String>,
    /// Requested percent of total mass. Separate from tissue validation.
    #[arg(long, visible_alias = "fat", value_name = "PERCENT")]
    pub body_fat: Option<f64>,
    #[arg(long, value_name = "short|average|long")]
    pub legs: Option<String>,
    /// Shape control, 0 to 1. Overrides the heuristic from body fat.
    #[arg(long, value_name = "FRACTION")]
    pub muscularity: Option<f64>,
}

#[derive(Args)]
pub(crate) struct Posture {
    /// Pose name. Defaults to the saved pose or stand. See people presets.
    #[arg(long, visible_alias = "pose")]
    pub preset: Option<String>,
    /// Repeatable joint=degrees assignment, e.g. knee=65 or right.elbow=90.
    #[arg(long = "set", value_name = "JOINT=DEG")]
    pub edits: Vec<String>,
    /// Close a thumb on a finger, e.g. right=index. Also middle, ring, little, or key for the
    /// side of the index finger. Repeat for the other hand.
    #[arg(long, value_name = "HAND=FINGER")]
    pub pinch: Vec<String>,
    /// Repeatable facial action and its strength from 0 to 1, e.g. lid_close=1 or
    /// left.brow_raise_outer=0.6. Only the detailed head shows them. See people limits.
    #[arg(long, value_name = "ACTION=STRENGTH")]
    pub express: Vec<String>,
    /// Read a complete JSON pose in place of a preset.
    #[arg(long, value_name = "FILE", conflicts_with = "preset")]
    pub pose_file: Option<PathBuf>,
}

/// Hand targets. Write a negative first coordinate as --right=-0.2,-0.4,1.1.
#[derive(Args)]
pub(crate) struct Hands {
    /// Target for the left hand, in metres.
    #[arg(
        long,
        value_name = "X,Y,Z",
        value_delimiter = ',',
        allow_hyphen_values = true
    )]
    pub left: Vec<f64>,
    /// Target for the right hand, in metres.
    #[arg(
        long,
        value_name = "X,Y,Z",
        value_delimiter = ',',
        allow_hyphen_values = true
    )]
    pub right: Vec<f64>,
    /// The part of the hand that meets the target. Default is the palm.
    #[arg(long, value_enum)]
    pub site: Option<Hand>,
    /// Direction out of the palm. The position takes priority.
    #[arg(
        long,
        value_name = "X,Y,Z",
        value_delimiter = ',',
        allow_hyphen_values = true
    )]
    pub facing: Vec<f64>,
    /// Direction that the elbow should favour, seen from the shoulder.
    #[arg(
        long,
        value_name = "X,Y,Z",
        value_delimiter = ',',
        allow_hyphen_values = true
    )]
    pub elbow_toward: Vec<f64>,
}

// The subcommand of the same name already owns the argument group "Reach".
#[derive(Args)]
#[group(skip)]
pub(crate) struct Reach {
    #[command(flatten)]
    pub hands: Hands,
    /// Move only the arms. By default the trunk helps when an arm is too short.
    #[arg(long)]
    pub arms_only: bool,
    /// Accept the closest point when a target is out of range.
    #[arg(long)]
    pub nearest: bool,
    /// Include the hand position after every solver step.
    #[arg(long)]
    pub trace: bool,
}

#[derive(Args)]
pub(crate) struct Timeline {
    /// Motion name. Default is squat. See people presets.
    #[arg(long, visible_alias = "action", conflicts_with = "clip")]
    pub motion: Option<String>,
    /// JSON timeline with times in seconds and sparse poses in degrees.
    #[arg(long, value_name = "FILE", conflicts_with = "seconds")]
    pub clip: Option<PathBuf>,
    /// Preset duration in seconds. Default is 2.5, 8 for the face, 30 for stand and wait.
    #[arg(long, visible_alias = "duration")]
    pub seconds: Option<f64>,
    /// Each key interval gets ceil(seconds × fps) steps. Includes every key.
    #[arg(long)]
    pub fps: Option<u32>,
    /// Walking speed in metres per second. Default suits the leg length.
    #[arg(long, value_name = "M_PER_S", conflicts_with = "clip")]
    pub speed: Option<f64>,
    /// Another number gives stand and wait another sway, breath, change of legs and gaze.
    #[arg(long, value_name = "NUMBER")]
    pub seed: Option<u64>,
    /// Another sequence of glances and blinks. Named motions look around anyway, and a clip file
    /// starts to. The face study keeps its two timed blinks.
    #[arg(long, value_name = "NUMBER")]
    pub look: Option<u64>,
    /// A hand target here holds that hand still for the whole motion.
    #[command(flatten)]
    pub hands: Hands,
}

#[derive(Args)]
pub(crate) struct Loads {
    #[command(flatten)]
    pub subject: Subject,
    #[command(flatten)]
    pub timeline: Timeline,
    /// Mass in the left, right or both hands, in kg. Repeatable.
    #[arg(long, value_name = "HAND=KG")]
    pub carry: Vec<String>,
    /// Include the force and centre of pressure at every sample.
    #[arg(long)]
    pub history: bool,
    /// Compare a walk with the curves of measured people who walked at the same relative speed.
    #[arg(long, value_enum, value_name = "WHAT", conflicts_with = "carry")]
    pub against: Option<Measured>,
}

#[derive(Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub(crate) enum Measured {
    /// Angles, moments and ground forces of adults on level ground.
    Gait,
}

#[derive(Args)]
pub(crate) struct Export {
    #[command(flatten)]
    pub subject: Subject,
    /// Create a new file. The extension determines the format. Omit for a report.
    #[arg(short = 'o', long, visible_alias = "output", value_name = "PATH")]
    pub out: Option<PathBuf>,
    /// Keep all nine influences. The default combines rigidly linked shares to fit four slots.
    #[arg(long)]
    pub full_weights: bool,
    /// What a GLB of the body shows. A person has skin, eyes, teeth and hair. Default is the
    /// neutral inspection surface.
    #[arg(long, value_enum)]
    pub detail: Option<Detail>,
    /// Grow hair, brows and lashes on a person or a head study. Other exports record the
    /// choice only.
    #[arg(long,value_parser=["auto","crop","bob","ponytail","coils","none"])]
    pub hair: Option<String>,
    /// Set the skin palette. The inspection surface stays neutral.
    #[arg(long,value_parser=["light","warm","brown","deep"])]
    pub tone: Option<String>,
    /// Hide the nipples, areolae, genitals and pubic hair of a person, which show by default.
    /// Other exports record the choice only.
    #[arg(long,value_parser=["shown","hidden"])]
    pub adult: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Detail {
    Surface,
    Person,
}

#[derive(Args)]
pub(crate) struct Anatomy {
    #[command(flatten)]
    pub subject: Subject,
    /// Repeat for a union, e.g. --layer bone --layer muscle. Omit to search all layers.
    #[arg(long, value_delimiter = ',')]
    pub layer: Vec<String>,
    /// Case insensitive name, anatomical group or mesh ID. Repeat for a union.
    #[arg(long,visible_aliases=["part","id"],value_name="TERM")]
    pub search: Vec<String>,
    /// Explicitly use the adult reference in its source pose, with no subject.
    #[arg(long,conflicts_with_all=["motion","overlay","edits","pose_file","preset"])]
    pub reference: bool,
    #[command(flatten)]
    pub posture: Posture,
    /// Include a translucent fitted surface for comparison in a GLB.
    #[arg(long)]
    pub overlay: bool,
    /// Animate a registered GLB using a named preset.
    #[arg(long,conflicts_with_all=["edits","pose_file","preset"])]
    pub motion: Option<String>,
    #[arg(long, requires = "motion")]
    pub seconds: Option<f64>,
    #[arg(long, requires = "motion")]
    pub fps: Option<u32>,
    /// Include bounds, binding and laterality details for the displayed records.
    #[arg(long)]
    pub detail: bool,
    /// Test up to this many vertices per listed element against the fitted skin.
    #[arg(long,requires="detail",value_parser=clap::value_parser!(u32).range(1..=200000))]
    pub check_vertices: Option<u32>,
    /// Maximum number of records to list. Exports include the entire selection.
    #[arg(long,default_value_t=20,value_parser=clap::value_parser!(u32).range(1..=10000))]
    pub limit: u32,
    #[arg(long, default_value_t = 0)]
    pub offset: u32,
    /// New .glb or .obj path. Use --reference or provide a fitted subject.
    #[arg(short = 'o', long, visible_alias = "output", value_name = "PATH")]
    pub out: Option<PathBuf>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Clap checks every subcommand here. A debug build would otherwise crash on use.
    #[test]
    fn every_command_is_well_formed() {
        use clap::CommandFactory;
        Cli::command().debug_assert();
    }

    #[test]
    fn a_list_may_start_with_a_minus() {
        let read = |line: &str| Cli::try_parse_from(line.split(' '));
        for line in [
            "people probe --example man --point -0.1,-0.3,1.2",
            "people measure --example man --section -0.1,0,1.2 --normal -1,0,0",
            "people animate --example man --motion squat --left -0.2,-0.36,1.05 --right -0.2,-0.36,1.05",
            "people strength --example man --action ankle_plantarflexion --angle -30,-25,0 --speed -60,0,120",
        ] {
            if let Err(e) = read(line) {
                panic!("{line}: {e}");
            }
        }
        // The next option is not taken for a number.
        let e = read("people probe --example man --point --json")
            .err()
            .unwrap();
        assert!(e.to_string().contains("--point"), "{e}");
    }
}
