//! GPU compute shader animation pipeline.
//!
//! Dispatches a user-authored WGSL compute shader every frame that writes
//! position, color, scale, and opacity for each splat directly on the GPU.
//!
//! The crate's standard render pipeline uses `read_only: true` storage bindings.
//! Our compute shader needs `read_write`. We create a **separate** bind group
//! with a `read_only: false` layout so both pipelines are satisfied.

use bevy::{
    core_pipeline::core_3d::graph::Core3d,
    prelude::*,
    render::{
        Extract, Render, RenderApp, RenderSystems,
        extract_component::DynamicUniformIndex,
        render_asset::RenderAssets,
        render_graph::{Node, NodeRunError, RenderGraphContext, RenderGraphExt, RenderLabel},
        render_resource::{
            BindGroup, BindGroupLayout, BindingType, BufferBindingType,
            CachedComputePipelineId, CachedPipelineState, ComputePassDescriptor,
            ComputePipelineDescriptor, PipelineCache,
        },
        renderer::{RenderContext, RenderDevice},
        view::ViewUniformOffset,
    },
};
use bevy_gaussian_splatting::{
    Gaussian3d, GaussianCamera, GpuPlanarStorage, PlanarGaussian3dHandle, PlanarHandle,
    PlanarSync,
    render::{
        CloudPipeline, CloudUniform, GaussianComputeViewBindGroup, GaussianUniformBindGroups,
    },
    sort::radix::RadixSortLabel,
};

// ─── Shader handle (loaded via asset server for hot-reloading) ──────────────

#[derive(Resource, Clone)]
struct GpuAnimateShaderHandle(Handle<Shader>);

// ─── Render label ───────────────────────────────────────────────────────────

#[derive(Debug, Hash, PartialEq, Eq, Clone, RenderLabel)]
pub struct GpuAnimateLabel;

// ─── Main-world resource (extracted to render world) ────────────────────────

#[derive(Resource, Clone, Default)]
pub struct GpuAnimateState {
    pub active: bool,
    pub splat_count: u32,
}

// ─── Read-write storage bind group (render world, per cloud entity) ─────────

#[derive(Component)]
struct GpuAnimateStorageBindGroup {
    bind_group: BindGroup,
}

// ─── Plugin ─────────────────────────────────────────────────────────────────

pub struct GpuAnimatePlugin;

impl Plugin for GpuAnimatePlugin {
    fn build(&self, app: &mut App) {
        // Load via asset server so the file_watcher can hot-reload on save.
        let handle: Handle<Shader> = app.world().resource::<AssetServer>().load("shaders/scene.wgsl");
        app.insert_resource(GpuAnimateShaderHandle(handle));

        if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
            render_app
                .add_render_graph_node::<GpuAnimateNode>(Core3d, GpuAnimateLabel);

            // Our compute shader must finish before the radix sort reads positions.
            render_app
                .add_render_graph_edge(Core3d, GpuAnimateLabel, RadixSortLabel);

            render_app.add_systems(ExtractSchedule, extract_gpu_animate_state);
            render_app.add_systems(
                Render,
                queue_gpu_animate_storage_bind_groups
                    .in_set(RenderSystems::PrepareBindGroups),
            );
        }
    }

    fn finish(&self, app: &mut App) {
        // Copy shader handle into the render world before initialising the pipeline.
        let shader_handle = app.world().resource::<GpuAnimateShaderHandle>().clone();
        if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
            render_app.insert_resource(shader_handle);
            render_app.init_resource::<GpuAnimatePipeline>();
        }
    }
}

fn extract_gpu_animate_state(
    mut commands: Commands,
    state: Extract<Res<GpuAnimateState>>,
) {
    commands.insert_resource(state.clone());
}

// ─── Pipeline (render world) ────────────────────────────────────────────────

#[derive(Resource)]
struct GpuAnimatePipeline {
    pipeline_id: CachedComputePipelineId,
    /// `read_write` storage layout for our compute shader (group 2).
    rw_storage_layout: BindGroupLayout,
}

