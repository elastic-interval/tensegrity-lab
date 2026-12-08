use crate::camera::Pick;
use crate::fabric::interval::Role;
use crate::fabric::material::Material;
use crate::fabric::{Fabric, FabricDimensions, IntervalEnd, IntervalKey};
use glam::{Mat4, Vec3};
use crate::units::Unit;
use crate::wgpu::Wgpu;
use crate::{Appearance, AppearanceMode, IntervalDetails, RenderStyle};

pub fn physical_radius(role: Role, dims: &FabricDimensions) -> f32 {
    use Role::*;
    let push = dims.push_radius.f32();
    let pull = dims.pull_radius.f32();
    match role {
        Pushing => push,
        Pulling | BowTie | Support | GuyLine | PrismPull => pull,
        Springy => push * 7.0 / 12.0,
        Circumference => pull * 18.0 / 14.0,
        FaceRadial => pull * 10.0 / 14.0,
    }
}
use bytemuck::{Pod, Zeroable};
use std::mem::size_of;
use wgpu::util::DeviceExt;

// Cables too short to build as cables (`ConnectorSystem::short_cables`):
// they need solid links instead, and must never slip through unnoticed.
const SHORT_CABLE_COLOR: [f32; 4] = [1.0, 0.0, 1.0, 1.0];
/// An Autoquake's sensor on a strut: a sleeve a little thicker and greyer
/// than the strut, only a clue.
const SENSOR_RADIUS: f32 = 0.007;
const SENSOR_COLOR: [f32; 4] = [0.72, 0.72, 0.74, 1.0];

// Instance data for cylinders - to be transformed by the GPU
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct CylinderInstance {
    pub start: [f32; 3],    // Start position
    pub radius_factor: f32, // Relative radius (1.0 = standard)
    pub end: [f32; 3],      // End position
    pub material_type: u32, // 0=Push, 1=Pull, 2=Spring
    pub color: [f32; 4],    // RGBA color
}

const CYLINDER_INSTANCE_ATTRIBUTES: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![
    3 => Float32x3,
    4 => Float32,
    5 => Float32x3,
    6 => Uint32,
    7 => Float32x4,
];

/// How `CylinderInstance`s reach the fabric pipeline.
pub fn cylinder_instance_layout() -> wgpu::VertexBufferLayout<'static> {
    wgpu::VertexBufferLayout {
        array_stride: size_of::<CylinderInstance>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &CYLINDER_INSTANCE_ATTRIBUTES,
    }
}

pub struct CylinderRenderer {
    vertex_buffer: wgpu::Buffer,
    index_buffer: wgpu::Buffer,
    instance_buffer: Option<wgpu::Buffer>,
    render_pipeline: wgpu::RenderPipeline,
    num_indices: u32,
    num_instances: u32,
}

impl CylinderRenderer {
    pub fn new(wgpu: &Wgpu) -> Self {
        let (vertex_buffer, index_buffer, num_indices) = wgpu.create_cylinder(12);

        let render_pipeline = wgpu.create_fabric_pipeline("Cylinder Pipeline", cylinder_instance_layout());

        Self {
            vertex_buffer,
            index_buffer,
            instance_buffer: None,
            render_pipeline,
            num_indices,
            num_instances: 0,
        }
    }

    pub fn update(
        &mut self,
        wgpu: &Wgpu,
        fabric: &Fabric,
        pick: &Pick,
        render_style: &RenderStyle,
        show_attachment_points: bool,
    ) {
        let instances =
            Self::create_instances_from_fabric(fabric, pick, render_style, show_attachment_points);
        self.num_instances = instances.len() as u32;
        // Update instance buffer if there are instances to render
        if self.num_instances > 0 {
            self.instance_buffer = Some(wgpu.device.create_buffer_init(
                &wgpu::util::BufferInitDescriptor {
                    label: Some("Cylinder Instance Buffer"),
                    contents: bytemuck::cast_slice(&instances),
                    usage: wgpu::BufferUsages::VERTEX,
                },
            ));
        }
    }

    /// A fabric's cylinders, drawn plainly, where it stands itself.
    pub fn plainly(fabric: &Fabric) -> Vec<CylinderInstance> {
        Self::create_instances_from_fabric(fabric, &Pick::Nothing, &RenderStyle::Normal, false)
    }

