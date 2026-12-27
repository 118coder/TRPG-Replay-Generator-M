/* DOM 只解释鼠标落在哪一行。排序判定与提示、键盘和落笔都用同一份 Rust 计划。 */
(function(MW){
  'use strict';
  function rowAt(el){
    let row=el.closest('#cmTracks .cm-row');
    // 展开的属性属于其上面的图层。不要误把折叠的局部效果当作另外一层。
    while(row?.matches('.cm-prop-row,.cm-prop-group-row'))row=row.previousElementSibling;
    return row?.matches('.cm-layer-row')?row:null;
  }
  function plan(doc,visible,picked,action,target=0){
    const layers=new Map(doc.layers.map(l=>[l.id,l]));
    const folder=layers.get(picked[0])?.extra?.folder?.id;
    const order=visible.filter(id=>layers.has(id)&&layers.get(id).extra?.folder?.id===folder);
    const locked=order.filter(id=>layers.get(id).lock);
    const next=MW.Rules.call('cut.reorder',{order,picked,locked,action,target});
    if(next.every((id,i)=>id===order[i]))return null;
    const swaps=new Map(order.map((id,i)=>[id,layers.get(next[i])]));
    return doc.layers.map(l=>swaps.get(l.id)||l);
  }
  function over(row,y){
    if(!row)throw Error('拖到要插入的图层上方或下方');
    const r=row.getBoundingClientRect();
    return y<r.top+r.height/2?'above':'below';
  }
  MW.Features.Composer.layerOrder={rowAt,plan,over};
})(window.MW);
