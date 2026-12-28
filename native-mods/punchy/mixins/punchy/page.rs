// native_hooks::Game::native_settings (a hook point): Punchy!'s settings page.
fn punchy_page(
    game: &mut crate::game::Game<'_>,
    mod_id: &str,
    buttons: &mut Vec<String>,
) {
    crate::game::punchy::page(game, mod_id, buttons);
}
