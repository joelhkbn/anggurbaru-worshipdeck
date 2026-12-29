#pragma once

#include "remote_engine_bridge.hpp"
#include "remote_dashboard_assets.hpp"

namespace abw::remote {

// Responses are pure values. No I/O, listener, DNS, socket, filesystem, token
// storage, or HTTP header negotiation occurs here. Connection close is required.
struct DashboardReply {
    int status;
    std::string_view content_type = "text/plain; charset=utf-8";
    std::string body;
    bool wake_operator = false;
};

inline constexpr std::string_view dashboard_headers =
    "Cache-Control: no-store\r\n"
    "Referrer-Policy: no-referrer\r\n"
    "X-Content-Type-Options: nosniff\r\n"
    "X-Frame-Options: DENY\r\n"
    "Content-Security-Policy: default-src 'none'; script-src 'self'; style-src 'self'; "
    "connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'\r\n"
    "Connection: close\r\n";

inline std::string public_json(const SanitizedNow& s, bool preview_enabled = false, bool remote_operator = false) {
    // Revision goes as a decimal string so JS cannot round a 64-bit integer.
    const auto boolean = [](bool value) { return value ? "true" : "false"; };
    const char* mask = "normal";
    switch (s.mask) {
    case LiveMask::Normal: break;
    case LiveMask::Black: mask = "black"; break;
    case LiveMask::Clear: mask = "clear"; break;
    case LiveMask::Logo: mask = "logo"; break;
    }
    return std::string("{\"revision\":\"") + std::to_string(s.revision) +
           "\",\"hasLive\":" + boolean(s.has_live) +
           ",\"controlsEnabled\":" + boolean(s.controls_enabled) +
           ",\"previous\":" + boolean(s.previous) + ",\"forward\":" + boolean(s.forward) +
           ",\"mask\":\"" + mask + "\",\"slideNumber\":" + std::to_string(s.slide_number) +
           ",\"slideCount\":" + std::to_string(s.slide_count) +
           ",\"remoteOperator\":" + boolean(remote_operator) + ",\"previewEnabled\":" + boolean(preview_enabled) + "}";
}

class RemoteDashboardAdapter {
    RemoteEngineBridge& bridge_;
    const std::thread::id owner_ = std::this_thread::get_id();
    const std::string authority_;
    std::mutex gate_;
    bool accepting_ = false;

public:
    // The operator must already have activated the real bridge on a verified
    // hotspot before providing readiness. No server or worker starts here.
    RemoteDashboardAdapter(RemoteEngineBridge& bridge, std::string_view authority,
                           bool operator_opted_in, bool adapter_verified)
        : bridge_(bridge), authority_(authority),
          accepting_(operator_opted_in && adapter_verified && ipv4_authority(authority_)) {}
    RemoteDashboardAdapter(const RemoteDashboardAdapter&) = delete;
    RemoteDashboardAdapter& operator=(const RemoteDashboardAdapter&) = delete;

    DashboardReply dispatch(std::string_view raw, bool trusted_peer,
                            RemoteEngineBridge::Clock::time_point now) {
        const std::lock_guard<std::mutex> guard(gate_);
        if (!accepting_) return {503, "text/plain; charset=utf-8", "Sesi berakhir."};
        const auto parse = parse_http_request(raw, trusted_peer);
        if (parse.status != ParseStatus::Accepted)
            return {parse.status == ParseStatus::TooLarge ? 413 : 400,
                    "text/plain; charset=utf-8", "Permintaan tidak valid."};
        const auto& req = parse.request;
        if (!req.transport.from_selected_hotspot || req.host != authority_)
            return {403, "text/plain; charset=utf-8", "Tidak diizinkan."};
        if (req.method == "GET") {
            if (req.target == "/") return {200, "text/html; charset=utf-8", std::string(dashboard_html)};
            if (req.target == "/remote.css")
                return {200, "text/css; charset=utf-8", std::string(dashboard_css)};
            if (req.target == "/remote.js")
                return {200, "text/javascript; charset=utf-8", std::string(dashboard_js)};
        }
        constexpr auto preview = std::string_view("/api/preview/");
        constexpr auto preview_status = std::string_view("/api/preview-status/");
        if (req.target == "/api/catalog" || req.target.substr(0, preview.size()) == preview ||
            req.target.substr(0, preview_status.size()) == preview_status) {
            const auto picked = bridge_.offer_preview(req, now);
            const auto type = picked.status == 200 || picked.status == 202
                ? "application/json; charset=utf-8" : "text/plain; charset=utf-8";
            return {picked.status, type, picked.body, picked.wake};
        }
        const auto policy = bridge_.offer(raw, trusted_peer, now);
        if (policy.state) return {policy.status, "application/json; charset=utf-8",
                                  public_json(*policy.state, bridge_.preview_available(req), bridge_.preview_operator(req)), false};
        if (policy.status == 202)
            return {202, "text/plain; charset=utf-8", "Diterima.", policy.wake_operator};
        return {policy.status, "text/plain; charset=utf-8", "Permintaan tidak diproses.", false};
    }

    // UI owner. Shut ingress before revoking/clearing the bridge; no mailbox
    // lock is held under gate in this direction. After this returns, production
    // then signals/wakes and joins its worker, outside both locks, before
    // destroying the adapter, bridge, window or engine. Any already-posted
    // no-payload wake after revocation cannot apply a command.
    bool shutdown_on_owner() {
        if (std::this_thread::get_id() != owner_) return false;
        {
            const std::lock_guard<std::mutex> guard(gate_);
            accepting_ = false;
        }
        return bridge_.revoke();
    }
};
}