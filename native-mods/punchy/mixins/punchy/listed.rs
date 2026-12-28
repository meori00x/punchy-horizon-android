// native_hooks::Game::native_mods (a hook point): Punchy!'s row in Options > Mods.
fn punchy_listed(mods: &mut Vec<crate::mod_api::NativeMod>) {
    crate::game::punchy::listed(mods);
}
