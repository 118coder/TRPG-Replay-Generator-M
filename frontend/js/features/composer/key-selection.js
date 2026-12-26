/* One selection transaction. Resolve live keys first; apply a Rust-validated plan only once. */
(function(MW){
  'use strict';
  MW.Features.Composer.editPropertyKeys = function ({doc, selected, tracks, parse, delta, commit, root}) {
    const groups=new Map();
    for(const id of selected){
      const [layerId,token,time]=id.split('|'), layer=doc.layers.find(l=>l.id===+layerId);
      const parsed=parse(token), prop=parsed?.prop, param=parsed?.paramKey;
      const track=layer&&parsed&&tracks.entryOf(layer,prop,param);
      if(!track||!root.querySelector(`.cm-prop-row:not([hidden])[data-prop-row="${CSS.escape(layerId+':'+token)}"]`)){
        throw Error('选中的属性已折叠、被筛掉或有变化，请重新选点');
      }
      if(!groups.has(track))groups.set(track,{track,layer,prop,param,token,picked:[]});
      groups.get(track).picked.push(+time);
    }
    const items=[...groups.values()];
    // A zero shift validates the entire selection for deletion without making an edit.
    const {moves}=MW.Rules.call('cut.keys',{delta,tracks:items.map(({layer,track,picked})=>({
      start:layer.a,end:layer.b,locked:!!layer.lock,all:track.keys.map(k=>k.t),picked,
    }))});
    const next=new Set();
    commit();
    items.forEach(({track,layer,token,prop,param},i)=>{
      const map=new Map(moves[i]);
      if(!delta){
        track.keys=track.keys.filter(k=>!map.has(k.t));
        if(!track.keys.length)tracks.remove(layer,prop,param);
        return;
      }
      for(const k of track.keys)if(map.has(k.t)){
        k.t=map.get(k.t);next.add(`${layer.id}|${token}|${k.t}`);
      }
      track.keys.sort((a,b)=>a.t-b.t);
    });
    return next;
  };
})(window.MW);
