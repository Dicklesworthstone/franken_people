//! Inspection of acquired points and their subsequent material motion.
use crate::{
    args::{Posture, Subject, Timeline},
    artifact::checkpoint,
    input::read,
};
use asupersync::Cx;
use franken_people::{Error, Result, Sample, site::SiteRequest};
use serde_json::Value;
use std::path::Path;

pub(crate) fn run(
    cx: &Cx,
    subject: &Subject,
    posture: &Posture,
    timeline: &Timeline,
    sites: &Path,
) -> Result<Value> {
    if posture.given() && timeline.given() {
        return Err(Error::new(
            "usage",
            "Sites take either a static pose or a timeline",
            "Acquire in one pose, then supply saved addresses with a clip.",
        ));
    }
    let request: SiteRequest = read(sites)?;
    let input = subject.document()?;
    let body = input.body()?;
    checkpoint(cx)?;
    let samples = if timeline.given() || (input.clip.is_some() && !posture.given()) {
        let plan = timeline.motion(&input, &body)?;
        plan.clip.sample_with(&body, plan.fps, || checkpoint(cx))?.0
    } else {
        vec![Sample {
            time_s: 0.,
            frame: body.pose(&posture.evaluate(&input)?)?,
        }]
    };
    let report = body.site_report(&request, &samples, || checkpoint(cx))?;
    checkpoint(cx)?;
    serde_json::to_value(report).map_err(Error::json)
}
