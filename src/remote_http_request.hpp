#pragma once

#include "remote_policy.hpp"

namespace abw::remote {

constexpr std::size_t max_request_bytes = 8192;
constexpr std::size_t max_request_line = 768;
constexpr std::size_t max_header_field = 1024;
constexpr std::size_t max_headers = 48;

enum class ParseStatus { NeedMore, Accepted, Invalid, TooLarge };

struct ParsedRequest {
    ParseStatus status = ParseStatus::Invalid;
    Request request{}; // String views refer to the caller's complete buffer.
};

inline unsigned char ascii_fold(unsigned char c) noexcept {
    return c >= 'A' && c <= 'Z' ? static_cast<unsigned char>(c + ('a' - 'A')) : c;
}

inline bool header_is(std::string_view a, std::string_view b) noexcept {
    if (a.size() != b.size()) return false;
    for (std::size_t i = 0; i < a.size(); ++i)
        if (ascii_fold(static_cast<unsigned char>(a[i])) != static_cast<unsigned char>(b[i]))
            return false;
    return true;
}

inline bool header_name_valid(std::string_view name) noexcept {
    if (name.empty()) return false;
    for (const unsigned char c : name) {
        if ((c >= '0' && c <= '9') || (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z'))
            continue;
        if (std::string_view("!#$%&'*+-.^_|~").find(c) == std::string_view::npos)
            return false;
    }
    return true;
}

inline bool visible_field(std::string_view val) noexcept {
    for (const unsigned char c : val)
        if (c < 32 || c > 126) return false;
    return true;
}

inline std::string_view trim_field(std::string_view val) noexcept {
    while (!val.empty() && val.front() == ' ') val.remove_prefix(1);
    while (!val.empty() && val.back() == ' ') val.remove_suffix(1);
    return val;
}

// Only a single bodyless HTTP/1.1 request is in scope. The collector must
// enforce an independent deadline and the same byte limit, derive peer
// membership out of band, and always close after its one response. No
// pipelining, upgrade, chunk decoder, raw body or socket handling here.
inline ParsedRequest parse_http_request(std::string_view bytes,
                                        bool from_selected_hotspot) noexcept {
    if (bytes.size() > max_request_bytes) return {ParseStatus::TooLarge};
    const auto eoh = bytes.find("\r\n\r\n");
    if (eoh == std::string_view::npos)
        return {bytes.size() == max_request_bytes ? ParseStatus::TooLarge : ParseStatus::NeedMore};
    if (eoh + 4 != bytes.size()) return {};
    const auto first_line = bytes.find("\r\n");
    if (first_line == std::string_view::npos || first_line > max_request_line) return {};
    const auto request_line = bytes.substr(0, first_line);
    const auto m = request_line.find(' ');
    if (m == std::string_view::npos) return {};
    const auto t = request_line.find(' ', m + 1);
    if (t == std::string_view::npos || request_line.substr(t + 1) != "HTTP/1.1") return {};
    const auto method = request_line.substr(0, m);
    const auto target = request_line.substr(m + 1, t - m - 1);
    if ((method != "GET" && method != "POST") || target.empty() || target.front() != '/' ||
        (target.size() > 1 && target[1] == '/'))
        return {};
    for (const unsigned char c : target)
        if (!((c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9') ||
              c == '/' || c == '.' || c == '_' || c == '-'))
            return {};

    Request request{{from_selected_hotspot, false}, method, target, {}, {}, {}, {}, 0};
    bool seen_host = false, seen_auth = false, seen_origin = false;
    bool seen_revision = false, seen_length = false, seen_connection = false;
    std::size_t headers = 0;
    for (std::size_t pos = first_line + 2; pos < eoh + 2;) {
        const auto end = bytes.find("\r\n", pos);
        if (end == std::string_view::npos || end > eoh || end - pos > max_header_field ||
            ++headers > max_headers)
            return {};
        const auto line = bytes.substr(pos, end - pos);
        pos = end + 2;
        const auto colon = line.find(':');
        if (colon == std::string_view::npos || !header_name_valid(line.substr(0, colon)))
            return {};
        const auto name = line.substr(0, colon);
        const auto raw = line.substr(colon + 1);
        if (!visible_field(raw)) return {};
        const auto value = trim_field(raw);
        if (header_is(name, "host")) {
            if (seen_host || value.empty() || value.find_first_of(" ,") != std::string_view::npos)
                return {};
            seen_host = true;
            request.host = value;
        } else if (header_is(name, "authorization")) {
            if (seen_auth || value.empty()) return {};
            seen_auth = true;
            request.authorization = value;
        } else if (header_is(name, "origin")) {
            if (seen_origin || value.empty()) return {};
            seen_origin = true;
            request.origin = value;
        } else if (header_is(name, "x-worship-revision")) {
            if (seen_revision || value.empty()) return {};
            seen_revision = true;
            request.revision = value;
        } else if (header_is(name, "content-length")) {
            if (seen_length || value != "0") return {};
            seen_length = true;
        } else if (header_is(name, "connection")) {
            // Do not honor keep-alive. Common browsers may still send it.
            if (seen_connection ||
                (!header_is(value, "close") && !header_is(value, "keep-alive")))
                return {};
            seen_connection = true;
        } else if (header_is(name, "transfer-encoding") || header_is(name, "te") ||
                   header_is(name, "trailer") || header_is(name, "upgrade") ||
                   header_is(name, "expect") || header_is(name, "proxy-connection")) {
            return {};
        }
    }
    if (!seen_host || (method == "POST" && !seen_length)) return {};
    request.transport.headers_and_body_length_unambiguous = true;
    return {ParseStatus::Accepted, request};
}
}