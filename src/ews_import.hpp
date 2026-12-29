
#pragma once
#include <filesystem>
#include <functional>
#include <string>
#include <string_view>
#include <vector>
#include "slide_section.hpp"

namespace abw::ews {
enum class Status { Song, Unsupported, Unreadable };
struct Row {
    std::wstring title, kind, reason, author, copyright, songNumber, notes;
    std::vector<std::wstring> slides;
    Status status = Status::Unreadable;
    std::vector<SlideSection> slideSections;
};
struct Preview {
    std::vector<Row> rows;
    std::wstring error; // file-level failure, distinct from unreadable rows
};
// Production adapter must validate the complete zlib stream and stop writing
// before limit. No callback means song rows are unreadable, never imported.
using Inflate = std::function<bool(std::string_view compressed, std::size_t limit,
                                   std::string& decompressed)>;
Preview parse(std::string_view bytes, const Inflate& inflate);
Preview parse(std::string_view bytes);
Preview read(const std::filesystem::path& path);
Preview read(const std::filesystem::path& path, const Inflate& inflate);
}