    /// Several fabrics' cylinders (`plainly`), each placed where it stands,
    /// and `sensors`, each a sleeve from one end to the other, in the room.
    pub fn update_placed(&mut self, wgpu: &Wgpu, fabrics: &[(&[CylinderInstance], Mat4)], sensors: &[(Vec3, Vec3)]) {
        let mut instances = Vec::new();
        for (drawn, place) in fabrics {
            instances.extend(drawn.iter().map(|&instance| CylinderInstance {
                start: place.transform_point3(instance.start.into()).into(),
                end: place.transform_point3(instance.end.into()).into(),
                ..instance
            }));
        }
        instances.extend(sensors.iter().map(|(start, end)| CylinderInstance {
            start: (*start).into(),
            radius_factor: SENSOR_RADIUS,
            end: (*end).into(),
            material_type: Role::Pushing as u32,
            color: SENSOR_COLOR,
        }));
        self.num_instances = instances.len() as u32;
        if self.num_instances > 0 {
            self.instance_buffer = Some(wgpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Cylinder Instance Buffer"),
                contents: bytemuck::cast_slice(&instances),
                usage: wgpu::BufferUsages::VERTEX,
            }));
        }
    }

    // Create instances from fabric intervals - minimal CPU processing
    fn create_instances_from_fabric(
        fabric: &Fabric,
        pick: &Pick,
        render_style: &RenderStyle,
        show_attachment_points: bool,
    ) -> Vec<CylinderInstance> {
        use RenderStyle::*;
        let mut instances = Vec::with_capacity(fabric.intervals.len());

        for (interval_key, interval) in fabric.intervals.iter() {
            let push = interval.material == Material::Push;
            match render_style {
                WithPullMap { .. } if push => continue,
                WithPushMap { .. } if !push => continue,
                _ => {}
            }
            let appearance = interval.role.appearance();
            let appearance = match render_style {
                Normal { .. } => appearance,
                ColorByRole { .. } => Appearance {
                    color: interval.role.color(),
                    radius: appearance.radius,
                },
                WithAppearanceFunction { function, .. } => {
                    function(interval).unwrap_or(appearance)
                }
                WithPullMap { map, .. } => {
                    let key = interval.key();
                    match map.get(&key) {
                        None => appearance.apply_mode(AppearanceMode::Faded),
                        Some(color) => Appearance {
                            color: *color,
                            radius: appearance.radius * 2.0, // Double thickness for colored intervals
                        },
                    }
                }
                WithPushMap { map, .. } => {
                    let key = interval.key();
                    match map.get(&key) {
                        None => appearance.apply_mode(AppearanceMode::Faded),
                        Some(color) => Appearance {
                            color: *color,
                            radius: appearance.radius * 2.0, // Double thickness for colored intervals
                        },
                    }
                }
            };
            let (modified_start, modified_end) = drawn_ends(fabric, interval_key, show_attachment_points);

            if interval.role.is_pull_like() && show_attachment_points {
                if fabric.connector.is_some() {
                    // Additional processing for selected elements
                    match pick {
                        // If a push interval is selected, we want to ensure that pull intervals
                        // connected to it are properly visualized
                        Pick::Interval(IntervalDetails {
                            key: picked_key, ..
                        }) => {
                            if let Some(push_interval) = fabric.intervals.get(*picked_key) {
                                if push_interval.has_role(Role::Pushing) {
                                    // We've already handled the basic case above, but we might need
                                    // additional logic for selected push intervals if needed
                                }
                            }
                        }
                        // If a joint is selected, we've already handled it in the general case above
                        Pick::Joint(_) => {}
                        _ => {}
                    }
                }
            }

            // With the hardware showing, a strut is its tubes, drawn as parts.
            if interval.is_out() || interval.has_role(Role::Pushing) && show_attachment_points && fabric.connector.is_some() {
                continue;
            }

            let too_short = fabric
                .connector
                .as_ref()
                .is_some_and(|connector| connector.short_cables.contains(&interval_key));
            let color = if too_short { SHORT_CABLE_COLOR } else { appearance.color };

            let phys_radius = physical_radius(interval.role, &fabric.dimensions);
            let multiplier = appearance.radius / interval.role.radius();
            // Thick enough to spot from across the whole structure.
            let multiplier = if too_short { multiplier * 3.0 } else { multiplier };
            instances.push(CylinderInstance {
                start: [modified_start.x, modified_start.y, modified_start.z],
                radius_factor: phys_radius * multiplier,
                end: [modified_end.x, modified_end.y, modified_end.z],
                material_type: interval.role as u32,
                color,
            });
        }

        instances
    }

    pub fn render<'a>(
        &'a self,
        render_pass: &mut wgpu::RenderPass<'a>,
        bind_group: &'a wgpu::BindGroup,
    ) {
        self.draw(render_pass, &self.render_pipeline, bind_group);
    }

    /// Draw the cylinders with `pipeline`, as for a shadow map.
    pub fn draw<'a>(
        &'a self,
        render_pass: &mut wgpu::RenderPass<'a>,
        pipeline: &'a wgpu::RenderPipeline,
        bind_group: &'a wgpu::BindGroup,
    ) {
        // Skip if no instances to render
        if self.num_instances == 0 || self.instance_buffer.is_none() {
            return;
        }

        render_pass.set_pipeline(pipeline);
        render_pass.set_bind_group(0, bind_group, &[]);
        render_pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
        render_pass.set_vertex_buffer(1, self.instance_buffer.as_ref().unwrap().slice(..));
        render_pass.set_index_buffer(self.index_buffer.slice(..), wgpu::IndexFormat::Uint32);

        // Draw all instances at once
        render_pass.draw_indexed(0..self.num_indices, 0, 0..self.num_instances);
    }
}

