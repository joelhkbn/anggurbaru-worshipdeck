#pragma once
#include <algorithm>
#include <cmath>
#include <cstdlib>
#include <iostream>
#include <string_view>
#include <vector>

namespace layoutqa {
struct Rect { int x,y,w,h; };
constexpr int right(Rect a){return a.x+a.w;}
constexpr int bottom(Rect a){return a.y+a.h;}
inline bool size(Rect a){return a.w>0 && a.h>0;}
inline bool inside(Rect a,Rect b){
    return size(a)&&size(b)&&a.x>=b.x&&a.y>=b.y&&right(a)<=right(b)&&bottom(a)<=bottom(b);
}
inline bool overlaps(Rect a,Rect b){
    return size(a)&&size(b)&&a.x<right(b)&&b.x<right(a)&&a.y<bottom(b)&&b.y<bottom(a);
}
inline bool near16x9(Rect a){
    // Integer downscaling of one axis may lose <1 destination pixel.
    return size(a)&&std::abs(9LL*a.w-16LL*a.h)<=16;
}
inline bool centered(Rect a, Rect outer){
    return inside(a,outer)&&std::abs(2*a.x+a.w-2*outer.x-outer.w)<=1
        &&std::abs(2*a.y+a.h-2*outer.y-outer.h)<=1;
}
constexpr int scale(int value,int pct){return (value*pct+50)/100;}
struct Box {std::string_view name; Rect rect; bool visible=true;};
class Check {
    bool ok=true;
    int w,h,pct;
    void error(const char* reason,std::string_view a,std::string_view b={}){
        ok=false;std::cerr<<w<<'x'<<h<<'@'<<pct<<"% "<<reason<<": "<<a;
        if(!b.empty())std::cerr<<" / "<<b;
        std::cerr<<'\n';
    }
public:
    Check(int w,int h,int pct):w(w),h(h),pct(pct){}
    void peers(Rect parent,const std::vector<Box>& boxes){
        for(std::size_t i=0;i<boxes.size();++i){
            auto a=boxes[i];if(!a.visible)continue;
            if(!inside(a.rect,parent))error("outside parent",a.name);
            for(std::size_t j=i+1;j<boxes.size();++j){
                auto b=boxes[j];
                if(b.visible&&overlaps(a.rect,b.rect))error("overlap",a.name,b.name);
            }
        }
    }
    void canvas(Box image, Rect slot){
        if(!image.visible)return;
        if(!inside(image.rect,slot))error("canvas outside slot",image.name);
        if(!near16x9(image.rect))error("canvas distorted",image.name);
        if(!centered(image.rect,slot))error("canvas not centered",image.name);
        if(std::min(slot.w-image.rect.w,slot.h-image.rect.h)>1)error("unnecessary canvas shrink",image.name);
    }
    bool pass()const{return ok;}
};
}
