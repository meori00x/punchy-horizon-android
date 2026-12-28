// native_hooks::Game::native_render_hand_pose (a hook point, API 369): the
// supported way to move a first-person hand. A build that calls this hook gets
// the pose here; one that doesn't gets it from `item_pose.rs` instead.
#[allow(clippy::too_many_arguments)]
fn punchy_pose(
    hand: horizon_client::first_person::Hand,
    x: &mut f32,
    y: &mut f32,
    z: &mut f32,
    pitch: &mut f32,
    yaw: &mut f32,
    roll: &mut f32,
    scale: &mut f32,
) {
    crate::game::punchy::render_hand_pose(hand, x, y, z, pitch, yaw, roll, scale);
}
