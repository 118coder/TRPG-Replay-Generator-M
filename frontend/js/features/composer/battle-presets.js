/* Preset metadata lives in Rust. Only editor illustrations and short descriptions live here. */
(function(MW){
  'use strict';
  const art={
    moon:['斩击','#92f6fa','#285a9e','一道月牙掠过目标，迸开细碎星芒。','M49 10C30 11 12 27 12 46Q24 62 46 49Q27 50 25 37Q23 24 49 10ZM9 55Q33 25 56 19Q28 33 9 55ZM44 28L47 34L53 37L47 40L44 46L41 40L35 37L41 34Z'],
    blaze:['火焰','#ffcd72','#b02f24','火核疾射，命中后炸开一圈炽热余烬。','M38 5Q26 13 25 29Q21 28 18 18Q5 36 18 50Q31 62 46 52Q59 39 45 21L42 32Q36 24 38 5ZM33 31Q31 42 25 43Q24 52 32 54Q46 52 33 31Z'],
    frost:['冰霜','#b6eaff','#4069ce','冰晶从脚下相继升起，碎裂成浅蓝色的光屑。','M32 4L41 22L32 52L23 22ZM32 4V52M12 21L21 28L26 50L13 40ZM52 21L43 28L38 50L51 40ZM7 50L18 54L31 58L46 54L57 50M15 8V18M10 13H20M49 8V16M45 12H53'],
    storm:['雷电','#e3c4ff','#7141c1','电弧锁定目标，雷光纵向劈落。','M35 7L15 34H28L22 57L50 25H36L44 7ZM13 43A23 23 0 0 1 24 11M48 14A23 23 0 0 1 37 54M8 35H14M50 35H56'],
    lotus:['回复','#adffce','#12826a','青莲在目标脚下绽开，光点回升。','M32 9Q15 28 32 46Q49 28 32 9ZM12 19Q10 44 32 46Q25 24 12 19ZM52 19Q54 44 32 46Q39 24 52 19ZM6 35Q12 54 32 48Q52 54 58 35Q42 38 32 48Q22 38 6 35ZM22 54Q32 59 42 54'],
    aegis:['防护','#ffe594','#98702c','金色镜面包围目标，适合表现格挡。不会额外扣血。','M32 6L53 15V29Q51 45 32 57Q13 45 11 29V15ZM32 13L47 19V29Q45 41 32 49Q19 41 17 29V19ZM32 19L35 27L43 30L35 33L32 42L29 33L21 30L29 27Z'],
    void:['暗蚀','#d4adff','#633478','暗核聚拢尘光，向内坍缩后消散。','M43 27A12 12 0 1 1 23 24A12 12 0 0 1 43 27ZM44 17Q60 22 57 36Q53 53 27 54Q55 47 44 17ZM20 47Q3 40 9 23Q15 8 40 10Q11 18 20 47ZM4 43Q29 41 60 19'],
    meteor:['星火','#ffba87','#984162','星群划过天空，先后坠向同一落点。','M52 7L27 41Q23 49 15 45Q8 41 14 33ZM58 18L43 45Q39 49 35 45Q32 42 36 38ZM35 6L19 24Q14 26 13 22Q12 18 17 15ZM11 52H29M35 55H49M51 42L54 47L59 49L54 51L51 56L49 51L44 49L49 47Z'],
    thorn:['束缚','#d0f287','#487c38','带刺藤蔓交织成笼，适合表现定身。','M32 57Q10 48 11 24L22 32L16 10Q39 27 28 43ZM32 57Q54 48 53 24L42 32L48 10Q25 27 36 43ZM32 5L37 15L32 24L27 15ZM7 48L15 46L18 55M57 48L49 46L46 55'],
    blade:['剑阵','#faf0ae','#ad5a33','多道剑光列阵，再聚向目标中心。','M32 4L38 18L34 44H30L26 18ZM24 42L32 46L40 42M32 46V58M9 13L19 21L24 39L20 40L11 26ZM55 13L45 21L40 39L44 40L53 26ZM13 42L23 44M51 42L41 44M16 50L23 47M48 50L41 47'],
    tide:['水系','#8ceeff','#2262ac','卷起一层潮头，浪花沿弧线向外铺开。','M5 42Q15 43 22 26Q31 5 48 16Q57 21 54 31Q43 22 39 31Q35 40 56 43Q47 52 34 43Q27 55 18 47Q12 48 5 42ZM16 41Q21 42 28 30Q30 43 39 44M9 53Q18 57 29 52Q37 57 54 52M18 11Q12 18 18 19Q24 18 18 11Z'],
    butterfly:['回复','#ffc8ed','#a03d85','一群蝶影绕目标升起，花粉随风散开。','M31 34C23 12 6 7 8 20Q8 30 23 34Q7 35 14 48Q24 55 31 36ZM33 34C41 12 58 7 56 20Q56 30 41 34Q57 35 50 48Q40 55 33 36ZM32 21V47M32 30Q30 17 24 16M32 30Q34 17 40 16M32 5V15M27 10H37M32 51V59M28 55H36']
  };
  function get(id){return id?MW.Rules.battlePresets().find(card=>card.id===id):undefined;}
  function info(id){
    const [kind,light,dark,description,path]=art[id]||art.moon;
    return {kind,light,dark,description,path};
  }
  function icon(id){
    const {light,dark,path}=info(id);
    return `<span aria-hidden="true" class="bt-rune" style="--rune-light:${light};--rune-dark:${dark}">
      <svg viewBox="0 0 64 64" fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round">
        <circle cx="32" cy="32" r="29" opacity=".17"/><circle cx="32" cy="32" r="26" stroke-dasharray="1 4" opacity=".4"/>
        <path d="${path}" stroke-width="1.8" fill="currentColor" fill-opacity=".17" fill-rule="evenodd"/>
      </svg></span>`;
  }
  function impact(card){
    return card.amount===0?'不扣血':card.amount<0?`回复 ${-card.amount}`:`伤害 ${card.amount}`;
  }
  // One validated change, including optional assignment. Preserve all references
  // and user-chosen names when tailoring an existing card.
  function prepare(log,options){
    const {id,edit=0,owners=[],fxX=0,fxY=0,fxScale=100}=options;
    const choice=get(id);
    if(!choice)throw Error('技能预设不可用，请重新打开预设库。');
    if(!edit&&log.skills.length>=16)throw Error('本场已有 16 个技能，请先移除一张未使用的技能卡。');
    const copy=structuredClone(log),index=edit?copy.skills.findIndex(item=>item.id===edit):copy.skills.length;
    if(index<0)throw Error('原技能卡已经变动，请重新选择。');
    const current=copy.skills[index];
    if(current?.frames?.length)throw Error('已有自定义命中序列，请新增技能卡，以保留原来的图片。');
    const skill=current||{id:MW.Features.Composer.BattleDocument.nextId(copy.skills),frames:[]};
    if(!current||get(skill.preset)?.name===skill.name){
      const taken=new Set(copy.skills.filter(a=>a!==current).map(a=>a.name));
      let name=choice.name;
      for(let n=2;taken.has(name);n++)name=choice.name+' '+n;
      skill.name=name;
    }
    Object.assign(skill,{preset:id,style:choice.style,fxX,fxY,fxScale});
    copy.skills[index]=skill;
    if(!edit)for(const actor of copy.cast)if(owners.includes(actor.id))actor.skillIds.push(skill.id);
    return {copy,index};
  }
  MW.BattlePresets=Object.freeze({get,info,icon,impact,prepare});
})(window.MW);
