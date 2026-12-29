"use strict";
const {readFileSync} = require("node:fs");
const {join} = require("node:path");
const vm = require("node:vm");
const assert = require("node:assert/strict");
const file = readFileSync(join(__dirname, "../src/remote_dashboard_assets.hpp"), "utf8");
const [, html] = file.match(/dashboard_html = R"ABW\(([^]*?)\)ABW";/);
const [, js] = file.match(/dashboard_js = R"ABW\(([^]*?)\)ABW";/);
const token = "0123456789abcdeffedcba9876543210";
const monitor = {revision:"23", hasLive:false, previous:false, forward:false,
  controlsEnabled:false, mask:"normal", slideNumber:0, slideCount:0};
const actor = {...monitor, role:"operator", remoteOperator:true, previewEnabled:true};
const fixture = [
  {id:"891-3400/0", kind:"song", title:"Lagu Pertama"},
  {id:"891-3400/1", kind:"song", title:"<naskah uji> & tidak dieksekusi"},
  {id:"891-3400/2", kind:"background", title:"Latar ungu"},
];
class Element {
  constructor(tag = "div"){this.tag=tag;this.value="";this.textContent="";this.children=[];this.handlers={};this.attributes={};this.classes=new Set();this.classList={toggle:(name,on)=>on?this.classes.add(name):this.classes.delete(name)};}
  get innerHTML(){throw new Error("Avoid innerHTML");}
  set innerHTML(_){throw new Error("Avoid innerHTML");}
  setAttribute(name, value){this.attributes[name]=value;}
  replaceChildren(...children){this.children=children;this.value=this.tag==="select"&&children.length?children[0].value:"";}
  addEventListener(name, cb){this.handlers[name]=cb;}
  async fire(name){if(name==="click"&&this.disabled)return;return this.handlers[name]?.();}
}
const response = (status,data) => ({ok:status>=200&&status<300,status,json:async()=>data});
const flush = async()=>{for(let i=0;i<20;i++)await Promise.resolve();};
function setup(state,{session=token,catalog=fixture,post=202,ack="applied",requestId="2009007199254740999"}={}){
  const els={};for(const m of html.matchAll(/<(\w+)\b([^>]*)\bid="([a-z-]+)"([^>]*)>/g)){
    const [, tag, before, id, after]=m;const e=els[id]=new Element(tag);
    e.hidden=/\bhidden\b/.test(before+after);e.disabled=/\bdisabled\b/.test(before+after);
  }
  const calls=[], timers=[], windowHandlers={};let location={hash:session?"#"+session:"",pathname:"/"}, erased=false;
  const model={ state, catalog, post, ack, requestId, calls, timers, els, onCatalog:null, onAck:null };
  const ctx=vm.createContext({TextEncoder,AbortController,location,
    document:{getElementById:id=>els[id],createElement:tag=>new Element(tag)},
    history:{replaceState(a,b,path){assert.equal(path,"/");erased=true;location.hash="";}},
    window:{addEventListener(name,fn){windowHandlers[name]=fn;}},
    setTimeout:(cb, delay)=>{const t={cb,delay};timers.push(t);return t;}, clearTimeout:t=>{if(t)t.cancelled=true;},
    fetch: async (path,options)=>{
      calls.push({path, options});
      assert.equal(options.headers.Authorization,"Bearer "+token);
      assert.equal(options.cache,"no-store");assert.equal(options.credentials,"omit");assert.equal(options.redirect,"error");
      if(path==="/api/state")return response(200,model.state);
      if(path==="/api/catalog"){
        if(model.onCatalog)return model.onCatalog();
        return Array.isArray(model.catalog)?response(200,{items:model.catalog}):response(model.catalog);
      }
            if(path.startsWith("/api/preview/")){assert.equal(options.method,"POST");assert.equal(options.body,"");return response(model.post,{requestId:model.requestId});}
      if(path.startsWith("/api/preview-status/")){
        assert.equal(options.method,"GET");assert.equal(path, "/api/preview-status/"+model.requestId);
        if(model.onAck)return model.onAck(options.signal);
        return typeof model.ack==="number"?response(model.ack):response(200,{status:model.ack});
      }
      if(path==="/api/forward"||path==="/api/previous"){assert.equal(options.headers["X-Worship-Revision"],model.state.revision);return response(202);}
      assert.fail("Unexpected path "+path);
    }});
  vm.runInContext(js,ctx);
  model.erased=()=>erased;
  model.pagehide=()=>windowHandlers.pagehide?.();
  model.tick=async()=>{
    const i=timers.findIndex(t=>t.delay===800);assert.ok(i>=0,"tick must be scheduled");
    const [t]=timers.splice(i,1);await t.cb();await flush();
  };
  return model;
}
function c(m,id){return m.els[id];}
function assertHidden(m){assert.equal(c(m,"preview-panel").hidden,true);assert.equal(c(m,"catalog-select").children.some(o=>o.value),false);}
(async()=>{
  assert.match(html, /id="preview-panel"[^>]*hidden/);
  assert.doesNotMatch(html, /id="go-live"|onclick=/i);
  if(process.argv[2]){
    const exact=JSON.parse(require("node:child_process").execFileSync(process.argv[2],["--catalog-only"],{encoding:"utf8",windowsHide:true}));
    assert.equal(exact.items.length,4,"actual C++ wire fixture");
    const m=setup(actor,{catalog:exact.items});await flush();
    const search=c(m,"catalog-search");search.value="QA Kembar";await search.fire("input");
    const select=c(m,"catalog-select");
    assert.deepEqual(select.children.filter(o=>o.value).map(o=>o.textContent),["Bait / Reff · QA Kembar","Reff / Bait · QA Kembar"]);
    select.value=exact.items[1].id;await select.fire("change");await c(m,"catalog-prepare").fire("click");
    assert.ok(m.calls.some(x=>x.path==="/api/preview/"+exact.items[1].id),"browser must submit actual wire id unchanged");
    assert.match(c(m,"catalog-feedback").textContent,/Lagu sudah masuk Preview/);
  }
  {
    const m=setup(monitor);await flush();
        assert.equal(m.erased(),true);assert.deepEqual(m.calls.map(args=>args.path),["/api/state"]);assertHidden(m);
    assert.equal(c(m,"live-nav").hidden,true);assert.equal(c(m,"preview-off").hidden,true);
  }
  {
    const m=setup({...monitor,remoteOperator:true,previewEnabled:false});await flush();
    assertHidden(m);assert.equal(c(m,"preview-off").hidden,false);
    assert.equal(c(m,"live-nav").hidden,false);assert.deepEqual(m.calls.map(x=>x.path),["/api/state"]);
  }
  {
    const m=setup(actor);await flush();
    assert.equal(c(m,"preview-panel").hidden,false);
    assert.deepEqual(m.calls.map(args=>args.path),["/api/state","/api/catalog"]);
    assert.equal(c(m,"forward").disabled,true,"no Live does not stop Preview");
    assert.equal(c(m,"catalog-select").children[2].textContent,"<naskah uji> & tidak dieksekusi");
    assert.equal(c(m,"catalog-prepare").disabled,true);
    c(m,"catalog-search").value="PERTAMA";await c(m,"catalog-search").fire("input");
    assert.equal(c(m,"catalog-select").children.length,2);
    c(m,"catalog-select").value="891-3400/0";await c(m,"catalog-select").fire("change");
    assert.equal(c(m,"catalog-prepare").disabled,false);await c(m,"catalog-prepare").fire("click");
    assert.equal(m.calls.at(-2).path,"/api/preview/891-3400/0");
    assert.equal(m.calls.at(-1).path,"/api/preview-status/"+m.requestId);
    assert.match(c(m,"catalog-feedback").textContent,/Lagu sudah masuk Preview/);
    assert.equal(c(m,"catalog-prepare").disabled,true,"one selection submitted once");
    await c(m,"pick-backgrounds").fire("click");
    assert.equal(c(m,"catalog-search").value,"");assert.equal(c(m,"catalog-select").children[1].textContent,"Latar ungu");
    c(m,"catalog-select").value="891-3400/2";await c(m,"catalog-select").fire("change");
    await c(m,"catalog-prepare").fire("click");assert.equal(m.calls.at(-2).path,"/api/preview/891-3400/2");assert.match(c(m,"catalog-feedback").textContent,/Latar sudah diterapkan/);
    m.state=monitor;await m.tick();assertHidden(m);const n=m.calls.length;
    c(m,"catalog-select").value="891-3400/2";await c(m,"catalog-prepare").fire("click");
    assert.equal(m.calls.length,n,"revoked role must not send");
  }
  {
    const m=setup(actor,{post:409});await flush();
    c(m,"catalog-select").value="891-3400/0";await c(m,"catalog-select").fire("change");
    m.catalog=[{id:"892-3400/0",kind:"song",title:"Lagu valid baru"}];
    await c(m,"catalog-prepare").fire("click");await flush();
    assert.deepEqual(m.calls.map(x=>x.path),["/api/state","/api/catalog","/api/preview/891-3400/0","/api/catalog"]);
    assert.equal(c(m,"catalog-select").value,"");assert.match(c(m,"catalog-feedback").textContent,/pilih ulang/i);
  }
  for(const invalid of [
    [{id:"../../forward",kind:"song",title:"unsafe"}],
    [fixture[0],fixture[0]],
    [{id:"89-3400/0",kind:"song",title:"é".repeat(81)}],
    Array.from({length:129}, (_,i)=>({id:"19/"+i,kind:"song",title:"many"}))
  ]){
    const m=setup(actor,{catalog:invalid});await flush();
    assert.equal(c(m,"catalog-prepare").disabled,true);assert.match(c(m,"catalog-feedback").textContent,/tidak tersedia/);
  }
  {
    const m=setup(actor,{catalog:[]});await flush();
    assert.match(c(m,"catalog-feedback").textContent,/Belum ada lagu/);
    await c(m,"pick-backgrounds").fire("click");assert.match(c(m,"catalog-feedback").textContent,/Belum ada latar/);
    m.catalog=fixture;await c(m,"catalog-refresh").fire("click");assert.equal(c(m,"catalog-select").children.length,2);
  }
  {
    const m=setup(actor,{catalog:403});await flush();assertHidden(m);
    assert.equal(m.calls.length,2);
  }
  {
    const m=setup(monitor);await flush();let resolve;
    m.onCatalog=()=>new Promise(r=>{resolve=r;});
    m.state=actor;await m.tick();assert.match(c(m,"catalog-feedback").textContent,/Memuat/);
    m.state=monitor;await m.tick();assertHidden(m);
    resolve(response(200,{items:fixture}));await flush();
    assertHidden(m);
  }
  {
    const m=setup(actor,{post:401});await flush();
    c(m,"catalog-select").value="891-3400/0";await c(m,"catalog-select").fire("change");
    await c(m,"catalog-prepare").fire("click");assertHidden(m);assert.match(c(m,"status").textContent,/Sesi berakhir/);
  }
  {
    const m=setup({...actor,hasLive:true, forward:true,controlsEnabled:true,slideNumber:1,slideCount:2});
    await flush();await c(m,"forward").fire("click");
    assert.equal(m.calls.at(-1).path,"/api/forward");
    assert.equal(c(m,"previous").disabled,true);assert.equal(c(m,"forward").disabled,true);
  }
  {
    const m=setup(actor,{session:"not-a-token"});await flush();
    assert.equal(m.erased(),true);assert.equal(m.calls.length,0);assertHidden(m);
  }
  {
    const m=setup(actor,{ack:"pending"});await flush();
    c(m,"catalog-select").value="891-3400/0";await c(m,"catalog-select").fire("change");
    const inFlight=c(m,"catalog-prepare").fire("click");await flush();
    assert.match(c(m,"catalog-feedback").textContent,/Masuk antrean/);
    assert.doesNotMatch(c(m,"catalog-feedback").textContent,/sudah masuk/);
    assert.equal(c(m,"catalog-prepare").disabled,true);
    m.ack="applied";
    const retry=m.timers.find(t=>t.delay===300);assert.ok(retry);retry.cb();await inFlight;
    assert.match(c(m,"catalog-feedback").textContent,/Lagu sudah masuk/);
  }
  for(const [ack,text] of [["rejected",/belum masuk/],[409,/belum terkonfirmasi/]]){
    const m=setup(actor,{ack});await flush();
    c(m,"catalog-select").value="891-3400/0";await c(m,"catalog-select").fire("change");
    await c(m,"catalog-prepare").fire("click");
    assert.match(c(m,"catalog-feedback").textContent,text);
  }
  {
    const m=setup(actor,{requestId:"../../forward"});
    await flush();c(m,"catalog-select").value="891-3400/0";await c(m,"catalog-select").fire("change");
    await c(m,"catalog-prepare").fire("click");
    assert.equal(m.calls.at(-1).path,"/api/preview/891-3400/0");
    assert.match(c(m,"catalog-feedback").textContent,/belum terkonfirmasi/);
  }
  {
    const m=setup(actor,{ack:"pending"});await flush();
    c(m,"catalog-select").value="891-3400/0";await c(m,"catalog-select").fire("change");
    const inFlight=c(m,"catalog-prepare").fire("click");await flush();
    m.state=monitor;await m.tick();assertHidden(m);
    const n=m.calls.length;
    m.timers.find(t=>t.delay===300).cb();await inFlight;assert.equal(m.calls.length,n);
  }

  {
    const m=setup(actor,{requestId:"17"});
    await flush();
    const posts=()=>m.calls.filter(x=>x.options.method==="POST");
    const acks=()=>m.calls.filter(x=>x.path.startsWith("/api/preview-status/"));
    const feedback=c(m,"catalog-feedback"), selection=c(m,"catalog-select");
    let checks=0;
    m.onAck=()=>++checks===1 ? response(200,{status:"pending"}) : Promise.reject(new TypeError("test network loss"));
    selection.value=fixture[0].id;await selection.fire("change");
    const first=c(m,"catalog-prepare").fire("click");await flush();
    assert.match(feedback.textContent,/Menunggu konfirmasi/);
    const poll=m.timers.find(t=>t.delay===300);assert.ok(poll);poll.cb();await first;
    assert.match(feedback.textContent,/belum terkonfirmasi/);
    assert.equal(selection.value,"");
    await m.tick();await m.tick();await m.tick();
    assert.equal(posts().length,1,"reconnect must not replay a write");
    assert.deepEqual(acks().map(x=>x.path),["/api/preview-status/17","/api/preview-status/17"]);
    assert.doesNotMatch(feedback.textContent,/sudah masuk/);
    m.requestId="18";m.onAck=null;
    selection.value=fixture[1].id;await selection.fire("change");
    await c(m,"catalog-prepare").fire("click");
    assert.deepEqual(posts().map(x=>x.path),["/api/preview/"+fixture[0].id,"/api/preview/"+fixture[1].id]);
    assert.equal(acks().at(-1).path,"/api/preview-status/18");
    assert.match(feedback.textContent,/Lagu sudah masuk Preview/);
    console.log("Remote19 offline ACK failure, no replay, and explicit retry passed");
  }  console.log("Remote phone UI mock DOM/fetch checks passed");
})().catch(err=>{console.error(err);process.exitCode=1;});
