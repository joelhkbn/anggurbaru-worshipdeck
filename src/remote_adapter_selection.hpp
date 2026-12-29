#pragma once

#include <winsock2.h> // Before windows.h through the transport.
#include <iphlpapi.h>
#include <ipifcons.h>
#include "remote_transport_policy.hpp"
#include <algorithm>
#include <vector>

namespace abw::remote {

enum class AdapterKind { Ethernet, WiFi, Other };

struct AdapterCandidate {
    // Transient local UI data only; do not persist in app settings or expose to
    // web clients. Interface classification does NOT prove a hotspot.
    std::uint64_t luid = 0;
    std::uint32_t ipv4 = 0;
    unsigned prefix = 0;
    std::wstring friendly_name;
    AdapterKind kind = AdapterKind::Other;
    bool address_preferred = false;
};

inline bool valid_display_name(std::wstring_view name) noexcept {
    if (name.empty() || name.size() > 256) return false;
    bool needs_low_surrogate = false;
    for (const auto c : name) {
        if (needs_low_surrogate) {
            if (c < 0xdc00 || c > 0xdfff) return false;
            needs_low_surrogate = false;
        } else if (c >= 0xd800 && c <= 0xdbff) {
            needs_low_surrogate = true;
        } else if (c < 32 || (c >= 0x7f && c <= 0x9f) ||
                   (c >= 0xdc00 && c <= 0xdfff) ||
                   (c >= 0x202a && c <= 0x202e) ||
                   (c >= 0x2066 && c <= 0x2069) || c == 0x2028 || c == 0x2029) {
            return false;
        }
    }
    return !needs_low_surrogate;
}

inline AdapterKind kind_of(unsigned if_type) noexcept {
    if (if_type == IF_TYPE_IEEE80211) return AdapterKind::WiFi;
    if (if_type == IF_TYPE_ETHERNET_CSMACD) return AdapterKind::Ethernet;
    return AdapterKind::Other;
}

inline bool candidate_shape(const AdapterCandidate& row) noexcept {
    if (!row.address_preferred || row.kind == AdapterKind::Other || !row.luid || !private_hotspot_address(row.ipv4) ||
        row.prefix < 16 || row.prefix > 30 || !valid_display_name(row.friendly_name))
        return false;
    const auto mask = 0xffffffffu << (32u - row.prefix);
    return (row.ipv4 & ~mask) != 0 && (row.ipv4 & ~mask) != ~mask;
}

inline std::wstring local_label(const AdapterCandidate& row) {
    if (!candidate_shape(row)) return {};
    const auto ip = row.ipv4;
    const auto type = row.kind == AdapterKind::WiFi ? L"Wi-Fi" : L"Ethernet";
    return row.friendly_name + L" | " + std::to_wstring(ip >> 24) + L"." +
           std::to_wstring((ip >> 16) & 255u) + L"." + std::to_wstring((ip >> 8) & 255u) +
           L"." + std::to_wstring(ip & 255u) + L"/" + std::to_wstring(row.prefix) +
           L" | " + type + L" (hotspot belum dikonfirmasi)";
}

inline bool same_candidate(const AdapterCandidate& a, const AdapterCandidate& b) noexcept {
    return a.luid == b.luid && a.ipv4 == b.ipv4 && a.prefix == b.prefix &&
           a.kind == b.kind && a.friendly_name == b.friendly_name &&
           a.address_preferred == b.address_preferred;
}

inline bool unique_current_row(const std::vector<AdapterCandidate>& observed,
                               const AdapterCandidate& selected) noexcept {
    if (!candidate_shape(selected)) return false;
    unsigned count = 0;
    for (const auto& row : observed) {
        if (row.ipv4 != selected.ipv4) continue;
        // An address observed twice, under any interface identity, is ambiguous.
        if (!same_candidate(row, selected) || ++count > 1) return false;
    }
    return count == 1;
}

class OperatorIsolatedSelection {
    AdapterCandidate shown_;
    ApprovedEndpoint endpoint_;

    OperatorIsolatedSelection(AdapterCandidate shown, ApprovedEndpoint endpoint)
        : shown_(std::move(shown)), endpoint_(endpoint) {}

    static AdapterIdentity identified(const AdapterCandidate& row) noexcept {
        // Flag means confirmed isolated by operator AND matched current OS
        // identity; Windows inventory alone cannot prove network isolation.
        return {row.luid, row.ipv4, row.prefix, true};
    }

public:
    static std::optional<OperatorIsolatedSelection> confirm(
        const AdapterCandidate& exact_row_shown,
        const std::vector<AdapterCandidate>& fresh_os_snapshot,
        std::uint16_t port,
        bool operator_certifies_isolated_hotspot,
        bool operator_explicitly_starts) {
        if (!operator_certifies_isolated_hotspot || !operator_explicitly_starts ||
            !unique_current_row(fresh_os_snapshot, exact_row_shown))
            return std::nullopt;
        const auto endpoint = ApprovedEndpoint::confirm(identified(exact_row_shown), port, true);
        if (!endpoint) return std::nullopt;
        return OperatorIsolatedSelection(exact_row_shown, *endpoint);
    }

