#pragma once
#include "remote_coordinator.hpp"
#include <limits>

namespace abw::remote {
// Separate UI-bound presenter. It does not create a window, bind anything by
// construction, persist adapter choices, or copy QR-bearing URLs to clipboard.
template<class Transport = WinSockRemoteTransport>
class RemotePanel {
public:
    using Coordinator = RemoteCoordinator<Transport>;
    using Inventory = typename Coordinator::Inventory;
    using PreviewCatalog = std::function<std::vector<PreviewEntry>()>;
    enum class Phase { Off, NoAdapter, Choose, Unconfirmed, Ready, Failed, On, Lost };
    struct View {
        Phase phase = Phase::Off;
        std::wstring_view heading;
        std::wstring_view hint;
        bool can_refresh = true;
        bool can_certify = false;
        bool can_start = false;
        bool can_stop = false;
        bool can_show_monitor_qr = false;
        bool can_show_operator_qr = false;
        bool allow_navigation = false;
        bool preview_selection_allowed = false;
    };
    struct Row {
        std::wstring label;
        // Both values apply only to this rendered list snapshot.
        std::size_t ordinal = 0;
        std::uint64_t generation = 0;
    };
private:
    const Inventory scan_;
    Coordinator coordinator_;
    std::vector<AdapterCandidate> candidates_;
    std::uint64_t generation_ = 0;
    std::optional<AdapterCandidate> selected_;
    std::string authority_;
    bool certified_ = false;
    bool navigation_ = false;
    bool preview_selection_ = false;
    Phase phase_ = Phase::Off;
    static constexpr std::uint16_t port_ = 8765;
    void clear_selection() {
        selected_.reset();
        certified_ = navigation_ = preview_selection_ = false;
        authority_.clear();
    }
    void ended(Phase reason) {
        coordinator_.stop();
        clear_selection();
        candidates_.clear();
        phase_ = reason;
    }
public:
    RemotePanel(Engine& engine, Inventory inventory, typename Coordinator::Wake wake)
        : scan_(std::move(inventory)), coordinator_(engine, scan_, std::move(wake)) {}
    View view() const noexcept {
        switch (phase_) {
        case Phase::Off:
            return {phase_, L"Remote HP mati", L"Untuk mulai, cari adapter hotspot terisolasi."};
        case Phase::NoAdapter:
            return {phase_, L"Adapter belum ditemukan", L"Aktifkan hotspot khusus tim, lalu cari ulang."};
        case Phase::Choose:
            return {phase_, L"Pilih adapter hotspot", L"Cocokkan nama adapter dan alamat IP. Tidak ada yang dipilih otomatis."};
        case Phase::Unconfirmed:
            return {phase_, L"Pastikan ini hotspot khusus tim", L"Jangan mulai dari Wi-Fi umum atau jaringan yang dipakai bersama.",true,true};
        case Phase::Ready:
            return {phase_, L"Siap memulai Remote HP", L"Untuk memulai, tekan Mulai. Izin geser slide tetap mati sampai diaktifkan di laptop.",true,true,true};
        case Phase::Failed:
            return {phase_, L"Remote HP belum mulai", L"Adapter berubah atau koneksi gagal dibuka. Cari ulang dan konfirmasi lagi."};
        case Phase::On:
            return {phase_, L"Remote HP aktif", L"Monitor hanya melihat status. Pilihan lagu dan latar masuk ke Preview. Go Live tetap di laptop.",false,false,false,true,true,true,navigation_,preview_selection_};
        case Phase::Lost:
            return {phase_, L"Sesi Remote HP berakhir", L"Adapter berubah atau koneksi putus. QR lama tidak berlaku. Cari ulang untuk memulai lagi."};
        }
        return {};
    }
    std::vector<Row> rows() const {
        std::vector<Row> labels;
        if (phase_ == Phase::On) return labels;
        for (std::size_t i=0; i<candidates_.size(); ++i)
            labels.push_back({local_label(candidates_[i]), i, generation_});
        return labels;
    }
    std::wstring selected_label() const {
        if (!selected_) return {};
        if (phase_ != Phase::On) return local_label(*selected_);
        return selected_->friendly_name + L" | " +
               std::wstring(authority_.begin(), authority_.end()) + L" (hotspot dikonfirmasi)";
    }
    std::string_view local_authority() const noexcept {
        return phase_ == Phase::On ? authority_ : std::string_view{};
    }
    void refresh() {
        if (phase_ == Phase::On) return;
        clear_selection();
        candidates_.clear();
        if (generation_ == std::numeric_limits<std::uint64_t>::max()) { phase_ = Phase::Failed; return; }
        ++generation_;
        try {
            const auto result=scan_();
            if (!result.success) { phase_=Phase::Failed; return; }
            for (const auto& row : result.rows)
                if (unique_current_row(result.rows,row)) candidates_.push_back(row);
            phase_ = candidates_.empty() ? Phase::NoAdapter : Phase::Choose;
        } catch (...) { candidates_.clear(); phase_=Phase::Failed; }
    }
    bool pick(std::size_t ordinal, std::uint64_t generation) {
        if (phase_ == Phase::On || generation != generation_ || ordinal >= candidates_.size()) return false;
        clear_selection();
        selected_=candidates_[ordinal];
        phase_=Phase::Unconfirmed;
        return true;
    }
    bool certify_isolated(bool checked) {
        if (!selected_ || (phase_!=Phase::Unconfirmed && phase_!=Phase::Ready)) return false;
        certified_=checked;
        phase_=checked ? Phase::Ready : Phase::Unconfirmed;
        return true;
    }
    bool click_start(FillRandom fill = system_fill) {
        if (phase_!=Phase::Ready || !selected_ || !certified_) return false;
        try {
            const auto ip=selected_->ipv4;
            authority_=std::to_string(ip >> 24)+"."+std::to_string((ip >> 16)&255u)+"."+
                       std::to_string((ip >> 8)&255u)+"."+std::to_string(ip&255u)+":"+
                       std::to_string(port_);
            navigation_=preview_selection_=false;
            if (!coordinator_.start(*selected_,port_,certified_,true,false,fill)) {
                ended(Phase::Failed); return false;
            }
            phase_=Phase::On;
            return true;
        } catch (...) { ended(Phase::Failed); return false; }
    }
    void click_stop() { ended(Phase::Off); }
    bool choose_navigation(bool allow) {
        if (phase_!=Phase::On) return false;
        navigation_=allow;
        return sync();
    }
    // This decision can only originate in the laptop panel. It never changes Live
    // navigation permission and never survives a new session.
    bool choose_preview_selection(bool allow,const PreviewCatalog& catalog={},const PreviewApply& apply={}) {
        if (!allow) {
            preview_selection_=false;
            coordinator_.clear_preview_catalog();
            return phase_==Phase::On;
        }
        if (preview_selection_) return sync();
        if (!catalog || !apply || !sync()) return false;
        preview_selection_=coordinator_.set_preview_catalog(catalog(),apply);
        return preview_selection_;
    }
    bool sync(bool live_replaced = false) {
        if (phase_!=Phase::On) return false;
        if (coordinator_.on_snapshot(navigation_,live_replaced)) return true;
        ended(Phase::Lost);
        return false;
    }
    RemoteUiWake ui_wake(std::uintptr_t wp, std::intptr_t lp,
                        RemoteEngineBridge::Clock::time_point when) {
        if (wp || lp || !sync()) return {};
        return coordinator_.on_wakeup(0,0,when,navigation_);
    }
    // The UI invokes one role button at a time. The callback can synchronously
    // encode a scannable QR, but must never persist/log the URL or token.
    // Do not cache a QR surface after Off/Lost; clear both when the panel closes.
    template<class Render>
    bool show_qr(Role role, Render&& draw) {
        if ((role != Role::Viewer && role != Role::Operator) || !sync()) return false;
        auto secret=coordinator_.local_token(role);
        if (secret.empty()) { ended(Phase::Lost); return false; }
        std::string url;
        struct Erase {
            std::string& secret;
            std::string& url;
            ~Erase() {
                SecureZeroMemory(secret.data(),secret.size());
                if (!url.empty()) SecureZeroMemory(url.data(),url.size());
            }
        } erase{secret,url};
        url.reserve(7+authority_.size()+2+secret.size());
        url.append("http://").append(authority_).append("/#").append(secret);
        return draw(role,std::string_view(url));
    }
};
}