impl FromWorld for GpuAnimatePipeline {
    fn from_world(render_world: &mut World) -> Self {
        let render_device = render_world.resource::<RenderDevice>();
        let cloud_pipeline = render_world.resource::<CloudPipeline<Gaussian3d>>();
        let pipeline_cache = render_world.resource::<PipelineCache>();

        // Clone the crate's storage layout descriptor (read_only: true) and
        // flip every storage binding to read_write for our compute shader.
        let mut rw_desc = cloud_pipeline.gaussian_cloud_layout_desc.clone();
        rw_desc.label = "splattertoy_rw_storage_layout".into();
        for entry in &mut rw_desc.entries {
            if let BindingType::Buffer {
                ty: BufferBindingType::Storage { ref mut read_only },
                ..
            } = entry.ty
            {
                *read_only = false;
            }
        }

        let rw_storage_layout = render_device.create_bind_group_layout(
            Some("splattertoy_rw_storage_layout"),
            &rw_desc.entries,
        );

        let shader = render_world.resource::<GpuAnimateShaderHandle>().0.clone();

        let pipeline_id =
            pipeline_cache.queue_compute_pipeline(ComputePipelineDescriptor {
                label: Some("splattertoy_gpu_animate".into()),
                layout: vec![
                    cloud_pipeline.compute_view_layout_desc.clone(), // group 0
                    cloud_pipeline.gaussian_uniform_layout_desc.clone(), // group 1
                    rw_desc, // group 2 — read_write
                ],
                push_constant_ranges: vec![],
                shader,
                shader_defs: vec![],
                entry_point: Some("generate".into()),
                zero_initialize_workgroup_memory: true,
            });

        Self {
            pipeline_id,
            rw_storage_layout,
        }
    }
}

// ─── Bind group creation system (render world) ─────────────────────────────

fn queue_gpu_animate_storage_bind_groups(
    mut commands: Commands,
    render_device: Res<RenderDevice>,
    gpu_planars: Res<RenderAssets<<Gaussian3d as PlanarSync>::GpuPlanarType>>,
    pipeline: Res<GpuAnimatePipeline>,
    state: Res<GpuAnimateState>,
    clouds: Query<(Entity, &PlanarGaussian3dHandle), Without<GpuAnimateStorageBindGroup>>,
) {
    if !state.active {
        return;
    }
    for (entity, handle) in clouds.iter() {
        if let Some(gpu_planar) = gpu_planars.get(handle.handle()) {
            let bind_group =
                gpu_planar.bind_group(render_device.as_ref(), &pipeline.rw_storage_layout);
            commands
                .entity(entity)
                .insert(GpuAnimateStorageBindGroup { bind_group });
        }
    }
}

// ─── Render graph node ──────────────────────────────────────────────────────

pub struct GpuAnimateNode {
    clouds: QueryState<(
        &'static GpuAnimateStorageBindGroup,
        &'static DynamicUniformIndex<CloudUniform>,
    )>,
    views: QueryState<(
        &'static GaussianCamera,
        &'static GaussianComputeViewBindGroup,
        &'static ViewUniformOffset,
    )>,
    initialized: bool,
}

impl FromWorld for GpuAnimateNode {
    fn from_world(world: &mut World) -> Self {
        Self {
            clouds: world.query(),
            views: world.query(),
            initialized: false,
        }
    }
}

impl Node for GpuAnimateNode {
    fn update(&mut self, world: &mut World) {
        let pipeline = world.resource::<GpuAnimatePipeline>();
        let pipeline_cache = world.resource::<PipelineCache>();

        if !self.initialized {
            if let CachedPipelineState::Ok(_) =
                pipeline_cache.get_compute_pipeline_state(pipeline.pipeline_id)
            {
                self.initialized = true;
            }
            if !self.initialized {
                return;
            }
        }

        self.clouds.update_archetypes(world);
        self.views.update_archetypes(world);
    }

    fn run(
        &self,
        _graph: &mut RenderGraphContext,
        render_context: &mut RenderContext,
        world: &World,
    ) -> Result<(), NodeRunError> {
        if !self.initialized {
            return Ok(());
        }

        let state = world.resource::<GpuAnimateState>();
        if !state.active || state.splat_count == 0 {
            return Ok(());
        }

        let pipeline_cache = world.resource::<PipelineCache>();
        let pipeline = world.resource::<GpuAnimatePipeline>();
        let gaussian_uniforms = world.resource::<GaussianUniformBindGroups>();

        let Some(base_bind_group) = gaussian_uniforms.base_bind_group.as_ref() else {
            return Ok(());
        };

        let command_encoder = render_context.command_encoder();

        for (_camera, view_bind_group, view_offset) in self.views.iter_manual(world) {
            for (rw_bind_group, uniform_index) in self.clouds.iter_manual(world) {
                let mut pass =
                    command_encoder.begin_compute_pass(&ComputePassDescriptor::default());

                pass.set_bind_group(
                    0,
                    &view_bind_group.value,
                    &[view_offset.offset, 0],
                );
                pass.set_bind_group(1, base_bind_group, &[uniform_index.index()]);
                pass.set_bind_group(2, &rw_bind_group.bind_group, &[]);

                // Pipeline may be unavailable during hot-reload recompilation.
                let Some(compute_pipeline) = pipeline_cache
                    .get_compute_pipeline(pipeline.pipeline_id)
                else {
                    continue;
                };
                pass.set_pipeline(compute_pipeline);

                let workgroups = (state.splat_count + 255) / 256;
                pass.dispatch_workgroups(workgroups, 1, 1);
            }
        }

        Ok(())
    }
}
