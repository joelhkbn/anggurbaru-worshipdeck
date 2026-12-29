#pragma once

#include <charconv>
#include <cstddef>
#include <cstdint>
#include <optional>
#include <string_view>

namespace abw::remote {

// These facts must be obtained by the transport from trusted connection and
// framing metadata. They are not supplied by the browser.
struct TransportFacts {
    bool from_selected_hotspot = false;
    bool headers_and_body_length_unambiguous = false;
};

struct Request {
    TransportFacts transport;
    std::string_view method, target, host, authorization, origin, revision;
    std::size_t body_length = 0;
};

struct Session {
    std::string_view host, origin, viewer_token, operator_token;
    bool running = false;
};

struct LiveState {
    std::uint64_t revision = 0;
    bool live = false;
    bool controls_enabled = false;
    bool previous = false;
    bool forward = false;
};

enum class Role { None, Viewer, Operator };
enum class Direction { Previous, Forward };
struct Navigation {
    Direction direction;
    std::uint64_t revision;
};
struct Decision {
    int status;
    Role role = Role::None;
    bool state_read = false;
    bool show_control_flags = false;
    std::optional<Navigation> command{};
};

inline bool valid_token(std::string_view s) noexcept {
    if (s.size() != 32) return false;
    for (const unsigned char c : s)
        if (!((c >= '0' && c <= '9') || (c >= 'a' && c <= 'f'))) return false;
    return true;
}

inline bool token_equal(std::string_view a, std::string_view b) noexcept {
    if (a.size() != 32 || b.size() != 32) return false;
    unsigned int diff = 0;
    for (std::size_t i = 0; i < a.size(); ++i)
        diff |= static_cast<unsigned char>(a[i]) ^ static_cast<unsigned char>(b[i]);
    return diff == 0;
}

inline bool accepts(const LiveState& state, Direction direction) noexcept {
    return state.live && state.controls_enabled &&
           (direction == Direction::Previous ? state.previous : state.forward);
}

inline std::optional<std::uint64_t> parse_revision(std::string_view s) noexcept {
    if (s.empty()) return std::nullopt;
    std::uint64_t revision = 0;
    const auto end = s.data() + s.size();
    const auto parsed = std::from_chars(s.data(), end, revision, 10);
    if (parsed.ec != std::errc{} || parsed.ptr != end) return std::nullopt;
    return revision;
}

// Deliberately exposes only typed Previous/Forward; other operator actions
// do not exist at this boundary. No socket, parser of raw HTTP, UI or disk I/O.
inline Decision authorize(const Session& session, const LiveState& state,
                          const Request& req) noexcept {
    if (!session.running || session.host.empty() || session.origin.empty() ||
        !valid_token(session.viewer_token) || !valid_token(session.operator_token) ||
        token_equal(session.viewer_token, session.operator_token))
        return {503};
    if (!req.transport.from_selected_hotspot || req.host != session.host)
        return {403};
    if (!req.transport.headers_and_body_length_unambiguous)
        return {400};

    constexpr auto prefix = std::string_view("Bearer ");
    if (req.authorization.size() < prefix.size() ||
        req.authorization.substr(0, prefix.size()) != prefix)
        return {401};
    const auto token = req.authorization.substr(prefix.size());
    const bool viewer = token_equal(token, session.viewer_token);
    const bool op = token_equal(token, session.operator_token);
    if (viewer == op) return {401};
    const auto role = op ? Role::Operator : Role::Viewer;

    if (req.method == "GET" && req.target == "/api/state") {
        if (req.body_length) return {400, role};
        return {200, role, true, op && state.live && state.controls_enabled};
    }

    const bool previous = req.target == "/api/previous";
    if (req.method != "POST" || (!previous && req.target != "/api/forward"))
        return {404, role};
    if (!op || !state.live || !state.controls_enabled || req.origin != session.origin ||
        req.body_length != 0)
        return {403, role};

    const auto revision = parse_revision(req.revision);
    const auto direction = previous ? Direction::Previous : Direction::Forward;
    if (!revision || *revision != state.revision || !accepts(state, direction))
        return {409, role};
    return {202, role, false, false, Navigation{direction, *revision}};
}

// Call when dequeuing on the operator thread, using its current revision and
// authorization. After an accepted navigation, the next snapshot must
// increment the revision before a different queued command can run.
inline bool apply_allowed(bool local_operator_allows, bool same_running_session,
                          const LiveState& current, const Navigation& command) noexcept {
    return local_operator_allows && same_running_session &&
           current.revision == command.revision && accepts(current, command.direction);
}
}