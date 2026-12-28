// native_hooks::Game::native_key (a hook point): the inspect key, which the
// player can rebind in Controls.
fn punchy_key(game: &mut crate::game::Game<'_>, key: &str, pressed: bool) {
    let bound = game.native_mod_key(
        crate::game::punchy::MOD_ID,
        crate::game::punchy::INSPECT_KEY,
        crate::game::punchy::INSPECT_DEFAULT,
    );
    if key == bound {
        crate::game::punchy::on_inspect(pressed);
    }
}
