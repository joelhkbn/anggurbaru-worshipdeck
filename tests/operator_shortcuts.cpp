#include "../src/operator_shortcuts.hpp"
#include "../src/engine.hpp"

using namespace abw;
using namespace abw::operator_shortcuts;

static_assert(classify('B',true,false,false,true,true)==Action::Black);
static_assert(classify('C',true,true,false,true,true)==Action::Clear);
static_assert(classify('L',true,false,false,true,true)==Action::Logo);
static_assert(classify('S',true,false,false,false,true)==Action::Save);
static_assert(classify('C',true,false,false,true,true)==Action::None);
static_assert(classify('B',true,true,false,true,true)==Action::None);
static_assert(classify('C',true,true,true,true,true)==Action::None);
static_assert(classify('L',true,false,false,false,true)==Action::None);
static_assert(classify('S',true,false,false,true,false)==Action::None);
static_assert(classify('S',false,false,false,true,true)==Action::None);
static_assert(classify('S',true,true,false,true,true)==Action::None);

int main() {
    Engine engine;
    engine.prepare({L"hotkey",L"Synthetic",{L"First",L"Second"},L"",L"",L"Private"});
    if (!engine.goLive()) return 1;
    auto exercise = [&](unsigned key, bool shift, Mode expected, bool paused) {
        auto action = classify(key,true,shift,false,engine.live.has_value(),true);
        Mode requested = action==Action::Black ? Mode::Black :
                         action==Action::Clear ? Mode::Clear :
                         action==Action::Logo ? Mode::Logo : Mode::Normal;
        if (requested != expected) return false;
        engine.toggle(requested);
        if (engine.mode != expected || engine.paused()!=paused || !engine.text().empty()) return false;
        engine.toggle(requested);
        return engine.mode==Mode::Normal && engine.text()==L"First";
    };
    if (!exercise('B',false,Mode::Black,true)) return 2;
    if (!exercise('C',true,Mode::Clear,false)) return 3;
    if (!exercise('L',false,Mode::Logo,true)) return 4;
}
