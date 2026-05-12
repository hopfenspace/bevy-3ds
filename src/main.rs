#![feature(allocator_api)]

mod audio;
mod debug_input;
mod input;
mod render;

use crate::render::{BevyWorld, Sprite};
use audio::PlayAudio;
use bevy::app::ScheduleRunnerPlugin;
use bevy::app::TaskPoolPlugin;
use bevy::diagnostic::FrameCountPlugin;
use bevy::platform::time::Instant;
use bevy::prelude::*;
use bevy::time::TimePlugin;
use citro2d::color::Rgba;
use citro2d::texture::Texture;
use citro2d::C2d;
use ctru::prelude::*;
use input::ExitRequested;
use input::Input3dsPlugin;
use render::{ColorRect, TextureStorage};

const CLEAR_COLOR: Rgba = Rgba {
    r: 0x68,
    g: 0xB0,
    b: 0xD8,
    a: 0xFF,
};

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

    let mut c2d = C2d::init().unwrap();

    let top_target = c2d
        .create_screen_target(gfx.top_screen.borrow_mut())
        .unwrap();

    let mut app = App::new();
    app.add_plugins(TaskPoolPlugin::default());
    app.add_plugins(FrameCountPlugin);
    app.add_plugins(TimePlugin);
    app.add_plugins(ScheduleRunnerPlugin::run_once());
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

        let world = app.world_mut();
        c2d.draw_with_clear(CLEAR_COLOR, &top_target, |ctx| {
            ctx.draw(BevyWorld { world })
        })
        .unwrap();
    }
}

fn setup_scene(mut commands: Commands, mut textures: NonSendMut<TextureStorage>) {
    // Background
    commands.spawn((
        ColorRect {
            width: 400.0,
            height: 240.0,
            color: Rgba::WHITE,
        },
        Transform::from_xyz(0.0, 120.0, -1.0),
    ));

    // Test: same size as trainer, as red ColorRect
    commands.spawn((
        ColorRect {
            width: 128.0,
            height: 192.0,
            color: Rgba::RED,
        },
        Transform::from_xyz(200.0, 120.0, 0.0),
    ));

    let (handle, section) = textures.load_png("romfs:/icon.png");
    commands.spawn((
        Sprite { handle, section },
        Transform::from_xyz(0.0, 0.0, 1.0),
    ));
}

fn play_music(mut commands: Commands) {
    // commands.spawn((
    //     audio::StreamingAudio {
    //         path: "romfs:/SkyRuins.pcm".into(),
    //         sample_rate: 44100.0,
    //         stereo: false,
    //         looping: true,
    //     },
    //     PlayAudio,
    // ));
}
