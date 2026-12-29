#pragma once

namespace abw::operator_shortcuts {
enum class Action { None, Black, Clear, Logo, Save };

// Match the established Rust operator bindings exactly. AltGr must not
// trigger commands and Ctrl+C always belongs to the focused control.
constexpr Action classify(unsigned key, bool control, bool shift, bool alt,
                          bool hasLive, bool hasSchedule) noexcept {
    if (!control || alt) return Action::None;
    if (key == 'S' && !shift && hasSchedule) return Action::Save;
    if (!hasLive) return Action::None;
    if (key == 'B' && !shift) return Action::Black;
    if (key == 'C' && shift) return Action::Clear;
    if (key == 'L' && !shift) return Action::Logo;
    return Action::None;
}
}
