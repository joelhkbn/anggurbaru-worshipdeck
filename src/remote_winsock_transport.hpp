#pragma once

#include <winsock2.h> // Keep before other Win32 headers.
#include "remote_transport_policy.hpp"
#include <algorithm>
#include <atomic>
#include <utility>
#include <climits>

namespace abw::remote {
enum class PollRemote { Stopped, Waiting, Completed, AdapterLost, SocketFailed };

// Owned by one transport worker; only request_stop() may be called from
// another thread. It neither initializes WinSock nor binds merely by being
// constructed. Stop ingress/revoke on the UI, signal, join, then destroy.
class WinSockRemoteTransport {
    using Clock = RemoteEngineBridge::Clock;
    struct ScopedSocket {
        SOCKET handle = INVALID_SOCKET;
        ~ScopedSocket() { close(); }
        ScopedSocket() = default;
        ScopedSocket(const ScopedSocket&) = delete;
        ScopedSocket& operator=(const ScopedSocket&) = delete;
        void close() noexcept {
            if (handle != INVALID_SOCKET) closesocket(std::exchange(handle, INVALID_SOCKET));
        }
    };

    ScopedSocket listener_;
    std::optional<ApprovedEndpoint> endpoint_;
    bool winsock_ = false;
    std::atomic<bool> stopping_{false};

    static bool nonblocking(SOCKET s) noexcept {
        u_long on = 1;
        return ioctlsocket(s, FIONBIO, &on) == 0;
    }

    enum class Readiness { Wait, Ready, Cancelled, Failed };

    template<class Valid>
    static Readiness ready(SOCKET s, bool writing, Clock::time_point deadline, Valid&& valid) {
        while (valid()) {
            const auto left = deadline - Clock::now();
            if (left <= Clock::duration::zero()) return Readiness::Wait;
            const auto micros = std::min<std::chrono::microseconds::rep>(25000,
                std::chrono::duration_cast<std::chrono::microseconds>(left).count());
            timeval timeout{0, static_cast<long>(std::max<std::chrono::microseconds::rep>(1, micros))};
            fd_set mask{};
            FD_ZERO(&mask);
            FD_SET(s, &mask);
            const auto r = select(0, writing ? nullptr : &mask, writing ? &mask : nullptr, nullptr, &timeout);
            if (r == SOCKET_ERROR) return Readiness::Failed;
            if (r > 0) return valid() ? Readiness::Ready : Readiness::Cancelled;
        }
        return Readiness::Cancelled;
    }

public:
    WinSockRemoteTransport() = default;
    ~WinSockRemoteTransport() {
        listener_.close();
        if (winsock_) WSACleanup();
    }
    WinSockRemoteTransport(const WinSockRemoteTransport&) = delete;
    WinSockRemoteTransport& operator=(const WinSockRemoteTransport&) = delete;

    // Called by future worker only after explicit local confirmation and a
    // fresh, independently verified interface snapshot. No ANY bind, reuse,
    // listening service registration, UPnP or firewall rule changes.
    bool open(const ApprovedEndpoint& approved, const AdapterIdentity& freshly_verified) noexcept {
        if (winsock_ || stopping_.load() || !approved.still_matches(freshly_verified)) return false;
        WSADATA data{};
        if (WSAStartup(MAKEWORD(2,2), &data) != 0) return false;
        winsock_ = true;
        if (data.wVersion != MAKEWORD(2,2)) return false;
        listener_.handle = socket(AF_INET, SOCK_STREAM, IPPROTO_TCP);
        if (listener_.handle == INVALID_SOCKET) return false;
        const BOOL exclusive = TRUE;
        if (setsockopt(listener_.handle, SOL_SOCKET, SO_EXCLUSIVEADDRUSE,
                       reinterpret_cast<const char*>(&exclusive), sizeof(exclusive)) != 0 ||
            !nonblocking(listener_.handle)) {
            listener_.close();
            return false;
        }
        sockaddr_in address{};
        address.sin_family = AF_INET;
        address.sin_port = htons(approved.port());
        address.sin_addr.s_addr = htonl(approved.ip());
        if (bind(listener_.handle, reinterpret_cast<const sockaddr*>(&address), sizeof(address)) != 0 ||
            listen(listener_.handle, 2) != 0 || stopping_.load()) {
            listener_.close();
            return false;
        }
        endpoint_ = approved;
        return true;
    }

