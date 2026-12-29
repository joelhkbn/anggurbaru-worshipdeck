#pragma once
#include "engine.hpp"
#include <memory>
#include <optional>
struct sqlite3;
namespace abw {
class Library {
    std::shared_ptr<sqlite3> connection;
    std::wstring root;
public:
    explicit Library(const std::wstring& dbPath);
    std::vector<Item> songs();
    // Exact local DB IDs only; no unbounded fallback or browser-originated paths.
    std::optional<Item> songById(const std::wstring& id);
    std::optional<Item> backgroundById(const std::wstring& id);
    std::vector<Item> verses(const std::wstring& query);
    std::vector<Item> media();
    std::vector<Item> backgrounds();
    std::vector<Item> schedules();
    std::vector<Item> loadSchedule(const std::wstring& id);
    // Always create a copy, preserving existing v1 snapshots.
    void saveSchedule(const std::wstring& title,const std::vector<Item>& items);
    void addSong(const Item& song);
    void editSongText(const Item& expected,const Item& changed);
    // Links a local file, without copying or decoding it.
    Item importMedia(const std::wstring& path,bool backgroundOnly);
    void importBible(const std::wstring& path);
};
}
