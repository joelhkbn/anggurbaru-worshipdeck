#pragma once
#include "schedule_file.hpp"
#include <memory>
namespace abw {
class ScheduleImageLease;
using ScheduleImageOwner=std::shared_ptr<const ScheduleImageLease>;
struct MaterializedImageSchedule {
    ScheduleFile schedule;
    ScheduleImageOwner owner;
};
// Only writes verified PNG bytes from memory into a fresh owner-private cache
// directory. Retain owner while any Queue, Preview or Live item uses the paths.
MaterializedImageSchedule materializeScheduleImages(ImageScheduleFile data,
    const std::filesystem::path& privateCacheParent);
// Uses exact retained provenance from live owners. Does not open any media path.
ImageScheduleFile prepareOwnedImageSchedule(const std::wstring& title,const std::vector<Item>& queue,
    const std::vector<ScheduleImageOwner>& owners);
}
