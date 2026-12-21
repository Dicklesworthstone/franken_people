//! Parametric bodies, pose, movement, anatomy, dynamics and exchange.
#![forbid(unsafe_code)]
mod appearance;
pub use appearance::{Appearance, Hair, Suit, Tone};
mod basis;
mod body;
mod document;
pub use document::{CLI_SCHEMA, Document, MOTION_SCHEMA, SUBJECT_SCHEMA};
mod collider;
pub use collider::{Collider, Contact, Containment};
mod math;
mod measure;
pub use basis::{BASIS_SHA256, FACES, Influence, JOINTS, VERTICES, verify_basis};
pub use body::{Body, FitReport, Joint, MODEL_VERSION};
pub use fp_core::*;
pub use math::Point;
pub use measure::{Measurements, Plane, Ring, Section, Tape};
mod pose;
mod rig;
pub use pose::{Control, POSES, Pose, Support, controls};
pub use rig::{Frame, Landmark, Side};
mod motion;
pub use motion::{CLIPS, Clip, Key, MAX_KEYS, MAX_SAMPLES, MotionReport, Sample};
mod gltf;
mod surface;
pub use gltf::Weights;
pub mod atlas;
pub mod biomechanics;
pub mod pulse;
