#pragma once
#include "remote_winsock_transport.hpp"
#include "remote_adapter_selection.hpp"
#include "remote_operator_lifecycle.hpp"
#include <functional>
#include <memory>

namespace abw::remote {
// Owner methods are exclusively UI-thread. Inventory callable must be thread-safe;
// wake may only post a nonblocking, payload-free UI message. Do not persist either.
template<class Transport = WinSockRemoteTransport>
class RemoteCoordinator {
    struct Run {
        const OperatorIsolatedSelection selected;
        RemoteDashboardAdapter dashboard;
        Transport transport;
        std::atomic<bool> failed{false};
        std::thread worker;
        Run(OperatorIsolatedSelection s, RemoteEngineBridge& bridge)
            : selected(std::move(s)), dashboard(bridge, selected.endpoint().authority(), true, true) {}
    };
    const std::thread::id owner_ = std::this_thread::get_id();
    RemoteEngineBridge bridge_;
    OperatorRemoteLifecycle ui_{bridge_};
    std::unique_ptr<Run> run_;
public:
    using Inventory = std::function<AdapterInventory()>;
    using Wake = std::function<void()>;
private:
    const Inventory inventory_;
    const Wake wake_;
    bool owns() const noexcept { return std::this_thread::get_id() == owner_; }
    std::optional<AdapterIdentity> current(const OperatorIsolatedSelection& s) const noexcept {
        try { auto data = inventory_(); if (data.success) return s.current(data.rows); }
        catch (...) {}
        return std::nullopt;
    }
    bool ready() {
        if (!owns() || !run_) return false;
        if (!run_->failed.load() && current(run_->selected) && !run_->failed.load()) return true;
        stop();
        return false;
    }
public:
    RemoteCoordinator(Engine& engine, Inventory inventory, Wake wake)
        : bridge_(engine), inventory_(std::move(inventory)), wake_(std::move(wake)) {}
    // Destruction is an owner-thread invariant (same as the Engine/HWND).
    ~RemoteCoordinator() { if (run_ && !stop()) std::terminate(); }

    bool start(const AdapterCandidate& shown, std::uint16_t port,
               bool operator_certifies_isolated, bool clicked_start,
               bool allow_navigation, FillRandom fill = system_fill) {
        if (!owns() || run_ || !operator_certifies_isolated || !clicked_start || !wake_) return false;
        try {
            auto inventory = inventory_();
            if (!inventory.success) return false;
            auto picked = OperatorIsolatedSelection::confirm(shown, inventory.rows, port,
                                                               operator_certifies_isolated, clicked_start);
            if (!picked) return false;
            auto exact = current(*picked);
            if (!exact) return false;
            run_ = std::make_unique<Run>(std::move(*picked), bridge_);
            auto& r = *run_;
            if (!bridge_.start(r.selected.endpoint().authority(), true, true, allow_navigation, fill) ||
                !r.transport.open(r.selected.endpoint(), *exact)) {
                stop();
                return false;
            }
            r.worker = std::thread([this, &r] {
                try {
                    for (;;) {
                        const auto status = r.transport.poll_once(r.dashboard,
                            [&] { return current(r.selected); }, wake_);
                        if (status == PollRemote::Waiting || status == PollRemote::Completed) continue;
                        if (status == PollRemote::Stopped) return;
                        break;
                    }
                } catch (...) {}
                r.failed.store(true);
                try { wake_(); } catch (...) {} // Requests owner revocation, never an action.
            });
            return true;
        } catch (...) {
            stop();
            return false;
        }
    }
    bool stop() {
        if (!owns()) return false;
        if (!run_) return true;
        // Revoke/close ingress before stop/join; do not hold any gate while joining.
        run_->dashboard.shutdown_on_owner();
        run_->transport.request_stop();
        if (run_->worker.joinable()) run_->worker.join();
        run_.reset();
        return true;
    }
    bool set_preview_catalog(std::vector<PreviewEntry> entries, PreviewApply apply) {
        return ready() && bridge_.set_preview_catalog(std::move(entries), std::move(apply));
    }

    void clear_preview_catalog() { if (owns()) bridge_.clear_preview_catalog(); }

    std::string local_token(Role role) {
        return ready() ? bridge_.qr_token_for_local_ui(role) : std::string{};
    }
    bool on_snapshot(bool allow_navigation, bool replaced = false) {
        if (!ready()) return false;
        const LocalRemoteReadiness state{true, true, allow_navigation};
        return replaced ? ui_.on_live_replaced(state) : ui_.on_snapshot(state);
    }
    RemoteUiWake on_wakeup(std::uintptr_t wp, std::intptr_t lp,
                           RemoteEngineBridge::Clock::time_point now, bool allow_navigation) {
        if (wp || lp || !ready()) return {};
        auto result = ui_.on_wakeup(wp, lp, now, {true, true, allow_navigation});
        if (bridge_.preview_wakeup(now)) result.repaint = true;
        return result;
    }
};
}


