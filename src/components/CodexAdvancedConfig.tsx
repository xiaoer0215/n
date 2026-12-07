import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Braces, Code2, RefreshCw, Save, SlidersHorizontal } from "lucide-react";
import { t } from "../lib/i18n";
import { Button } from "./ui/button";
import { Input } from "./ui/input";

type Tab = "fields" | "config.toml" | "auth.json";
type Native = {text:string; revision:string; path:string; managed?:boolean};
const keys=["subModel","subEffort","threads","effort","context","threshold","review"] as const;
type Key=typeof keys[number];
type Fields=Record<Key,string>&{remote:boolean;remoteAvailable:boolean};
type Parsed={text:string;fields:Fields};
const init:Fields={subModel:"",subEffort:"",threads:"",effort:"",context:"",threshold:"",review:"",remote:false,remoteAvailable:false};
const parse=(text:string, field?:Key|"remote",value?:string)=>invoke<Parsed>("codex_edit_fields",{text,field,value});
const read=(file:Exclude<Tab,"fields">)=>invoke<Native>("codex_native_editor",{file});
const editor="min-h-56 w-full min-w-0 rounded-md border border-slate-300 bg-transparent p-3 font-mono text-xs leading-5 dark:border-white/20";
const err=(e:unknown,fallback:string)=>t(String(e)==="auth_managed"?"codexEditor.managed":String(e)==="file_changed"?"codexEditor.changed":String(e)==="invalid_file"?"codexEditor.invalid":fallback);

