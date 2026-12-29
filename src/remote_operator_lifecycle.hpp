#pragma once

#include "remote_engine_bridge.hpp"

namespace abw::remote {

struct LocalRemoteReadiness {
    bool adapter_verified = false; // From the actual future transport, never the message.
    bool operator_opted_in = false;
    bool operator_window_enabled = false;
};

struct RemoteUiWake {
    bool update_live_selection = false;
    bool repaint = false;
};

// Default contains no bridge and cannot start or bind anything. A future
// transport may supply a pre-existing UI-owned bridge at construction time;
// it must stop/join its worker before the bridge and operator window die.
class OperatorRemoteLifecycle {
    RemoteEngineBridge* connected_owner_ = nullptr;

    bool ready(const LocalRemoteReadiness& state) {
        if (!connected_owner_) return false;
        if (!state.adapter_verified || !state.operator_opted_in) {
            connected_owner_->revoke();
            return false;
        }
        return true;
    }

public:
    OperatorRemoteLifecycle() = default;
    explicit OperatorRemoteLifecycle(RemoteEngineBridge& connected_owner) noexcept
        : connected_owner_(&connected_owner) {}

    // Refresh only when the bridge detects a real local state change.
    bool on_snapshot(const LocalRemoteReadiness& state) {
        return ready(state) && connected_owner_->local_state_changed(state.operator_window_enabled);
    }

    // Go Live / Stop call this explicitly even if an item's identity repeats.
    bool on_live_replaced(const LocalRemoteReadiness& state) {
        return ready(state) && connected_owner_->local_live_replaced(state.operator_window_enabled);
    }

    // The Win32 message contains no action, token or state. The flag/pending
    // slot lives in the bridge; stray or duplicate wakes cannot invent a move.
    // A real listener may only post WM_APP with wParam/lParam == 0 when offer()
    // returned wake_operator=true. Mailbox revalidates current state on take.
    RemoteUiWake on_wakeup(std::uintptr_t wparam, std::intptr_t lparam,
                           RemoteEngineBridge::Clock::time_point now,
                           const LocalRemoteReadiness& state) {
        if (wparam || lparam || !ready(state)) return {};
        const auto moved = connected_owner_->operator_wakeup(now, state.operator_window_enabled,
                                                              state.adapter_verified);
        return {moved, moved};
    }

    void close() {
        if (connected_owner_) connected_owner_->revoke();
    }
};
}