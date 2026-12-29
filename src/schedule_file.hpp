#pragma once
#include "engine.hpp"
#include <filesystem>
namespace abw {
struct ScheduleFile {
    std::wstring title;
    std::vector<Item> items;
    std::vector<std::wstring> warnings;
};
// Rust v1 portable .abw reader. Non-text assets are not opened or extracted.
ScheduleFile readScheduleFile(const std::filesystem::path&);
// Writes a new Rust-compatible .abw; existing destination and input files are untouched.
// External media/backgrounds are rejected, not silently omitted.
void saveScheduleFile(const std::filesystem::path&,const ScheduleFile&);
struct EmbeddedScheduleImage {
    std::size_t itemIndex;
    std::vector<unsigned char> png;
};
struct ImageScheduleFile {
    ScheduleFile schedule;
    std::vector<EmbeddedScheduleImage> images;
};
// Standalone managed PNG only. Image bytes are inert until a caller separately stages them.
void verifyScheduleImagePng(const std::vector<unsigned char>& bytes);
ImageScheduleFile readImageScheduleFile(const std::filesystem::path&);
void saveImageScheduleFile(const std::filesystem::path&,const ImageScheduleFile&);
}