use bevy::ecs::system::StaticSystemParam;
use bevy::ecs::system::lifetimeless::SRes;
use bevy::input::ButtonInput;
use bevy::prelude::*;
use ctru::services::hid::Hid;
use ctru::services::hid::KeyPad;
use leafwing_input_manager::InputControlKind;
use leafwing_input_manager::buttonlike::ButtonValue;
use leafwing_input_manager::clashing_inputs::BasicInputs;
use leafwing_input_manager::plugin::InputManagerSystem;
use leafwing_input_manager::prelude::serde_typetag;
use leafwing_input_manager::user_input::updating::{CentralInputStore, UpdatableInput};
use leafwing_input_manager::user_input::{Buttonlike, UserInput};
use serde::{Deserialize, Serialize};

/// 3DS button enum for use with Bevy's `ButtonInput<Button3ds>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Reflect, Serialize, Deserialize)]
pub enum Button3ds {
    A,
    B,
    X,
    Y,
    L,
    R,
    ZL,
    ZR,
    Start,
    Select,
    DPadUp,
    DPadDown,
    DPadLeft,
    DPadRight,
}

impl UserInput for Button3ds {
    fn kind(&self) -> InputControlKind {
        InputControlKind::Button
    }
    fn decompose(&self) -> BasicInputs {
        BasicInputs::Simple(Box::new(*self))
    }
}

#[serde_typetag]
impl Buttonlike for Button3ds {
    fn get_pressed(&self, input_store: &CentralInputStore, _gamepad: Entity) -> Option<bool> {
        input_store.pressed(self)
    }
}

impl UpdatableInput for Button3ds {
    type SourceData = SRes<ButtonInput<Button3ds>>;

    fn compute(
        mut central_input_store: ResMut<CentralInputStore>,
        source_data: StaticSystemParam<Self::SourceData>,
    ) {
        for button in source_data.get_pressed() {
            central_input_store.update_buttonlike(*button, ButtonValue::from_pressed(true));
        }
        for button in source_data.get_just_released() {
            central_input_store.update_buttonlike(*button, ButtonValue::from_pressed(false));
        }
    }
}

/// Circle Pad analog stick state (normalized to -1.0..1.0).
#[derive(Resource, Default, Debug)]
pub struct CirclePad {
    pub x: f32,
    pub y: f32,
}

/// C-Stick analog state (normalized to -1.0..1.0).
#[derive(Resource, Default, Debug)]
pub struct CStick {
    pub x: f32,
    pub y: f32,
}

/// Whether the app should exit (set when START is pressed).
#[derive(Resource, Default)]
pub struct ExitRequested(pub bool);

const BUTTON_MAP: &[(KeyPad, Button3ds)] = &[
    (KeyPad::A, Button3ds::A),
    (KeyPad::B, Button3ds::B),
    (KeyPad::X, Button3ds::X),
    (KeyPad::Y, Button3ds::Y),
    (KeyPad::L, Button3ds::L),
    (KeyPad::R, Button3ds::R),
    (KeyPad::ZL, Button3ds::ZL),
    (KeyPad::ZR, Button3ds::ZR),
    (KeyPad::START, Button3ds::Start),
    (KeyPad::SELECT, Button3ds::Select),
    (KeyPad::DPAD_UP, Button3ds::DPadUp),
    (KeyPad::DPAD_DOWN, Button3ds::DPadDown),
    (KeyPad::DPAD_LEFT, Button3ds::DPadLeft),
    (KeyPad::DPAD_RIGHT, Button3ds::DPadRight),
];

fn update_3ds_input(
    mut hid: NonSendMut<Hid>,
    mut buttons: ResMut<ButtonInput<Button3ds>>,
    mut circle_pad: ResMut<CirclePad>,
    mut c_stick: ResMut<CStick>,
    mut exit: ResMut<ExitRequested>,
) {
    hid.scan_input();

    // Clear per-frame state
    buttons.clear();

    let keys_held = hid.keys_held();
    let keys_down = hid.keys_down();
    let keys_up = hid.keys_up();

    for &(keypad, button) in BUTTON_MAP {
        if keys_down.contains(keypad) {
            buttons.press(button);
        } else if keys_up.contains(keypad) {
            buttons.release(button);
        } else if keys_held.contains(keypad) {
            buttons.press(button);
        }
    }

    if keys_down.contains(KeyPad::START) {
        exit.0 = true;
    }

    // Circle Pad: raw range is roughly -156..156
    let (cx, cy) = hid.circlepad_position();
    circle_pad.x = (cx as f32 / 156.0).clamp(-1.0, 1.0);
    circle_pad.y = (cy as f32 / 156.0).clamp(-1.0, 1.0);

    // TODO: C-Stick not available in current ctru-rs API
    let _ = c_stick;
}

pub struct Input3dsPlugin;

impl Plugin for Input3dsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ButtonInput<Button3ds>>();
        app.init_resource::<CirclePad>();
        app.init_resource::<CStick>();
        app.init_resource::<ExitRequested>();
        app.add_systems(
            PreUpdate,
            update_3ds_input.before(InputManagerSystem::Unify),
        );
    }
}
