#pragma once
#include <cstdint>
#include <filesystem>
#include <string>

namespace abw {
struct BackupInspection {
    std::string appVersion, createdAt, kind;
    std::int64_t appSchemaVersion = 0;
    std::uint64_t bytesVerified = 0;
    std::uint32_t filesVerified = 0; // excluding manifest and database
    // false explicitly means the DB was hash-verified but exceeded the RAM inspection cap.
    bool databaseIntegrityChecked = false;
};

// Verifies v1 .abbackup content in memory; never opens a live database or extracts files.
BackupInspection inspectLegacyBackup(const std::filesystem::path&, std::int64_t supportedSchema=2);
}
