#![feature(allocator_api)]

mod audio;
mod debug_input;
mod input;
mod render;

use audio::PlayAudio;
use bevy::app::ScheduleRunnerPlugin;
use bevy::app::TaskPoolPlugin;
use bevy::diagnostic::FrameCountPlugin;
use bevy::platform::time::Instant;
use bevy::prelude::*;
use bevy::time::TimePlugin;
use citro3d::buffer;
use citro3d::render::ClearFlags;
use citro3d::render::Target;
use citro3d::texture as citro_tex;
use ctru::prelude::*;
use ctru::services::gfx::RawFrameBuffer;
use ctru::services::gfx::Screen;
use input::ExitRequested;
use input::Input3dsPlugin;
use render::{ColorRect, DrawBatch, GpuResources, Render3dsPlugin, Sprite, TextureStorage};

const CLEAR_COLOR: u32 = 0x68_B0_D8_FF;

fn main() {
    let apt = Apt::new().unwrap();
    let hid = Hid::new().unwrap();
    let gfx = Gfx::new().unwrap();
    let _romfs = ctru::services::romfs::RomFS::new().unwrap();

    unsafe {
        Instant::set_elapsed(|| {
            static EPOCH: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
            EPOCH.get_or_init(std::time::Instant::now).elapsed()
        });
    }

    std::panic::set_hook(Box::new(|info| {
        println!("PANIC: {info}");
        std::thread::sleep(std::time::Duration::from_secs(30));
    }));

    let _console = Console::new(gfx.bottom_screen.borrow_mut());

    let mut instance = citro3d::Instance::new().unwrap();

    let mut top_screen = gfx.top_screen.borrow_mut();
    let RawFrameBuffer { width, height, .. } = top_screen.raw_framebuffer();
    let mut top_target = instance
        .render_target(width, height, top_screen, None)
        .unwrap();

    let mut app = App::new();
    app.add_plugins(TaskPoolPlugin::default());
    app.add_plugins(FrameCountPlugin);
    app.add_plugins(TimePlugin);
    app.add_plugins(ScheduleRunnerPlugin::run_once());
    app.add_plugins(Render3dsPlugin);
    app.add_plugins(Input3dsPlugin);
    app.add_plugins(debug_input::DebugInputPlugin);
    app.add_plugins(audio::Audio3dsPlugin);
    app.add_systems(Startup, setup_scene);
    // app.add_systems(Startup, play_music);

    app.world_mut().insert_non_send_resource(hid);
    app.world_mut()
        .insert_non_send_resource(TextureStorage::new());

    // First update triggers Startup systems
    app.update();

    while apt.main_loop() {
        app.update();

        if app.world().resource::<ExitRequested>().0 {
            break;
        }

        // Read GPU resources and texture storage before entering render closure
        let world = app.world();
        let gpu = world.non_send_resource::<GpuResources>();
        let tex_storage = world.non_send_resource::<TextureStorage>();

        instance.render_frame_with(|mut frame| {
            top_target.clear(ClearFlags::ALL, CLEAR_COLOR, 0);
            frame.select_render_target(&mut top_target).unwrap();

            for batch in &gpu.draw_batches {
                match batch {
                    DrawBatch::Textured {
                        texture_handle,
                        buf_info,
                    } => {
                        frame.bind_program(&gpu.textured_program);
                        frame.bind_vertex_uniform(
                            gpu.textured_projection_idx,
                            &gpu.projection,
                        );
                        frame.set_texenvs(&[gpu.textured_texenv]);
                        frame.set_attr_info(&gpu.textured_attr_info);
                        if let Some(tex) = tex_storage.get(texture_handle) {
                            frame.bind_texture(citro_tex::Index::Texture0, tex);
                        }
                        frame
                            .draw_arrays(buffer::Primitive::Triangles, buf_info, None)
                            .unwrap();
                    }
                    DrawBatch::Colored { buf_info } => {
                        frame.bind_program(&gpu.color_program);
                        frame.bind_vertex_uniform(
                            gpu.color_projection_idx,
                            &gpu.projection,
                        );
                        frame.set_texenvs(&[gpu.color_texenv]);
                        frame.set_attr_info(&gpu.color_attr_info);
                        frame
                            .draw_arrays(buffer::Primitive::Triangles, buf_info, None)
                            .unwrap();
                    }
                }
            }

            frame
        });
    }
}

fn setup_scene(mut commands: Commands, mut textures: NonSendMut<TextureStorage>) {
    // Background
    commands.spawn((
        ColorRect {
            width: 400.0,
            height: 240.0,
            color: [0.2, 0.3, 0.8],
        },
        Transform::from_xyz(200.0, 120.0, -10.0),
    ));

    // Test: same size as trainer, as red ColorRect
    commands.spawn((
        ColorRect {
            width: 128.0,
            height: 192.0,
            color: [1.0, 0.0, 0.0],
        },
        Transform::from_xyz(200.0, 120.0, -1.0),
    ));
}

fn play_music(mut commands: Commands) {
    commands.spawn((
        audio::StreamingAudio {
            path: "romfs:/SkyRuins.pcm".into(),
            sample_rate: 44100.0,
            stereo: false,
            looping: true,
        },
        PlayAudio,
    ));
}
