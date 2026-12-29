#pragma once
#include "remote_dashboard.hpp"
#include <array>

namespace abw::remote {
inline bool private_hotspot_address(std::uint32_t ip) noexcept {
    return (ip & 0xff000000u) == 0x0a000000u ||
           (ip & 0xfff00000u) == 0xac100000u ||
           (ip & 0xffff0000u) == 0xc0a80000u;
}
struct AdapterIdentity {
    std::uint64_t interface_id = 0;
    std::uint32_t ipv4 = 0; // Host order; derived from Windows, never headers.
    unsigned prefix = 0;
    bool operator_verified_hotspot = false;
};
class ApprovedEndpoint {
    AdapterIdentity selected_{};
    std::uint16_t port_ = 0;
    std::uint32_t mask_ = 0;
    ApprovedEndpoint(AdapterIdentity selected, std::uint16_t port, std::uint32_t mask)
        : selected_(selected), port_(port), mask_(mask) {}
public:
    static std::optional<ApprovedEndpoint> confirm(AdapterIdentity selected, std::uint16_t port,
                                                   bool explicit_local_confirmation) noexcept {
        if (!explicit_local_confirmation || !selected.operator_verified_hotspot ||
            !selected.interface_id || !private_hotspot_address(selected.ipv4) ||
            selected.prefix < 16 || selected.prefix > 30 || port < 1024)
            return std::nullopt;
        const auto mask = 0xffffffffu << (32u-selected.prefix);
        if ((selected.ipv4 & ~mask) == 0 || (selected.ipv4 & ~mask) == ~mask)
            return std::nullopt;
        return ApprovedEndpoint(selected, port, mask);
    }
    std::uint32_t ip() const noexcept { return selected_.ipv4; }
    std::uint16_t port() const noexcept { return port_; }
    bool still_matches(const AdapterIdentity& now) const noexcept {
        return now.operator_verified_hotspot && now.interface_id == selected_.interface_id &&
               now.ipv4 == selected_.ipv4 && now.prefix == selected_.prefix;
    }
    bool permits_peer(std::uint32_t peer) const noexcept {
        return private_hotspot_address(peer) && peer != selected_.ipv4 &&
               (peer & mask_) == (selected_.ipv4 & mask_) &&
               (peer & ~mask_) != 0 && (peer & ~mask_) != ~mask_;
    }
    std::string authority() const {
        return std::to_string(selected_.ipv4 >> 24) + "." +
               std::to_string((selected_.ipv4 >> 16) & 255u) + "." +
               std::to_string((selected_.ipv4 >> 8) & 255u) + "." +
               std::to_string(selected_.ipv4 & 255u) + ":" + std::to_string(port_);
    }
};
enum class ReadKind { Bytes, Closed, Timeout, Failed };
struct ReadChunk {
    ReadKind kind;
    std::size_t count = 0;
};
inline constexpr std::size_t max_dashboard_response = 16384;
inline constexpr auto remote_connection_budget = std::chrono::milliseconds(1000);
inline std::string dashboard_wire(DashboardReply reply) {
    if (reply.body.size() > max_dashboard_response) reply = {503, "text/plain; charset=utf-8", ""};
    std::string_view reason;
    switch (reply.status) {
    case 200: reason = "OK"; break;
    case 202: reason = "Accepted"; break;
    case 400: reason = "Bad Request"; break;
    case 401: reason = "Unauthorized"; break;
    case 403: reason = "Forbidden"; break;
    case 404: reason = "Not Found"; break;
    case 409: reason = "Conflict"; break;
    case 413: reason = "Payload Too Large"; break;
    default: reply.status = 503; reason = "Service Unavailable"; break;
    }
    auto kind = std::string_view("text/plain; charset=utf-8");
    for (auto allowed : {"text/html; charset=utf-8", "text/css; charset=utf-8",
                         "text/javascript; charset=utf-8", "application/json; charset=utf-8"})
        if (reply.content_type == allowed) kind = allowed;
    return std::string("HTTP/1.1 ") + std::to_string(reply.status) + " " + std::string(reason) +
           "\r\n" + std::string(dashboard_headers) + "Content-Type: " + std::string(kind) +
           "\r\nContent-Length: " + std::to_string(reply.body.size()) + "\r\n\r\n" + reply.body;
}
// One closed connection. Use one absolute deadline; still_verified must be
// supplied out of band. No request/credential bytes are logged or reflected.
template<class Read, class Write, class Now, class StillVerified, class Wake>
bool service_one(const ApprovedEndpoint& endpoint, std::uint32_t peer,
                 RemoteDashboardAdapter& dashboard, Read&& read, Write&& write,
                 Now&& now, StillVerified&& still_verified, Wake&& wake) {
    if (!endpoint.permits_peer(peer) || !still_verified()) return false;
    const auto deadline = now() + remote_connection_budget;
    std::array<char,512> buffer{};
    std::string request;
    request.reserve(max_request_bytes);
    struct Erase {
        std::string& request;
        std::array<char,512>& buffer;
        ~Erase() {
            if (!request.empty()) SecureZeroMemory(request.data(), request.size());
            SecureZeroMemory(buffer.data(), buffer.size());
        }
    } erase{request, buffer};
    for (;;) {
        if (now() >= deadline || !still_verified()) return false;
        const auto n = read(buffer.data(), buffer.size(), deadline);
        if (n.kind != ReadKind::Bytes || !n.count || n.count > buffer.size()) return false;
        if (n.count > max_request_bytes - request.size()) {
            return now() < deadline && still_verified() &&
                   write(dashboard_wire({413, "text/plain; charset=utf-8", ""}), deadline);
        }
        request.append(buffer.data(), n.count);
        const auto parsed = parse_http_request(request, true);
        if (parsed.status == ParseStatus::NeedMore) continue;
        if (now() >= deadline || !still_verified()) return false;
        auto reply = dashboard.dispatch(request, true, now());
        if (reply.wake_operator)
            wake(); // No payload; owner rechecks session and live adapter.
        const auto wire = dashboard_wire(std::move(reply));
        return now() < deadline && write(wire, deadline);
    }
}
}