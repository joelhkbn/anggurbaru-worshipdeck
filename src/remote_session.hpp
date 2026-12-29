#pragma once

// This is a pure in-process policy adapter, except for Windows system RNG.
// It is not a listener and does not open sockets.
#include "remote_http_request.hpp"
#include <windows.h>
#include <bcrypt.h>
#include <array>
#include <limits>
#include <string>

namespace abw::remote {

using RandomBytes = std::array<unsigned char, 32>;
using FillRandom = bool (*)(RandomBytes&) noexcept;

inline bool system_fill(RandomBytes& bytes) noexcept {
    return BCryptGenRandom(nullptr, bytes.data(), static_cast<ULONG>(bytes.size()),
                           BCRYPT_USE_SYSTEM_PREFERRED_RNG) >= 0;
}

inline bool ipv4_authority(std::string_view s) noexcept {
    const auto colon = s.find(':');
    if (colon == s.npos || colon == 0 || s.size() > 21) return false;
    const auto ip = s.substr(0, colon);
    const auto port = s.substr(colon + 1);
    const auto parsed_port = parse_revision(port);
    if (!parsed_port || *parsed_port == 0 || *parsed_port > 65535 ||
        (port.size() > 1 && port.front() == '0'))
        return false;
    std::size_t pos = 0;
    for (unsigned i=0; i<4; ++i) {
        const auto next = ip.find('.', pos);
        if ((i == 3) != (next == ip.npos)) return false;
        const auto part = ip.substr(pos, next == ip.npos ? ip.size() - pos : next - pos);
        const auto number = parse_revision(part);
        if (!number || *number > 255 || part.size() > 3 ||
            (part.size() > 1 && part.front() == '0'))
            return false;
        if (i == 0 && (*number == 0 || *number == 127 || *number >= 224))
            return false;
        pos = next == ip.npos ? ip.size() : next + 1;
    }
    // Unicast authority syntax only. Binding to the verified hotspot interface
    // (not an arbitrary unicast address) remains a transport responsibility.
    return true;
}

struct BoundNavigation {
    Navigation navigation;
    std::uint64_t generation;
};

struct RemoteResult {
    ParseStatus parse = ParseStatus::Invalid;
    Decision authorization{400};
    std::optional<BoundNavigation> command{};
};

class LocalRemoteSession {
    using Token = std::array<char, 32>;
    Token viewer_{}, operator_{};
    std::string host_, origin_;
    std::uint64_t generation_ = 0;
    bool running_ = false;

    static std::string_view view(const Token& token) noexcept {
        return {token.data(), token.size()};
    }

    static void encode(const unsigned char* input, Token& dest) noexcept {
        constexpr auto hex = "0123456789abcdef";
        for (std::size_t i=0; i<dest.size()/2; ++i) {
            dest[2*i] = hex[input[i] >> 4];
            dest[2*i+1] = hex[input[i] & 15];
        }
    }

    Session policy_session() const noexcept {
        return {host_, origin_, view(viewer_), view(operator_), running_};
    }

public:
    LocalRemoteSession() = default;
    LocalRemoteSession(const LocalRemoteSession&) = delete;
    LocalRemoteSession& operator=(const LocalRemoteSession&) = delete;
    LocalRemoteSession(LocalRemoteSession&&) = delete;
    LocalRemoteSession& operator=(LocalRemoteSession&&) = delete;
    ~LocalRemoteSession() { revoke(); }

    // operator_opt_in and verified_hotspot must be established locally. Test
    // fill is permitted here for isolated unit tests; production uses system_fill.
    bool start(std::string_view selected_authority, bool operator_opt_in,
               bool verified_hotspot, FillRandom fill = system_fill) {
        // Copy before revoke as callers may pass an authority view returned from
        // this object. If allocation throws on an attempted rotate, fail closed.
        std::string authority;
        try {
            if (selected_authority.size() <= 21) authority.assign(selected_authority);
        } catch (...) {
            revoke();
            return false;
        }
        revoke();
        if (!operator_opt_in || !verified_hotspot || !fill || !ipv4_authority(authority) ||
            generation_ == std::numeric_limits<std::uint64_t>::max())
            return false;

        RandomBytes random{};
        struct EraseRandom {
            RandomBytes& bytes;
            ~EraseRandom() { SecureZeroMemory(bytes.data(), bytes.size()); }
        } erase{random};
        if (!fill(random)) return false;

        encode(random.data(), viewer_);
        encode(random.data() + 16, operator_);
        if (token_equal(view(viewer_), view(operator_))) {
            revoke();
            return false;
        }
        try {
            host_ = authority;
            origin_ = "http://" + authority;
        } catch (...) {
            revoke();
            return false;
        }
        ++generation_;
        running_ = true;
        return true;
    }

    void revoke() noexcept {
        running_ = false;
        SecureZeroMemory(viewer_.data(), viewer_.size());
        SecureZeroMemory(operator_.data(), operator_.size());
        host_.clear();
        origin_.clear();
        // Do not reset generation; a command from a stopped session must not
        // become valid if a different session is later started.
    }

    bool running() const noexcept { return running_; }
    std::string_view host() const noexcept { return host_; }
    // Export only for explicit local QR display, never log/disclose in state.
    std::string_view token_for_local_qr(Role role) const noexcept {
        if (!running_) return {};
        if (role == Role::Viewer) return view(viewer_);
        if (role == Role::Operator) return view(operator_);
        return {};
    }

    RemoteResult inspect(std::string_view bytes, bool from_verified_hotspot,
                         const LiveState& state) const noexcept {
        const auto parsed = parse_http_request(bytes, from_verified_hotspot);
        if (parsed.status != ParseStatus::Accepted)
            return {parsed.status, {parsed.status == ParseStatus::TooLarge ? 413 : 400}, {}};
        auto decision = authorize(policy_session(), state, parsed.request);
        std::optional<BoundNavigation> command;
        if (decision.command) command = BoundNavigation{*decision.command, generation_};
        // Prevent callers taking an unbound command and bypassing generation.
        decision.command.reset();
        return {parsed.status, decision, command};
    }

    bool preview_operator(Request req, bool write) const noexcept {
        if (req.body_length || (write && req.origin != origin_)) return false;
        req.method = "GET";
        req.target = "/api/state";
        const auto decision = authorize(policy_session(), {}, req);
        return decision.status == 200 && decision.role == Role::Operator;
    }

    bool can_apply(const BoundNavigation& command, const LiveState& current,
                   bool local_operator_allows) const noexcept {
        return apply_allowed(local_operator_allows,
                             running_ && command.generation == generation_,
                             current, command.navigation);
    }
};
}