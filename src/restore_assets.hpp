#pragma once
#include "backup_inspect.hpp"
#include <vector>
namespace abw {
struct VerifiedAssetEntry {
    std::string name, digest;
    std::vector<unsigned char> bytes;
};
using VerifiedAssets=std::vector<VerifiedAssetEntry>;
BackupInspection readVerifiedMediaSlice(const std::filesystem::path&,std::int64_t,
    std::vector<unsigned char>&,VerifiedAssets&);
}
