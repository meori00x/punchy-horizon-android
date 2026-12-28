// Not a hook point: the matrix the empty arm is drawn with. As `item_pose.rs`.
fn punchy_arm_pose(left: bool, value: glam::Mat4) -> glam::Mat4 {
    crate::game::punchy::pose_matrix(left) * value
}
