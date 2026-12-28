// Not a hook point: the first-person hand's own draw. Its first line records
// which arm the main hand is on, which `pose_matrix` needs to tell the two
// hands apart when the pose has to be applied to the hand's matrix.
fn punchy_hand_geometry(game: &mut crate::game::Game<'_>) {
    crate::game::punchy::hand_geometry(game);
}
