use bevy::prelude::*;
use leafwing_input_manager::InputControlKind;
use leafwing_input_manager::prelude::*;
use leafwing_input_manager::user_input::updating::InputRegistration;

use crate::input::Button3ds;
use crate::render::{Sprite, TextureStorage};

const SPEED: f32 = 80.0;
const SCREEN_W: f32 = 400.0;
const SCREEN_H: f32 = 240.0;

#[derive(Actionlike, Reflect, Clone, Debug, PartialEq, Eq, Hash)]
pub enum PlayerAction {
    MoveUp,
    MoveDown,
    MoveLeft,
    MoveRight,
}

#[derive(Component)]
pub struct Player;

fn setup_player(mut commands: Commands, mut textures: NonSendMut<TextureStorage>) {
    let (handle, section) = textures.load_png("romfs:/icon.png");

    let input_map = InputMap::default()
        .with(PlayerAction::MoveUp, Button3ds::DPadUp)
        .with(PlayerAction::MoveDown, Button3ds::DPadDown)
        .with(PlayerAction::MoveLeft, Button3ds::DPadLeft)
        .with(PlayerAction::MoveRight, Button3ds::DPadRight);

    commands.spawn((
        Player,
        Sprite { handle, section },
        Transform::from_xyz(200.0, 120.0, 1.0),
        input_map,
        ActionState::<PlayerAction>::default(),
    ));
}

fn move_player(
    mut query: Query<(&ActionState<PlayerAction>, &mut Transform), With<Player>>,
    time: Res<Time>,
) {
    let Ok((action_state, mut transform)) = query.single_mut() else {
        return;
    };
    let dt = time.delta_secs();

    if action_state.pressed(&PlayerAction::MoveUp) {
        transform.translation.y -= SPEED * dt;
    }
    if action_state.pressed(&PlayerAction::MoveDown) {
        transform.translation.y += SPEED * dt;
    }
    if action_state.pressed(&PlayerAction::MoveLeft) {
        transform.translation.x -= SPEED * dt;
    }
    if action_state.pressed(&PlayerAction::MoveRight) {
        transform.translation.x += SPEED * dt;
    }

    transform.translation.x = transform.translation.x.clamp(0.0, SCREEN_W);
    transform.translation.y = transform.translation.y.clamp(0.0, SCREEN_H);
}

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(InputManagerPlugin::<PlayerAction>::default());
        app.register_input_kind::<Button3ds>(InputControlKind::Button);
        app.add_systems(Startup, setup_player);
        app.add_systems(Update, move_player);
    }
}