export default function CodexAdvancedConfig(){
  const [cliAvailable,setCliAvailable]=useState(false);
  useEffect(()=>{
    let current=true;
    void invoke<boolean>("tool_cli_available",{toolId:"codex"}).then(available=>{if(current)setCliAvailable(available);}).catch(()=>{});
    return ()=>{current=false;};
  },[]);
  const [tab,tabTo]=useState<Tab>("fields"), [busy,lock]=useState(true), [status,msg]=useState("");
  const [cfg,setCfg]=useState<Native|null>(null), [auth,setAuth]=useState<Native|null>(null);
  const [raw,setRaw]=useState(""),[json,setJson]=useState(""),[fields,setFields]=useState(init),[base,setBase]=useState(init);
  const guard=useRef(false),epoch=useRef(0);
  const edits=([...keys,"remote"] as const).filter(k=>fields[k]!==base[k]);
  const dirty=tab==="auth.json"?!!auth&&json!==auth.text:!!cfg&&(raw!==cfg.text||edits.length>0);
  function reflect(p:Parsed){setRaw(p.text);setFields(p.fields);setBase(p.fields);}
  async function loadToml(i:number){
    const file=await read("config.toml");
    const p=await parse(file.text).catch(()=>null);
    if(i!==epoch.current)return;
    setCfg(file);
    if(p)reflect({...p,text:file.text});
    else{setRaw(file.text);tabTo("config.toml");msg(t("codexEditor.invalid"));}
  }
  useEffect(()=>{
    const i=++epoch.current;
    void loadToml(i).catch(e=>{if(i===epoch.current)msg(err(e,"codexEditor.loadFailed"));}).finally(()=>{if(i===epoch.current)lock(false);});
    return ()=>{epoch.current++;};
  },[]);
  async function run(fn:(i:number)=>Promise<void>,fallback:string){
    if(busy||guard.current)return;
    const i=epoch.current;guard.current=true;lock(true);msg("");
    try{await fn(i);}catch(e){if(i===epoch.current)msg(err(e,fallback));}finally{guard.current=false;if(i===epoch.current)lock(false);}
  }
  async function project(){
    let p:Parsed={text:raw,fields:base};
    for(const k of edits)p=await parse(p.text,k,String(fields[k]));
    return p;
  }
  async function loadAuth(i:number){const file=await read("auth.json");if(i===epoch.current){setAuth(file);setJson(file.text);}}
  function switchTab(next:Tab){
    if(next===tab)return;
    void run(async i=>{
      if(tab==="fields"&&edits.length)reflect(await project());
      if(next==="fields"&&cfg)reflect(await parse(raw));
      if(i!==epoch.current)return;
      tabTo(next);
      if(next==="auth.json"&&!auth)await loadAuth(i);
    },"codexEditor.loadFailed");
  }
  function reload(){
    if(dirty&&!window.confirm(t("codexEditor.discard")))return;
    void run(tab==="auth.json"?loadAuth:loadToml,"codexEditor.loadFailed");
  }
  function save(){
    void run(async i=>{
      const isAuth=tab==="auth.json", file=isAuth?"auth.json":"config.toml", current=isAuth?auth:cfg;
      if(!current||!dirty)return;
      const p=isAuth?null:tab==="fields"?await project():await parse(raw);
      const next=await invoke<Native>("codex_native_editor",{file,text:p?.text??json,revision:current.revision});
      if(i!==epoch.current)return;
      if(isAuth){setAuth(next);setJson(next.text);}else{setCfg(next);reflect({...p!,text:next.text});}
      msg(t("codexEditor.saved"));
    },"codexEditor.saveFailed");
  }
  function input(k:Key){
    const placeholder=t(k==="subModel"||k==="subEffort"?"codexEditor.inherit":"codexEditor.default");
    return <label key={k} className="grid min-w-0 gap-1 text-sm"><span>{t("codexEditor."+k)}</span>
      {k==="subEffort"||k==="effort"?<select className="h-10 min-w-0 rounded-md border border-slate-300 bg-transparent px-2 dark:border-white/20" value={fields[k]} onChange={e=>setFields({...fields,[k]:e.target.value})}>
        <option value="">{placeholder}</option>
        {Array.from(new Set(["none","minimal","low","medium","high","xhigh",fields[k]].filter(Boolean))).map(v=><option key={v} value={v}>{v}</option>)}
      </select>:<Input value={fields[k]} inputMode={["threads","context","threshold"].includes(k)?"numeric":"text"} placeholder={placeholder} maxLength={512} onChange={e=>setFields({...fields,[k]:e.target.value})}/>}
    </label>;
  }
  return <section aria-label={t("codexEditor.title")} className="grid min-w-0 gap-4">
    <header className="flex flex-wrap items-center justify-between gap-3">
      <h1 className="text-xl font-bold">{t("codexEditor.title")}</h1>
      {cliAvailable&&<Button variant="outline" size="sm" disabled={busy} onClick={()=>void run(async()=>{await invoke("launch_tool_cli",{toolId:"codex"});msg(t("toolDirectory.terminalRequested"));},"toolDirectory.terminalFailed")}>{t("toolDirectory.launchTerminal")}</Button>}
    </header>
    <p className="rounded-md bg-slate-100 px-3 py-2 text-sm dark:bg-white/10">{t("codexEditor.scope",{path:tab==="auth.json"?auth?.path??"":cfg?.path??""})}</p>
    <div role="group" aria-label={t("codexEditor.title")} className="flex flex-wrap gap-2">
      {(["fields","config.toml","auth.json"] as const).map(id=><Button key={id} type="button" size="sm" variant={id===tab?"default":"outline"} disabled={busy} aria-pressed={id===tab} onClick={()=>switchTab(id)}>
        {id==="fields"?<SlidersHorizontal size={15}/>:id==="config.toml"?<Code2 size={15}/>:<Braces size={15}/>}
        {id==="fields"?t("codexEditor.fields"):id}
      </Button>)}
    </div>
    {tab==="fields"?<fieldset disabled={busy||!cfg} className="grid min-w-0 gap-3 sm:grid-cols-2">
      {(["subModel","subEffort","threads","effort","review"] as const).map(input)}
      <p className="text-xs text-slate-500 sm:col-span-2">{t("codexEditor.reviewHint")}</p>
      <label className="flex items-center gap-2 text-sm sm:col-span-2"><input type="checkbox" checked={fields.context==="1000000"} onChange={e=>setFields({...fields,context:e.target.checked?"1000000":"",threshold:e.target.checked?(fields.threshold||"900000"):""})}/>{t("codexEditor.oneMillion")}</label>
      {input("context")}{input("threshold")}
      {fields.remoteAvailable&&<label className="flex items-center gap-2 text-sm sm:col-span-2"><input type="checkbox" checked={fields.remote} onChange={e=>setFields({...fields,remote:e.target.checked})}/>{t("codexEditor.remote")}</label>}
    </fieldset>:tab==="config.toml"?<label className="grid min-w-0 gap-1 text-sm">{t("codexEditor.configToml")}<textarea disabled={busy||!cfg} spellCheck={false} value={raw} onChange={e=>setRaw(e.target.value)} className={editor}/></label>:<>
      <label className="grid min-w-0 gap-1 text-sm">{t("codexEditor.authJson")}<textarea disabled={busy||!auth||auth.managed} spellCheck={false} autoComplete="off" value={json} onChange={e=>setJson(e.target.value)} className={editor}/></label>
      <p className="text-xs text-slate-600 dark:text-gray-300">{auth?.managed?t("codexEditor.managed"):t("codexEditor.authHint")}</p>
      <div><Button variant="outline" size="sm" disabled={busy||!auth} onClick={()=>{try{setJson(JSON.stringify(JSON.parse(json),null,2));msg("");}catch{msg(t("codexEditor.invalid"));}}}><Braces size={14}/>{t("codexEditor.format")}</Button></div>
    </>}
    <footer className="sticky bottom-0 flex min-w-0 flex-wrap items-center justify-end gap-2 border-t border-slate-200 bg-white py-3 dark:border-white/15 dark:bg-[#141414]">
      <p role="status" aria-live="polite" className="mr-auto text-sm">{status}</p>
      <Button size="sm" variant="outline" disabled={busy} onClick={reload}><RefreshCw size={14}/>{t("common.reload")}</Button>
      <Button size="sm" disabled={busy||!dirty||(tab==="auth.json"&&!!auth?.managed)} onClick={save}><Save size={14}/>{t("toolDirectory.save")}</Button>
    </footer>
  </section>;
}
