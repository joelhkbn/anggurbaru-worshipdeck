#pragma once

#include "remote_session.hpp"
#include <chrono>
#include <mutex>
#include <thread>

namespace abw::remote {

// Never includes an engine Item, arbitrary text, path, operator notes, private
// stage data, or a handle. Schema is intentionally narrow until the UI supplies
// a separately reviewed audience-public projection.
enum class LiveMask { Normal, Black, Clear, Logo };

struct SanitizedNow {
    LiveMask mask = LiveMask::Normal;
    std::uint64_t revision = 0;
    bool has_live = false;
    bool controls_enabled = false;
    bool previous = false;
    bool forward = false;
    std::size_t slide_number = 0; // 1-based; 0 when no public slide.
    std::size_t slide_count = 0;
};

struct OperatorNow {
    bool has_live = false;
    bool local_controls_enabled = false;
    std::optional<LiveMask> mask{}; // Unknown mode never grants navigation.
    std::size_t slide_index = 0; // 0-based.
    std::size_t slide_count = 0;
};

struct MailboxReply {
    ParseStatus parse;
    int status;
    std::optional<SanitizedNow> state{};
    bool wake_operator = false; // Post a no-payload UI wake on 202 only.
};

class LocalRemoteMailbox {
public:
    using Clock = std::chrono::steady_clock;
    static constexpr auto command_max_age = std::chrono::milliseconds(900);

private:
    struct Pending {
        BoundNavigation command;
        Clock::time_point issued;
    };

    const std::thread::id owner_ = std::this_thread::get_id();
    mutable std::mutex mutex_;
    LocalRemoteSession session_;
    SanitizedNow now_;
    std::optional<Pending> pending_;
    std::uint64_t revision_ = 0;

    bool owner() const noexcept { return std::this_thread::get_id() == owner_; }

    void clear_locked() noexcept {
        pending_.reset();
        now_ = {};
        now_.revision = revision_;
    }

    bool advance_locked() noexcept {
        if (revision_ == std::numeric_limits<std::uint64_t>::max()) {
            session_.revoke();
            clear_locked();
            return false;
        }
        ++revision_;
        return true;
    }

    static SanitizedNow sanitize(const OperatorNow& input, std::uint64_t revision) noexcept {
        SanitizedNow s;
        s.revision = revision;
        if (!input.has_live || input.slide_count == 0 ||
            input.slide_index >= input.slide_count)
            return s;
        s.has_live = true;
        s.slide_count = input.slide_count;
        s.slide_number = input.slide_index + 1;
        s.mask = input.mask.value_or(LiveMask::Normal);
        s.controls_enabled = input.local_controls_enabled && input.mask == LiveMask::Normal;
        s.previous = s.controls_enabled && s.slide_number > 1;
        s.forward = s.controls_enabled && s.slide_number < s.slide_count;
        return s;
    }

    static LiveState policy_state(const SanitizedNow& now) noexcept {
        return {now.revision, now.has_live, now.controls_enabled, now.previous, now.forward};
    }

    static SanitizedNow mask(SanitizedNow copy, bool controls_visible) noexcept {
        if (!controls_visible)
            copy.controls_enabled = copy.previous = copy.forward = false;
        return copy;
    }

public:
    bool preview_operator(const Request& req, bool write = false) const {
        const std::lock_guard<std::mutex> lock(mutex_);
        return session_.preview_operator(req, write);
    }

    LocalRemoteMailbox() = default;
    LocalRemoteMailbox(const LocalRemoteMailbox&) = delete;
    LocalRemoteMailbox& operator=(const LocalRemoteMailbox&) = delete;

    // UI owner only. Replace the previous session, discard any pending command,
    // and do not publish stale state after start. This type outlives its worker;
    // worker must be joined before destructor runs.
    bool start(std::string_view authority, bool local_opt_in, bool verified_hotspot,
               FillRandom fill = system_fill) {
        if (!owner()) return false;
        const std::lock_guard<std::mutex> lock(mutex_);
        clear_locked();
        if (!advance_locked()) return false;
        now_.revision = revision_;
        return session_.start(authority, local_opt_in, verified_hotspot, fill);
    }

    bool revoke() {
        if (!owner()) return false;
        const std::lock_guard<std::mutex> lock(mutex_);
        session_.revoke();
        clear_locked();
        return true;
    }

    // UI owner only; return secret only to the local QR renderer. Minimize
    // copy lifetime and never log it or include it in a server response.
    std::string local_qr_token(Role role) const {
        if (!owner()) return {};
        const std::lock_guard<std::mutex> lock(mutex_);
        return std::string(session_.token_for_local_qr(role));
    }

    // Call on a real engine-state mutation (not every repaint/clock tick),
    // including changes to permissions, presentation mode, or selected item.
    // Even a different item at the same index must invalidate older commands.
    bool publish(const OperatorNow& input) {
        if (!owner()) return false;
        const std::lock_guard<std::mutex> lock(mutex_);
        if (!session_.running() || !advance_locked()) return false;
        now_ = sanitize(input, revision_);
        pending_.reset();
        return true;
    }

    // Worker may authenticate and offer one command. Never mutates engine,
    // owns no window/handles, and does not trust user-supplied peer labels.
    MailboxReply offer(std::string_view bytes, bool verified_peer, Clock::time_point now) {
        const std::lock_guard<std::mutex> lock(mutex_);
        const auto r = session_.inspect(bytes, verified_peer, policy_state(now_));
        if (r.authorization.state_read)
            return {r.parse, r.authorization.status, mask(now_, r.authorization.show_control_flags)};
        if (!r.command) return {r.parse, r.authorization.status};
        if (pending_) {
            // A fresh request may fill a stale slot, but never replace a live
            // queued command or change which action the UI receives.
            if (now < pending_->issued || now - pending_->issued <= command_max_age)
                return {r.parse, 409};
            pending_.reset();
        }
        pending_ = Pending{*r.command, now};
        return {r.parse, 202, {}, true};
    }

    // UI only, in the no-payload notification handler. Recheck actual local
    // permissions and trusted adapter liveness; apply direction immediately in
    // the same UI turn, then publish the new snapshot even if navigation failed.
    // No engine API is called here and no remote may call this successfully.
    std::optional<Direction> take(Clock::time_point now, bool local_can_control,
                                  bool adapter_still_verified) {
        if (!owner()) return std::nullopt;
        const std::lock_guard<std::mutex> lock(mutex_);
        if (!adapter_still_verified) {
            session_.revoke();
            clear_locked();
            return std::nullopt;
        }
        if (!pending_) return std::nullopt;
        const auto pending = *pending_;
        pending_.reset();
        if (now < pending.issued || now - pending.issued > command_max_age ||
            !session_.can_apply(pending.command, policy_state(now_), local_can_control))
            return std::nullopt;
        if (!advance_locked()) return std::nullopt;
        now_.revision = revision_;
        now_.controls_enabled = now_.previous = now_.forward = false;
        return pending.command.navigation.direction;
    }
};
}