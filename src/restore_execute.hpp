#pragma once
#include "restore_plan.hpp"
namespace abw {
struct RestoredProfile {
    std::filesystem::path profile;
    std::int64_t oldSchema=0,newSchema=0;
    std::uint64_t songs=0,schedules=0,assets=0,externalMetadataCleared=0;
};
// Creates only a new isolated sibling profile. Caller explicitly confirms the source
// and proposed destination; this function never activates the restored profile.
RestoredProfile restoreLegacyDatabaseOnly(const std::filesystem::path& backup,
    const std::filesystem::path& isolatedParent,const std::wstring& profileName,
    const std::vector<std::filesystem::path>& protectedRoots);
// Windows UI entry point: dedicated local restore root is recognized by its marker.
// On first use it is created only after verification; it may not overlap live roots.
RestoredProfile restoreLegacyDatabaseIntoAppOwned(const std::filesystem::path& backup,
    const std::filesystem::path& roamingRoot,const std::wstring& profileName,
    const std::vector<std::filesystem::path>& protectedRoots);
RestoredProfile restorePackagedMediaSlice(const std::filesystem::path& backup,
    const std::filesystem::path& isolatedParent,const std::wstring& profileName,
    const std::vector<std::filesystem::path>& protectedRoots);
RestoredProfile restorePackagedMediaIntoAppOwned(const std::filesystem::path& backup,
    const std::filesystem::path& roamingRoot,const std::wstring& profileName,
    const std::vector<std::filesystem::path>& protectedRoots);
}