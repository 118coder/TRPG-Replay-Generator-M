/* Rust/WASM 负责整张特效图。这里只将它贴到当前镜头中的施法者、弹道或命中点。 */
(function(MW){
  'use strict';
  const bounded=(v,d,lo,hi)=>Number.isFinite(v)?Math.max(lo,Math.min(hi,v)):d;
  const has=id=>!!id&&MW.Rules.battlePresets().some(p=>p.id===id);
  const enabled=skill=>skill?.style!=='frames'&&has(skill?.preset);
  function anchor(scene){
    const target=scene.figures.find(f=>f.index===scene.entry.target),{skill}=scene;
    const height=target.height;
    return {x:target.x+height*bounded(skill.fxX,0,-100,100)/100,
      y:target.y+height*(bounded(skill.fxY,0,-100,100)/100-0.48),height};
  }
  function draw(g,scene,front){
    const {skill,progress:p,stage,entry}=scene;
    // Imported frames replace the corresponding phase, even on a preset card.
    if(!enabled(skill)||p<=0||p>=1||(!front&&stage!=='hit')||
      (stage==='cast'&&skill.castFrames?.length)||(stage==='flight'&&skill.flightFrames?.length))return;
    const to=anchor(scene),caster=scene.figures.find(f=>f.index===entry.actor);
    const direction=to.x>=caster.x?1:-1;
    const fromX=caster.x+direction*Math.min(132,caster.height*0.32);
    const fromY=caster.y-caster.height*0.48;
    const dx=to.x-fromX,dy=to.y-fromY;
    const scale=bounded(skill.fxScale,100,50,180)/100;
    const pixels=g.getTransform();
    const outputScale=Math.max(Math.hypot(pixels.a,pixels.b),Math.hypot(pixels.c,pixels.d));
    const targetHeight=Math.min(to.height,480),sourceHeight=Math.min(caster.height,440);
    const width=outputScale*2.56*scale*(stage==='hit'?targetHeight:Math.max(targetHeight,sourceHeight));
    const size=width<300?256:width<445?384:width<625?512:768;
    const image=MW.Rules.battleFx(skill.preset,p,front,size);
    if(!image)return;
    const u=image.stage==='cast'?0:image.stage==='hit'?1:image.t;
    const arch=Math.min(148,Math.hypot(dx,dy)*0.14+44);
    const side=(sourceHeight+(targetHeight-sourceHeight)*u)*2.56*scale;
    g.save();g.translate(fromX+dx*u,fromY+dy*u-4*arch*u*(1-u));
    if(image.stage==='flight')g.rotate(Math.atan2(dy-4*arch*(1-2*u),dx));
    else if(direction<0)g.scale(-1,1);
    // The next WASM call can reuse this surface, so consume it synchronously.
    g.drawImage(image.canvas,-side*0.5,-side*0.5,side,side);g.restore();
  }
  MW.BattleFX=Object.freeze({has,enabled,anchor,draw});
})(window.MW);