    const ApprovedEndpoint& endpoint() const noexcept { return endpoint_; }

    // Use after confirmation (before opening) and on adapter-change events.
    // Never silently migrate to another NIC, even if its address is identical.
    std::optional<AdapterIdentity> current(
        const std::vector<AdapterCandidate>& fresh_os_snapshot) const noexcept {
        if (!unique_current_row(fresh_os_snapshot, shown_)) return std::nullopt;
        return identified(shown_);
    }
};

struct AdapterInventory {
    bool success = false;
    std::vector<AdapterCandidate> rows;
};

// Local API only; nothing is connected, broadcast, configured or persisted.
// Snapshot bound/length checks are fail-closed. A display-name failure for one
// candidate makes that candidate ineligible; preserve an ineligible alias
// internally if its IP duplicates a valid IP, so we never mask ambiguity.
inline AdapterInventory enumerate_adapter_candidates() {
    constexpr ULONG hard_cap = 1024 * 1024;
    constexpr unsigned max_linked_nodes = 256;
    ULONG wanted = 16384;
    std::vector<unsigned char> bytes;
    ULONG status = ERROR_BUFFER_OVERFLOW;
    for (unsigned pass=0; pass<3 && status==ERROR_BUFFER_OVERFLOW; ++pass) {
        if (!wanted || wanted > hard_cap) return {};
        bytes.resize(wanted);
        auto* list = reinterpret_cast<IP_ADAPTER_ADDRESSES*>(bytes.data());
        status = GetAdaptersAddresses(AF_INET,
            GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER,
            nullptr, list, &wanted);
    }
    if (status == ERROR_NO_DATA) return {true,{}};
    if (status != NO_ERROR) return {};

    const auto base = reinterpret_cast<std::uintptr_t>(bytes.data());
    const auto within = [&](const void* p, std::size_t count) noexcept {
        if (!p) return false;
        const auto offset = reinterpret_cast<std::uintptr_t>(p) - base;
        return offset < bytes.size() && count <= bytes.size() - offset;
    };
    const auto copy_name = [&](const wchar_t* p) -> std::wstring {
        if (!within(p,sizeof(wchar_t))) return {};
        const auto offset = reinterpret_cast<std::uintptr_t>(p) - base;
        if (offset % alignof(wchar_t)) return {};
        const auto bound = std::min<std::size_t>(256, (bytes.size()-offset)/sizeof(wchar_t));
        for (std::size_t i=0; i<bound; ++i)
            if (!p[i]) return std::wstring(p,i);
        return {};
    };

    AdapterInventory result{true,{}};
    unsigned links = 0;
    for (auto* nic = reinterpret_cast<IP_ADAPTER_ADDRESSES*>(bytes.data()); nic; nic=nic->Next) {
        if (++links>max_linked_nodes ||
            !within(nic, offsetof(IP_ADAPTER_ADDRESSES,Luid)+sizeof(nic->Luid)) ||
            nic->Length < offsetof(IP_ADAPTER_ADDRESSES,Luid)+sizeof(nic->Luid))
            return {};
        if (nic->OperStatus != IfOperStatusUp) continue;
        const auto alias = copy_name(nic->FriendlyName);
        unsigned addresses = 0;
        for (auto* a=nic->FirstUnicastAddress; a; a=a->Next) {
            if (++addresses>max_linked_nodes ||
                !within(a,offsetof(IP_ADAPTER_UNICAST_ADDRESS,OnLinkPrefixLength)+sizeof(a->OnLinkPrefixLength)) ||
                a->Length < offsetof(IP_ADAPTER_UNICAST_ADDRESS,OnLinkPrefixLength)+sizeof(a->OnLinkPrefixLength))
                return {};
            const auto& raw = a->Address;
            if (raw.iSockaddrLength < static_cast<int>(sizeof(sockaddr_in)) ||
                !within(raw.lpSockaddr,sizeof(sockaddr_in)) ||
                raw.lpSockaddr->sa_family != AF_INET)
                continue;
            const auto* v4 = reinterpret_cast<const sockaddr_in*>(raw.lpSockaddr);
            const auto ip = ntohl(v4->sin_addr.s_addr);
            if (!private_hotspot_address(ip)) continue;
            if (result.rows.size() >= max_linked_nodes) return {};
            result.rows.push_back({nic->Luid.Value,ip,a->OnLinkPrefixLength,alias,kind_of(nic->IfType),
                                   a->DadState==IpDadStatePreferred});
        }
    }
    return result;
}
}