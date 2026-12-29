#pragma once
#include <filesystem>
#include <vector>
namespace abw {
// Authoritative default paths plus the current actual checkout root and a Rust
// bootstrap override, if present. Throws on an ambiguous/inaccessible override.
std::vector<std::filesystem::path> gatherProtectedRestoreRoots(
    const std::filesystem::path& roaming,const std::filesystem::path& local,
    const std::filesystem::path& active,const std::filesystem::path& sharedOverride);
}
