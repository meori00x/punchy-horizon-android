// Not a hook point: the matrix the held item is drawn with. For a build whose
// `render_hand_pose` hook is never called, the pose is composed in here
// instead — in hand view space, before the item's own pose.
fn punchy_item_pose(left: bool, value: glam::Mat4) -> glam::Mat4 {
    crate::game::punchy::pose_matrix(left) * value
}
