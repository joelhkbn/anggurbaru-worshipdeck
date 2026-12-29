#pragma once
#include <string>
#include <vector>
#include <algorithm>
#include <optional>
namespace abw {
inline int columns(int width){return std::clamp(width/100,1,4);}
inline std::vector<std::wstring> splitSlides(std::wstring text){
 std::vector<std::wstring> result;
 text.erase(std::remove(text.begin(),text.end(),L'\r'),text.end());
 size_t start=0;
 while(start<text.size()){
  auto end=text.find(L"\n\n",start);
  auto block=text.substr(start,end-start);
  auto first=block.find_first_not_of(L" \t\n");
  if(first!=std::wstring::npos)result.push_back(block.substr(first,block.find_last_not_of(L" \t\n")-first+1));
  if(end==std::wstring::npos) break;
  start=end+2;
 }
 return result;
}
inline bool safeTarget(const std::wstring& key,const std::wstring& op,const std::wstring& stage,bool primary,bool ack){
 return !key.empty()&&!op.empty()&&key!=op&&key!=stage&&(!primary||ack);
}

enum class QueueEdit { MoveUp, MoveDown, Duplicate };

// Returns the new selection when a valid edit is made. No Engine is accepted:
// reordering or copying a working schedule cannot publish or prepare an item.
template<class T>
std::optional<std::size_t> editQueue(std::vector<T>& queue,std::size_t selected,QueueEdit edit){
 if(selected>=queue.size())return std::nullopt;
 if(edit==QueueEdit::MoveUp){
  if(selected==0)return std::nullopt;
  std::swap(queue[selected],queue[selected-1]);
  return selected-1;
 }
 if(edit==QueueEdit::MoveDown){
  if(selected+1>=queue.size())return std::nullopt;
  std::swap(queue[selected],queue[selected+1]);
  return selected+1;
 }
 // Preserve IDs and complete attribution/snapshots. An existing library/history
 // reference can be used in multiple schedule positions without aliasing copies.
 T copy=queue[selected];
 queue.insert(queue.begin()+selected+1,std::move(copy));
 return selected+1;
}
}
