import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Translator } from "../i18n";

interface Entity {
 id:string;
 kind:string;
 name:string;
 path?:string;
 source:string;
 attributes?:Record<string, unknown>;
 column_utf8?:number;
 language?:string;
 line?:number;
 snippet?:string;
}
interface Result {
 results:Array<Entity | {entity:Entity; edge:{kind:string;inferred:boolean;evidence:string}}>;
 observed_ms:number;
 elapsed_ms:number;
 documents:number;
 parsing?:{parsed:number;unsupported:number;syntax_errors:number;location_only_files:number};
 coverage:{snapshot_age_ms?:number;unstable?:boolean;truncated:boolean;unreadable:number};
 next_offset:number|null;
 warnings:string[];
}
export function ContextPanel({query,mode,t}:{query:string;mode:string;t:Translator}) {
 const [selected,select]=useState<Entity|null>(null);
 const [page,setPage]=useState<Result|null>(null);
 const [offset,setOffset]=useState(0);
 const [failed,fail]=useState(false);
 function label(value?:string) {
   if (!value) return "";
   const key="evidence."+value;
   const translated=t(key);
   return translated===key?value:translated;
 }
 const modes=mode==="symbols"?["definition","references","all"]:mode==="text"?["terms","literal"]:[];
 const [match,setMatch]=useState(modes[0]);
 const [refresh,setRefresh]=useState(0);
 const needsQuery=mode==="text"||mode==="symbols";
 const seq=useRef(0);
 useEffect(()=>{select(null);setOffset(0)},[query,mode,match]);
 useEffect(()=>{
  const id=++seq.current;
  setPage(null);
  fail(false);
  if(needsQuery&&!query.trim())return;
  const timer=setTimeout(()=>{
   const method=selected?"get_related_entities":mode==="symbols"?"search_symbols":mode==="text"?"search_content":"search";
   const args=selected?{id:selected.id,offset}:needsQuery?{query,offset,mode:match}:{kind:mode,query,offset};
   invoke<Result>("machine_context",{method,args}).then(data=>{
    if(id===seq.current)setPage(data)
   }).catch(()=>{if(id===seq.current)fail(true)});
  },250);
  return ()=>{clearTimeout(timer);seq.current++}
 },[mode,query,selected,offset,needsQuery,match,refresh]);
 return <section className="aura-context">
   <div className="aura-toolbar">
     {modes.length>0&&<select aria-label={t("aura.match")} className="lce-chip" value={match} onChange={e=>setMatch(e.target.value)}>
       {modes.map(key=><option key={key} value={key}>{t("aura."+key)}</option>)}
     </select>}
     <button type="button" className="lce-chip" disabled={needsQuery&&!query.trim()} onClick={()=>setRefresh(n=>n+1)}>{t("aura.refresh")}</button>
   </div>
   {mode==="symbols"&&<p className="aura-guide">{t("aura.syntax")}</p>}
   {selected&&<div className="aura-detail"><button type="button" className="lce-chip" onClick={()=>{select(null);setOffset(0)}}>← {t("aura.back")}</button>
   <h3>{selected.name}</h3><code>{selected.path}</code><p>{label(selected.source)}</p>
   {Object.entries(selected.attributes??{}).map(([k,v])=><span key={k}>{label(k)} · {String(v)} </span>)}</div>}
   {failed?<p role="alert">{t("aura.fail")}</p>:!page?<p>{t(needsQuery&&!query.trim()?"aura.enter":"aura.busy")}</p>:<>
   <div className="aura-line">{new Date(page.observed_ms).toLocaleTimeString()} · {page.elapsed_ms} ms{needsQuery&&<> · {t("aura.docs",{n:page.documents})}</>}
    {!!page.coverage.snapshot_age_ms&&<> · {t("aura.age",{n:page.coverage.snapshot_age_ms})}</>}
    {page.coverage.unstable&&<b> · {t("aura.conflict")}</b>}
    {(page.coverage.truncated||page.coverage.unreadable>0||page.warnings.length>0)&&<b> · {t("aura.partial")}</b>}</div>
   {page.parsing&&<p className="aura-line">{t("aura.parsing",{n:page.parsing.parsed, bad:page.parsing.syntax_errors, other:page.parsing.unsupported, limited:page.parsing.location_only_files})}</p>}
   {page.results.length===0&&<p>{t("aura.empty")}</p>}
   {page.results.map(row=>{
     const item="entity" in row?row.entity:row;
     const content=<>

       <strong>{item.name??item.path}</strong> <small>{"edge" in row?label(row.edge.kind)+(row.edge.inferred?" · "+t("aura.inferred"):""):label(item.kind)}</small>
       <div>{item.path??item.source}{item.line!=null&&" · "+item.line}{item.column_utf8!=null&&":"+item.column_utf8} {item.language}</div>
       {item.snippet&&<code>{item.snippet}</code>}
       {"edge" in row&&<div>{t("aura.evidence")} · {label(row.edge.evidence)}</div>}
       {item.line!=null&&<small>{label(item.source)}</small>}
     </>;
     return item.id
       ? <button type="button" className="aura-result" key={item.id} onClick={()=>{select(item);setOffset(0)}}>{content}</button>
       : <div className="aura-result" key={JSON.stringify([item.path,item.line,item.column_utf8,item.kind])}>{content}</div>;
   })}
   {offset>0&&<button type="button" className="lce-chip" onClick={()=>setOffset(0)}>{t("aura.first")}</button>}
   {page.next_offset!==null&&<button type="button" className="lce-chip" onClick={()=>setOffset(page.next_offset??0)}>{t("aura.more")} →</button>}
   </>}
 </section>
}
