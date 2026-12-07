import { Input } from "./ui/input";
import { t } from "../lib/i18n";

type Options = Record<string,unknown>;
export default function CodexCardOptions({value,change}:{value:Options;change:(v:Options)=>void}){
  function set(key:string,v:unknown){
    const next={...value};
    if(v===""||v===undefined) delete next[key];
    else next[key]=v;
    change(next);
  }
  return <details className="rounded-md border border-slate-200 p-3 dark:border-white/15">
    <summary className="cursor-pointer font-semibold">{t("cc.cardOptions")}</summary>
    <div className="mt-3 grid gap-3 sm:grid-cols-2">
      {["subModel","effort","subEffort","context","threshold"].map(key=><label key={key} className="grid min-w-0 gap-1">
        <span>{t("codexEditor."+key)}</span>
        {key==="effort"||key==="subEffort"?<select className="h-10 rounded-md border border-slate-300 bg-transparent px-2 dark:border-white/20" value={String(value[key]??"")} onChange={e=>set(key,e.target.value)}>
          <option value="">{t("codexEditor.default")}</option>{["none","minimal","low","medium","high","xhigh"].map(e=><option key={e}>{e}</option>)}
        </select>:<Input type={key==="subModel"?"text":"number"} min={1} step={1} maxLength={512} value={String(value[key]??"")} placeholder={t("codexEditor.default")} onChange={e=>set(key,e.target.value===""?"":key==="subModel"?e.target.value:Number(e.target.value))}/>}
      </label>)}
      <label className="flex items-center gap-2"><input type="checkbox" checked={value.context===1000000} onChange={e=>change({...value,context:e.target.checked?1000000:undefined,threshold:e.target.checked?(value.threshold??900000):undefined})}/>{t("codexEditor.oneMillion")}</label>
      <label className="flex items-center gap-2"><input type="checkbox" checked={value.remote===true} onChange={e=>set("remote",e.target.checked||undefined)}/>{t("codexEditor.remote")}</label>
    </div>
  </details>;
}