    void request_stop() noexcept { stopping_.store(true); }

    // read_adapter returns trusted current OS identity (or nullopt); no tuple
    // from HTTP. UI must handle AdapterLost/SocketFailed as revoke+shutdown,
    // and hot unplug/adapter changes must not migrate a session automatically.
    template<class Adapter, class Wake>
    PollRemote poll_once(RemoteDashboardAdapter& dashboard, Adapter&& read_adapter, Wake&& wake) {
        if (stopping_.load() || !endpoint_ || listener_.handle == INVALID_SOCKET)
            return PollRemote::Stopped;
        const auto adapter_matches = [&] {
            const auto a = read_adapter();
            return a && endpoint_->still_matches(*a);
        };
        const auto valid = [&] { return !stopping_.load() && adapter_matches(); };
        const auto stopped_or_lost = [&] {
            if (stopping_.load()) { listener_.close(); return PollRemote::Stopped; }
            if (!adapter_matches()) { listener_.close(); return PollRemote::AdapterLost; }
            return PollRemote::Waiting;
        };
        auto status = stopped_or_lost();
        if (status != PollRemote::Waiting) return status;
        const auto listener_ready = ready(listener_.handle, false, Clock::now() + std::chrono::milliseconds(25), valid);
        if (listener_ready == Readiness::Failed) {
            listener_.close();
            return PollRemote::SocketFailed;
        }
        if (listener_ready != Readiness::Ready) return stopped_or_lost();
        sockaddr_in client_address{};
        int length = sizeof(client_address);
        ScopedSocket client;
        client.handle = accept(listener_.handle, reinterpret_cast<sockaddr*>(&client_address), &length);
        if (client.handle == INVALID_SOCKET) {
            if (WSAGetLastError() == WSAEWOULDBLOCK) return stopped_or_lost();
            listener_.close();
            return PollRemote::SocketFailed;
        }
        if (length != static_cast<int>(sizeof(client_address)) || client_address.sin_family != AF_INET || !nonblocking(client.handle))
            return PollRemote::Waiting;

        const auto read = [&](char* out, std::size_t cap, Clock::time_point deadline) -> ReadChunk {
            for (;;) {
                if (ready(client.handle, false, deadline, valid) != Readiness::Ready) return {ReadKind::Timeout};
                const auto n = recv(client.handle, out, static_cast<int>(cap), 0);
                if (n == 0) return {ReadKind::Closed};
                if (n > 0) return {ReadKind::Bytes, static_cast<std::size_t>(n)};
                if (WSAGetLastError() != WSAEWOULDBLOCK) return {ReadKind::Failed};
            }
        };
        const auto write = [&](std::string_view bytes, Clock::time_point deadline) {
            while (!bytes.empty()) {
                if (ready(client.handle, true, deadline, valid) != Readiness::Ready) return false;
                const auto n = send(client.handle, bytes.data(), static_cast<int>(bytes.size()), 0);
                if (n > 0) bytes.remove_prefix(static_cast<std::size_t>(n));
                else if (n == 0 || WSAGetLastError() != WSAEWOULDBLOCK) return false;
            }
            return true;
        };
        try {
            service_one(*endpoint_, ntohl(client_address.sin_addr.s_addr), dashboard, read, write,
                        [] { return Clock::now(); }, valid, wake);
        } catch (...) {
            // Catch only at the worker boundary; no request/exception text in logs.
            listener_.close();
            return PollRemote::SocketFailed;
        }
        status = stopped_or_lost();
        return status == PollRemote::Waiting ? PollRemote::Completed : status;
        // Client socket destructor closes: never consume a second request.
    }
};
}