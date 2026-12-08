//! Pieces as built, for Blender: each export writes `blender/<piece>/<Name>.json`,
//! read by `scripts/blender/tensegrity_fast_import.py` from the piece's own
//! scene script in `scripts/blender/`.
//!
//! ```bash
//! cargo test --release --lib export_open_claw_for_blender -- --ignored --nocapture
//! cargo test --release --lib export_water_strider_for_blender -- --ignored --nocapture
//! cargo test --release --lib export_twisted_infinity_for_blender -- --ignored --nocapture
//! ```

use crate::animation_export::AnimationExporter;
use crate::build::dsl::fabric_library::{self, water_strider_plan, FabricName, WaterStriderShape};
use crate::build::dsl::fabric_plan::FabricPlan;
use crate::build::dsl::fabric_plan_executor::FabricPlanExecutor;
use crate::fabric::Fabric;

/// Builds the plan to Complete and writes it as `blender/<folder>/<name>.json`.
fn export(plan: FabricPlan, folder: &str, name: &str) -> Fabric {
    let mut executor = FabricPlanExecutor::new(plan);
    while !executor.is_complete() {
        let _ = executor.iterate();
    }
    let folder = format!("blender/{folder}");
    std::fs::create_dir_all(&folder).expect("folder");
    let written = AnimationExporter::new(&format!("{folder}/{name}"), 30.0).snapshot(&executor.fabric).expect("snapshot");
    std::fs::rename(&written, format!("{folder}/{name}.json")).expect("renamed");
    executor.fabric
}

fn height(fabric: &Fabric) -> f32 {
    fabric.joints.values().map(|j| j.location.y).fold(0.0, f32::max)
}

/// Open Claw standing (`scripts/blender/open_claw.py`).
#[test]
#[ignore]
fn export_open_claw_for_blender() {
    let fabric = export(fabric_library::get_fabric_plan(FabricName::OpenClaw), "open-claw", "OpenClaw");
    eprintln!("blender/open-claw/OpenClaw.json: {:.2} m tall", height(&fabric));
}

/// Water Strider standing (`scripts/blender/water_strider.py`).
#[test]
#[ignore]
fn export_water_strider_for_blender() {
    let fabric = export(water_strider_plan(WaterStriderShape::default()), "water-strider", "WaterStrider");
    eprintln!("blender/water-strider/WaterStrider.json: {:.2} m tall", height(&fabric));
}

/// Twisted Infinity as built, for the Mamidakis rendering (`scripts/blender/mamidakis.py`).
#[test]
#[ignore]
fn export_twisted_infinity_for_blender() {
    let fabric = export(fabric_library::get_fabric_plan(FabricName::TwistedInfinity), "mamidakis", "TwistedInfinity");
    let (low, high) = fabric.joints.values().fold((glam::Vec3::MAX, glam::Vec3::MIN), |(lo, hi), j| (lo.min(j.location), hi.max(j.location)));
    eprintln!("blender/mamidakis/TwistedInfinity.json: {} joints, {} intervals, from {low:.2} to {high:.2}", fabric.joints.len(), fabric.intervals.len());
}
