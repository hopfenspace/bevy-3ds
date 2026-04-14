use bevy::input::ButtonInput;
use bevy::prelude::*;

use crate::input::Button3ds;
use crate::input::CirclePad;

fn print_buttons(buttons: Res<ButtonInput<Button3ds>>, pad: Res<CirclePad>) {
    for button in [
        Button3ds::A,
        Button3ds::B,
        Button3ds::X,
        Button3ds::Y,
        Button3ds::L,
        Button3ds::R,
        Button3ds::ZL,
        Button3ds::ZR,
        Button3ds::Start,
        Button3ds::Select,
        Button3ds::DPadUp,
        Button3ds::DPadDown,
        Button3ds::DPadLeft,
        Button3ds::DPadRight,
    ] {
        if buttons.just_pressed(button) {
            println!("{button:?} pressed");
        }
        if buttons.just_released(button) {
            println!("{button:?} released");
        }
    }

    if pad.x.abs() > 0.1 || pad.y.abs() > 0.1 {
        println!("CirclePad: {:.2}, {:.2}", pad.x, pad.y);
    }
}

fn print_fps(time: Res<Time>, mut acc: Local<(f32, u32)>) {
    acc.0 += time.delta_secs();
    acc.1 += 1;
    if acc.0 >= 1.0 {
        let fps = acc.1 as f32 / acc.0;
        println!("\x1b[0;0HFPS: {fps:.1}  ");
        acc.0 = 0.0;
        acc.1 = 0;
    }
}

pub struct DebugInputPlugin;

impl Plugin for DebugInputPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (print_buttons, print_fps));
    }
}