/// Where an interval is drawn: between its joints, or for a cable with the
/// hardware showing, between its terminations.
pub fn drawn_ends(fabric: &Fabric, interval_key: IntervalKey, show_attachment_points: bool) -> (Vec3, Vec3) {
    let interval = &fabric.intervals[interval_key];
    let mut modified_start = fabric.joints[interval.alpha_key].location;
    let mut modified_end = fabric.joints[interval.omega_key].location;
    let connector = match &fabric.connector {
        Some(connector) if interval.role.is_pull_like() && show_attachment_points => connector,
        _ => return (modified_start, modified_end),
    };
    let pull_key = interval_key;

    // Process both ends of the pull interval
    let joint_keys = [interval.alpha_key, interval.omega_key];
    let other_joint_keys = [interval.omega_key, interval.alpha_key];
    let modified_points = [&mut modified_start, &mut modified_end];

    // For each end of the pull interval
    for (i, joint_key) in joint_keys.iter().enumerate() {
        let other_joint_pos = fabric.joints[other_joint_keys[i]].location;

        // At a bridle node the cable ends in its terminal,
        // pinned through its hole in the node plate.
        if fabric.bridle_nodes.contains_key(joint_key) {
            if let Some(hole) = connector.pull_end_pivot(fabric, pull_key, *joint_key) {
                let aim = connector
                    .pull_end_pivot(fabric, pull_key, other_joint_keys[i])
                    .unwrap_or(other_joint_pos);
                *modified_points[i] = connector.termination(fabric, pull_key, hole, aim);
            }
            continue;
        }

        // Find all push intervals connected to this joint
        for (push_key, push_interval) in fabric.intervals.iter() {
            // Only consider push intervals
            if push_interval.has_role(Role::Pushing) {
                // Check if this push interval is connected to the current joint
                if push_interval.touches(*joint_key) {
                    // Determine which end of the push interval is connected to the joint
                    let push_end = if push_interval.alpha_key == *joint_key {
                        IntervalEnd::Alpha
                    } else {
                        IntervalEnd::Omega
                    };

                    // Get the connection data for this end
                    if let Some(connections) = connector.connections(push_key, push_end) {
                        // Look for a connection to this pull interval
                        for conn in connections.iter() {
                            if let Some(pull_conn) = conn {
                                if pull_conn.pull_interval_key == pull_key {
                                    // Found the connection - calculate carabiner position
                                    // Where this end's stack starts, and its outward axis
                                    let [alpha_stack, omega_stack] =
                                        connector.stack_ends(fabric, push_key);
                                    let (push_end_pos, push_axis) = match push_end {
                                        IntervalEnd::Alpha => alpha_stack,
                                        IntervalEnd::Omega => omega_stack,
                                    };

                                    // The cable ends inside its fork's swage
                                    // shank, aimed at the far end's pivot (not
                                    // the far joint) so it stays collinear with
                                    // the fork even on short cables.
                                    let aim = connector
                                        .pull_end_pivot(
                                            fabric,
                                            pull_key,
                                            other_joint_keys[i],
                                        )
                                        .unwrap_or(other_joint_pos);
                                    let (pivot_pos, _elevation) =
                                        connector.connection_pivot(
                                            push_end_pos,
                                            push_axis,
                                            pull_conn,
                                            aim,
                                        );

                                    *modified_points[i] =
                                        connector.termination(fabric, pull_key, pivot_pos, aim);

                                    // We found the connection, no need to check others
                                    break;
                                }
                            }
                        }
                    }

                    // Keep looking: at a hinge pin two struts end here,
                    // and the cable may be on the other one's stack.
                }
            }
        }
    }

    (modified_start, modified_end)
}
