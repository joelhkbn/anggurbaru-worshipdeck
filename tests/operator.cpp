#include "engine.hpp"
#include "operator.hpp"
#include <cassert>
int main(){
 using namespace abw;
 assert(columns(535)==4 && columns(320)==3 && columns(50)==1);
 auto s=splitSlides(L"baris 1\r\nbaris 2\r\n\r\nakhir\r\n");
 assert(s.size()==2 && s[0]==L"baris 1\nbaris 2" && s[1]==L"akhir");
 assert(splitSlides(L" \n\n").empty());
 assert(!safeTarget(L"", L"O", L"S",false,false));
 assert(!safeTarget(L"O", L"O", L"S",false,false));
 assert(!safeTarget(L"S", L"O", L"S",false,false));
 assert(!safeTarget(L"A", L"O", L"S",true,false));
 assert(safeTarget(L"A", L"O", L"S",true,true));
 for(int w=1;w<8000;w++) assert(columns(w)>0 && columns(w)<=4);

 using abw::Item;
 using abw::QueueEdit;
 std::vector<Item> q{{L"a",L"A",{L"one",L"two"},L"",L"purple",L"private"},
                     {L"b",L"B",{L"next"},L"clip.mp4",L"",L""}};
 const auto initial=q;
 abw::Engine e;e.prepare(q[0]);assert(e.goLive());e.next();e.prepare(q[1]);
 assert(!abw::editQueue(q,0,QueueEdit::MoveUp));
 assert(!abw::editQueue(q,1,QueueEdit::MoveDown));
 assert(!abw::editQueue(q,99,QueueEdit::Duplicate));
 assert(abw::editQueue(q,0,QueueEdit::MoveDown)==1&&q[0].id==L"b"&&q[1].id==L"a");
 assert(abw::editQueue(q,1,QueueEdit::MoveUp)==0&&q[0].id==L"a");
 assert(abw::editQueue(q,0,QueueEdit::Duplicate)==1&&q.size()==3);
 assert(q[1].id==L"a"&&q[1].title==L"A"&&q[1].slides==initial[0].slides&&q[1].background==L"purple"&&q[1].notes==L"private");
 q[1].slides[0]=L"edited copy";
 assert(q[0].slides[0]==L"one");
 assert(e.live&&e.live->id==L"a"&&e.text()==L"two"&&e.live->notes==L"private");
 assert(e.preview&&e.preview->id==L"b"&&e.preview->media==L"clip.mp4");
}
