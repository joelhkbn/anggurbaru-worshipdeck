#pragma once
#include "backup_inspect.hpp"
#include <vector>
namespace abw {
enum class RestorePlanStatus { VerifiedArchiveCandidate, NeedsOfflineDatabaseCheck };
struct RestorePlan {
    std::filesystem::path proposedProfile;
    BackupInspection archive;
    std::uint64_t conservativeRequiredBytes=0;
    std::uint64_t availableBytes=0;
    bool migrationRequired=false;
    RestorePlanStatus status=RestorePlanStatus::NeedsOfflineDatabaseCheck;
};
// Read-only admission check. Callers must supply all protected data roots, including any
// configured/active Rust and C++ roots. A successful result does not authorize extraction.
RestorePlan planLegacyRestore(const std::filesystem::path& backup,
    const std::filesystem::path& isolatedParent, const std::wstring& newProfileName,
    const std::vector<std::filesystem::path>& protectedRoots, std::int64_t cxxSchema=2);
}
