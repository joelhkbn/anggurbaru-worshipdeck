#pragma once
#include "remote_policy.hpp"
#include <chrono>
#include <functional>
#include <mutex>
#include <string>
#include <thread>
#include <vector>
#include <utility>
#include <limits>

namespace abw::remote {
enum class PreviewKind { Song, Background };
struct PreviewEntry { PreviewKind kind; std::string title; };
using PreviewApply = std::function<bool(std::size_t,PreviewKind)>;
struct PreviewReply { int status; std::string body{}; bool wake = false; };

class RemotePreviewCatalog {
public:
    using Clock = std::chrono::steady_clock;
private:
    struct Pending { std::size_t index; std::uint64_t generation, request; Clock::time_point time; };
    struct Result { std::uint64_t request; Clock::time_point time; bool applied; };
    const std::thread::id owner_ = std::this_thread::get_id();
    mutable std::mutex gate_;
    std::vector<PreviewEntry> entries_;
    PreviewApply apply_; // Read/called on owner only.
    bool enabled_ = false; // Only this bit and title entries seen by worker.
    std::uint64_t generation_ = 0;
    std::optional<Pending> pending_;
    std::optional<Result> result_;
    std::optional<std::uint64_t> in_flight_;
    std::uint64_t next_request_ = 0;
    bool owner() const noexcept { return std::this_thread::get_id() == owner_; }
    static std::uint64_t bucket(Clock::time_point now) noexcept {
        return static_cast<std::uint64_t>(
            std::chrono::duration_cast<std::chrono::seconds>(now.time_since_epoch()).count()) / 30;
    }
    static void append_json(std::string& out, const std::string& title) {
        out += '"';
        for (auto c : title) {
            if (c == '"' || c == '\\') out += '\\';
            out += c;
        }
        out += '"';
    }
public:
    void clear() {
        if (!owner()) return;
        const std::lock_guard<std::mutex> lock(gate_);
        entries_.clear(); apply_ = {}; enabled_ = false; pending_.reset(); result_.reset();
    }
    bool set(std::vector<PreviewEntry> entries, PreviewApply apply) {
        if (!owner()) return false;
        clear();
        const std::lock_guard<std::mutex> lock(gate_);
        if (!apply || generation_ == std::numeric_limits<std::uint64_t>::max() || entries.size() > 128) return false;
        for (const auto& entry : entries) {
            if ((entry.kind != PreviewKind::Song && entry.kind != PreviewKind::Background) ||
                entry.title.empty() || entry.title.size() > 160) return false;
            if (entry.title.find('\\') != std::string::npos || entry.title.find(":/") != std::string::npos ||
                entry.title.front() == '/' || entry.title.find("../") != std::string::npos) return false;
            for (unsigned char c : entry.title) if (c < 32 || c == 127) return false;
        }
        ++generation_;
        entries_ = std::move(entries); apply_ = std::move(apply); return enabled_ = true;
    }
    bool enabled() const {
        const std::lock_guard<std::mutex> lock(gate_);
        return enabled_;
    }
    PreviewReply dispatch(const Request& req, Clock::time_point now) {
        const std::lock_guard<std::mutex> lock(gate_);
        if (!enabled_) return {403};
        if (req.method == "GET" && req.target == "/api/catalog") {
            std::string json = "{\"items\":[";
            const auto prefix = std::to_string(generation_) + "-" + std::to_string(bucket(now)) + "/";
            for (std::size_t i = 0; i < entries_.size(); ++i) {
                if (i) json += ',';
                const auto& e = entries_[i];
                json += "{\"id\":\""+prefix+std::to_string(i)+"\",\"kind\":\"";
                json += e.kind == PreviewKind::Song ? "song" : "background";
                json += "\",\"title\":";
                append_json(json, e.title);
                json += '}';
            }
            return {200, json + (entries_.size() >= 128 ? "],\"capped\":true}" : "],\"capped\":false}")};
        }
        constexpr auto status_prefix = std::string_view("/api/preview-status/");
        if (req.method == "GET" && req.target.substr(0,status_prefix.size()) == status_prefix) {
            const auto id = parse_revision(req.target.substr(status_prefix.size()));
            if (!id) return {409};
            if (pending_ && pending_->request == *id && now >= pending_->time &&
                now - pending_->time <= std::chrono::milliseconds(900))
                return {200, "{\"status\":\"pending\"}"};
            if (in_flight_ && *in_flight_ == *id) return {200, "{\"status\":\"pending\"}"};
            if (result_ && result_->request == *id && now >= result_->time &&
                now - result_->time <= std::chrono::seconds(8))
                return {200, result_->applied ? "{\"status\":\"applied\"}" : "{\"status\":\"rejected\"}"};
            return {409};
        }
        constexpr auto prefix = std::string_view("/api/preview/");
        if (req.method != "POST" || req.target.substr(0, prefix.size()) != prefix) return {404};
        const auto id = req.target.substr(prefix.size());
        const auto dash = id.find('-');
        const auto slash = id.find('/');
        if (dash == id.npos || slash == id.npos || dash >= slash) return {409};
        const auto g = parse_revision(id.substr(0, dash));
        const auto t = parse_revision(id.substr(dash + 1, slash - dash - 1));
        const auto n = parse_revision(id.substr(slash + 1));
        const auto here = bucket(now);
        if (!g || *g != generation_ || !n || *n >= entries_.size() || !t ||
            (*t != here && (!here || *t != here - 1))) return {409};
        if (in_flight_) return {409};
        if (pending_ && (now < pending_->time || now-pending_->time <= std::chrono::milliseconds(900))) return {409};
        if (next_request_ == std::numeric_limits<std::uint64_t>::max()) return {503};
        result_.reset();
        const auto request_id = ++next_request_;
        pending_ = Pending{static_cast<std::size_t>(*n), generation_, request_id, now};
        return {202, "{\"requestId\":\""+std::to_string(request_id)+"\"}", true};
    }
    bool take(Clock::time_point now) {
        if (!owner()) return false;
        std::size_t index = 0;
        PreviewKind kind{};
        PreviewApply callback;
        std::uint64_t generation=0, request=0;
        {
            const std::lock_guard<std::mutex> lock(gate_);
            const auto p = std::exchange(pending_, std::nullopt);
            if (!enabled_ || !p || p->generation != generation_ || p->index >= entries_.size() ||
                now < p->time || now - p->time > std::chrono::milliseconds(900)) return false;
            generation = p->generation; request = p->request; index = p->index; kind = entries_[index].kind; callback = apply_; in_flight_ = request;
        }
        bool applied = false;
        try { applied = callback && callback(index, kind); }
        catch (...) {}
        const std::lock_guard<std::mutex> lock(gate_);
        in_flight_.reset();
        if (enabled_ && generation_ == generation && !pending_ && next_request_ == request)
            result_ = Result{request, now, applied};
        return applied;
    }
};
}
