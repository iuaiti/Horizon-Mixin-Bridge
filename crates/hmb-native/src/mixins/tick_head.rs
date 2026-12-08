//! HEAD mixin helper for `tick_block_entities` (see horizon-mod.toml).
//! Holds exactly one fn and no `use` lines: injected into the target module,
//! so `Game` resolves there. Observes entry only; never cancels.

fn tick_head(_game: &mut Game<'_>) {}
