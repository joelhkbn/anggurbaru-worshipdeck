#pragma once

#include "engine.hpp"
#include "remote_mailbox.hpp"
#include "remote_preview_catalog.hpp"

namespace abw::remote {

// UI-thread bridge. Worker receives only the bounded mailbox API. The actual
// engine (including Preview, notes and outputs) never enters a worker snapshot.
class RemoteEngineBridge {
public:
    using Clock = LocalRemoteMailbox::Clock;

private:
    struct Observed {
        std::wstring id; // Local identity only; never serialized.
        std::uint64_t queue_occurrence = 0; // Local only; never serialized.
        OperatorNow now;
        bool audience_held = false;
    };

    Engine& engine_;
    const std::thread::id owner_ = std::this_thread::get_id();
    LocalRemoteMailbox mailbox_;
    RemotePreviewCatalog preview_;
    std::optional<Observed> observed_;

    bool owner() const noexcept { return std::this_thread::get_id() == owner_; }

    static bool same(const Observed& a, const Observed& b) {
        return a.id == b.id && a.queue_occurrence == b.queue_occurrence &&
               a.audience_held == b.audience_held &&
               a.now.has_live == b.now.has_live &&
               a.now.local_controls_enabled == b.now.local_controls_enabled &&
               a.now.mask == b.now.mask &&
               a.now.slide_index == b.now.slide_index &&
               a.now.slide_count == b.now.slide_count;
    }

    Observed capture(bool operator_allows) const {
        Observed m{};
        if (engine_.live) {
            m.id = engine_.live->id;
            m.queue_occurrence = engine_.live->queueToken;
            m.now.has_live = true;
            m.now.slide_index = engine_.liveIndex;
            m.now.slide_count = engine_.live->slides.size();
        }
        m.audience_held = engine_.pending;
        m.now.local_controls_enabled = operator_allows && !m.audience_held;
        switch (engine_.mode) {
        case Mode::Normal: m.now.mask = LiveMask::Normal; break;
        case Mode::Black: m.now.mask = LiveMask::Black; break;
        case Mode::Clear: m.now.mask = LiveMask::Clear; break;
        case Mode::Logo: m.now.mask = LiveMask::Logo; break;
        }
        return m;
    }

    bool sync(bool operator_allows, bool replaced) {
        if (!owner()) return false;
        auto next = capture(operator_allows);
        if (!replaced && observed_ && same(*observed_, next)) return true;
        if (!mailbox_.publish(next.now)) {
            observed_.reset();
            return false;
        }
        observed_ = std::move(next);
        return true;
    }

public:
    explicit RemoteEngineBridge(Engine& ui_engine) : engine_(ui_engine) {}
    RemoteEngineBridge(const RemoteEngineBridge&) = delete;
    RemoteEngineBridge& operator=(const RemoteEngineBridge&) = delete;

    bool start(std::string_view authority, bool opt_in, bool adapter_verified,
               bool operator_allows, FillRandom fill = system_fill) {
        if (!owner()) return false;
        observed_.reset();
        preview_.clear();
        return mailbox_.start(authority, opt_in, adapter_verified, fill) &&
               sync(operator_allows, true);
    }

    bool revoke() {
        if (!owner()) return false;
        observed_.reset();
        preview_.clear();
        return mailbox_.revoke();
    }

    std::string qr_token_for_local_ui(Role role) const {
        return mailbox_.local_qr_token(role);
    }

    bool set_preview_catalog(std::vector<PreviewEntry> entries, PreviewApply apply) {
        if (!owner() || qr_token_for_local_ui(Role::Operator).empty()) return false;
        return preview_.set(std::move(entries), std::move(apply));
    }

    void clear_preview_catalog() { preview_.clear(); }

    bool preview_operator(const Request& req) const { return mailbox_.preview_operator(req); }
    bool preview_available(const Request& req) const {
        return mailbox_.preview_operator(req) && preview_.enabled();
    }

    PreviewReply offer_preview(const Request& req, Clock::time_point now) {
        if (!mailbox_.preview_operator(req, req.method == "POST")) return {403};
        return preview_.dispatch(req, now);
    }

    bool preview_wakeup(Clock::time_point now) { return preview_.take(now); }

    // Required after local Go Live, Stop, reselection or replacing a Live
    // item/snapshot, even if its ID and slide index have not changed. The local
    // operator must call this in the same UI turn as the engine mutation.
    bool local_live_replaced(bool operator_allows) {
        return sync(operator_allows, true);
    }

    // For changed mode, navigation index and controls; unchanged timer/paint
    // callbacks are cheap and do not discard a pending command or revision.
    bool local_state_changed(bool operator_allows) {
        return sync(operator_allows, false);
    }

    MailboxReply offer(std::string_view bytes, bool verified_peer, Clock::time_point now) {
        return mailbox_.offer(bytes, verified_peer, now);
    }

    // Call on UI only after a no-payload wake. Revalidate local engine before
    // dequeue, consume only Previous/Forward on that current snapshot, and
    // publish immediately. An Audience hold vetoes navigation, but manually
    // leaving Audience closed is not a hold. Recovery is exclusively local.
    bool operator_wakeup(Clock::time_point now, bool operator_allows, bool adapter_verified) {
        if (!owner()) return false;
        if (!adapter_verified) {
            revoke();
            return false;
        }
        if (!sync(operator_allows, false)) return false;
        const auto direction = mailbox_.take(now, operator_allows && !engine_.pending, true);
        if (!direction) return false;
        const auto before = engine_.liveIndex;
        if (*direction == Direction::Forward) engine_.next();
        else engine_.previous();
        const auto moved = engine_.liveIndex != before;
        sync(operator_allows, true);
        return moved;
    }
};
}