//! 演出台 AE Video Copilot FX Console 快捷特效面板（1:1 对齐 Web `frontend/js/features/composer/fx-console.js`）。
//! 纯 Rust 自包含模块：主线通过 `#[path = "fx_console.rs"] pub mod fx_console;` 挂接即可，
//! 也可在无头测试中通过 `#[path = "../src/fx_console.rs"] mod fx_console;` 独立加载。

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use egui::{Align, Align2, Color32, Context, Event, Id, Key, Modifiers, Pos2, Rect, Rounding, Stroke, Ui, Vec2};
use mw_ui_core::gen_assets::effect_catalog::EFFECT_CATALOG;
use mw_ui_core::state::{AppState, ToastLevel};
use mw_ui_core::tokens::Tokens;

#[path = "composer_data.rs"]
mod composer_data;
#[path = "widgets.rs"]
mod widgets;

pub const MAX_RECENT: usize = 8;
pub const MAX_SHOW: usize = 24;
pub const MAX_CAT_SHOW: usize = 64;
pub const RECENT_KEY: &str = "mw.fxConsole.recent";

pub const CATS: [(&str, &str); 8] = [
    ("all", "全部"),
    ("shader", "着色器/调色"),
    ("trans", "转场"),
    ("particle", "粒子"),
    ("fx", "氛围/特效"),
    ("curtain", "幕布"),
    ("act", "动作"),
    ("preset", "预设"),
];

const ADJUSTMENT_IDS: [&str; 5] = ["color.hue", "color.saturation", "color.exposure", "color.blur", "color.glow"];
const DEFAULT_KEYS: [&str; 14] = [
    "adjust:layer", "color:color.hue", "color:color.saturation", "color:color.exposure",
    "color:color.blur", "color:color.glow", "preset:memoryStack", "flip:flipX",
    "flip:flipY", "fx:fx.shake", "fx:cine.sill", "fx:cine.rain", "fx:cine.dust", "fx:cine.plume",
];

#[derive(Clone, Debug, PartialEq)]
pub struct FxEntry {
    pub key: String,
    pub kind: String,
    pub id: String,
    pub name: String,
    pub group_name: String,
    pub doc: String,
    pub badge: String,
    pub badge_cls: String,
    pub global: bool,
    pub idx: Option<usize>,
    pub preset_id: Option<String>,
    pub name_l: String,
    pub id_l: String,
    pub group_l: String,
    pub doc_l: String,
    pub ini: String,
    pub group_ini: String,
    pub aliases: Vec<String>,
}

/// 与 Web `entryCategory` 完全一致。
pub fn entry_category(e: &FxEntry) -> &'static str {
    entry_category_raw(&e.id, &e.kind)
}

fn entry_category_raw(id: &str, kind: &str) -> &'static str {
    if kind == "mine" || kind == "userPreset" {
        "preset"
    } else if id.starts_with("trans.") {
        "trans"
    } else if id.starts_with("particle.") {
        "particle"
    } else if id.starts_with("curtain.") {
        "curtain"
    } else if id.starts_with("act.") || id.starts_with("transform.") || kind == "motion" {
        "act"
    } else if kind == "color" || kind == "adjustLayer" || kind == "memoryStack" || id.starts_with("cine.") {
        "shader"
    } else {
        "fx"
    }
}
// AUTO-GENERATED alias tables aligned 1:1 with Web fx-console.js
pub const DISPLAY_INI: &[(&str, &str)] = &
    [
        ("adjust.layer", "tztc"),
        ("memory.stack", "tztchysd"),
        ("color.exposure", "bg"),
        ("transform.flipX", "spfz"),
        ("transform.flipY", "czfz"),
    ];
pub const EXTRA_ALIASES: &[(&str, &[&str])] = &
    [
        ("transform.flipX", &["spfz", "flipx", "flip", "hflip", "水平翻转", "镜像", "翻转"]),
        ("transform.flipY", &["czfz", "flipy", "vflip", "垂直翻转", "镜像", "翻转"]),
        ("adjust.layer", &["tztc", "tz", "dtc", "adj", "adjustment", "adjust"]),
        ("memory.stack", &["hysd", "hy", "memory", "retro", "回忆", "复古"]),
        ("color.hue", &["sx", "hue", "sexiang", "色相"]),
        ("color.saturation", &["bhd", "bh", "sat", "saturation", "饱和"]),
        ("color.exposure", &["bg", "pg", "exp", "exposure", "liangdu", "ld", "曝光", "亮度"]),
        ("color.blur", &["mh", "gs", "blur", "mohu", "gauss", "高斯", "模糊"]),
        ("color.glow", &["fg", "wg", "glow", "faguang", "发光", "辉光"]),
        ("fx.shake", &["zp", "zd", "shake", "zhenping", "抖动", "震屏"]),
        ("fx.mono", &["hb", "hd", "mono", "bw", "黑白", "灰度"]),
        ("fx.flash", &["sg", "sb", "flash", "闪光", "闪白"]),
        ("fx.vignette", &["aj", "yj", "vignette", "暗角"]),
        ("fx.glitch", &["gz", "glitch", "故障"]),
        ("fx.zoomblur", &["jjmh", "zbmh", "zoomblur", "径向模糊"]),
        ("cine.gblur", &["gsmh", "gblur", "gaussian", "blur", "高斯模糊", "模糊"]),
        ("cine.dropshadow", &["ty", "yy", "dropshadow", "shadow", "投影", "阴影"]),
        ("cine.aeglow", &["hg", "fg", "glow", "aeglow", "辉光", "发光"]),
        ("cine.chroma", &["rgb", "sc", "chroma", "chromatic", "色差", "色散"]),
        ("cine.vignette", &["aj", "yj", "vignette", "ccvignette", "暗角"]),
        ("cine.levels", &["sj", "levels", "色阶"]),
        ("cine.tint", &["ssd", "tint", "双色调", "着色"]),
        ("cine.mosaic", &["msk", "mosaic", "马赛克", "像素化"]),
        ("cine.linearwipe", &["xxcc", "linearwipe", "wipe", "线性擦除", "擦除"]),
        ("cine.radialwipe", &["jxcc", "radialwipe", "扇形擦除", "径向擦除"]),
        ("cine.turbulence", &["tlzh", "turbulence", "displace", "湍流置换", "扭曲"]),
        ("cine.ramp", &["jbdj", "ramp", "gradient", "渐变叠加", "渐变"]),
        ("cine.glitch", &["gzsl", "gz", "glitch", "san", "故障", "撕裂", "掉san"]),
        ("cine.halation", &["jpgy", "halation", "film", "光晕", "胶片光晕"]),
        ("cine.kuwahara", &["yhbc", "kuwahara", "oil", "paint", "油画", "水彩", "笔触"]),
        ("cine.swirl", &["xwnq", "swirl", "vortex", "漩涡", "扭曲", "催眠"]),
        ("cine.kaleido", &["wht", "kaleido", "kaleidoscope", "万花筒", "镜像"]),
        ("cine.prism", &["ljss", "prism", "rainbow", "dispersion", "棱镜", "色散", "彩虹"]),
        ("cine.posterize", &["mhfs", "posterize", "comic", "cel", "漫画", "分色", "色调分离"]),
        ("cine.splittoning", &["flsd", "split", "toning", "分离色调", "达芬奇"]),
        ("cine.tiltshift", &["yzwx", "tiltshift", "miniature", "dof", "移轴", "微缩", "景深"]),
        ("cine.nightvision", &["ysy", "nv", "nightvision", "夜视", "夜视仪", "侦查"]),
        ("cine.thermal", &["rcx", "thermal", "infrared", "热成像", "红外"]),
        ("cine.bloomgpu", &["dyrg", "bloomgpu", "bloom", "glow", "柔光", "泛光"]),
        ("cine.radialblur", &["jxcjmh", "jxmh", "radialblur", "zoom", "impact", "径向", "冲击", "暴击"]),
        ("cine.vhs", &["vhs", "cd", "tape", "analog", "磁带", "录像", "伪纪录片"]),
        ("cine.godrays", &["tjsg", "sg", "godrays", "tyndall", "神光", "丁达尔", "圣光"]),
        ("cine.rainglass", &["ydbl", "rain", "rainglass", "glass", "雨滴", "玻璃", "雨窗"]),
        ("cine.crosshatch", &["gbsm", "sm", "hatch", "crosshatch", "sketch", "钢笔", "素描", "排线", "手记"]),
        ("cine.oldfilm", &["ldy", "oldfilm", "film", "scratch", "老电影", "划痕", "放映机"]),
        ("cine.duotone", &["ssys", "duotone", "duo", "poster", "双色", "映射", "海报"]),
        ("cine.anaglyph", &["hqlt", "anaglyph", "stereo", "3d", "红青", "立体", "重影"]),
        ("cine.waterripple", &["sbly", "ripple", "water", "dream", "水波", "涟漪", "梦境"]),
        ("cine.hexmosaic", &["lbxmsk", "hex", "hexmosaic", "蜂巢", "六边形", "马赛克"]),
        ("cine.lightleak", &["dylg", "lightleak", "leak", "flare", "漏光", "回忆"]),
        ("cine.inkwash", &["smxz", "ink", "inkwash", "sumi", "水墨", "宣纸", "古风"]),
        ("cine.caustics", &["sxjs", "caustics", "underwater", "水下", "焦散", "深海"]),
        ("cine.orton", &["mhrj", "orton", "glow", "dream", "梦幻", "柔焦", "告白"]),
        ("cine.frosted", &["mblwh", "frosted", "glass", "blur", "毛玻璃", "磨砂", "雾化"]),
        ("cine.chromawave", &["hjbw", "chromawave", "psychedelic", "wave", "幻觉", "波纹", "san"]),
        ("cine.sketchbook", &["cqhb", "sketchbook", "pencil", "diary", "彩铅", "绘本", "手帐"]),
        ("cine.emboss", &["fdyy", "emboss", "relief", "stone", "浮雕", "压印", "拓印"]),
        ("cine.solarize", &["affz", "solarize", "sabattier", "暗房", "反转", "中途曝光"]),
        ("cine.retropal", &["fgsb", "retropal", "gameboy", "pixel", "复古", "色板", "像素"]),
        ("cine.focuspulse", &["hxjj", "focuspulse", "breathe", "pulse", "呼吸", "聚焦"]),
        ("cine.watercolor", &["scsh", "watercolor", "paint", "水彩", "湿画"]),
        ("cine.blueprint", &["lttz", "blueprint", "cyanotype", "蓝图", "图纸", "建筑"]),
        ("cine.neonedge", &["nhmb", "neonedge", "neon", "cyber", "霓虹", "描边"]),
        ("cine.anamorphic", &["kymyb", "anamorphic", "flare", "宽银幕", "耀斑", "眩光"]),
        ("cine.frostedge", &["shnj", "frostedge", "frost", "ice", "霜花", "凝镜", "冰霜"]),
        ("cine.infrared", &["hwjp", "infrared", "aerochrome", "红外", "假彩"]),
        ("cine.ledmatrix", &["leddz", "ledmatrix", "led", "matrix", "点阵", "巨幕"]),
        ("cine.filmweave", &["pmwd", "filmweave", "projector", "片门", "放映"]),
        ("cine.prismtunnel", &["ljsd", "prismtunnel", "tunnel", "棱镜", "隧道", "穿越"]),
        ("cine.comicink", &["rmwd", "comicink", "manga", "screentone", "日漫", "网点", "漫画"]),
        ("fx.sanloss", &["dsan", "san", "sanloss", "掉san", "疯狂", "克苏鲁"]),
        ("fx.crimson", &["fhzy", "crimson", "战意", "绯红"]),
        ("fx.celestial", &["sjwg", "celestial", "圣洁", "微光"]),
        ("fx.abyss", &["shhy", "abyss", "深海", "寒渊"]),
        ("fx.sunset", &["lryh", "sunset", "落日", "余晖", "黄昏"]),
        ("fx.moonlit", &["ysqh", "moonlit", "moon", "月色", "清辉"]),
        ("fx.toxic", &["zqdw", "toxic", "poison", "瘴气", "毒雾"]),
        ("fx.nostalgia", &["hpjm", "nostalgia", "amber", "琥珀", "旧梦"]),
        ("fx.scanflash", &["sms", "scanflash", "扫描闪"]),
        ("fx.shatter", &["sps", "shatter", "碎屏"]),
        ("particle.feather", &["ym", "feather", "羽毛"]),
        ("particle.blood", &["fhy", "blood", "绯红雨", "血雨"]),
        ("particle.snow_crystal", &["bjxh", "snowcrystal", "冰晶", "雪花"]),
        ("particle.matrix", &["sjl", "matrix", "data", "数据流", "黑客"]),
        ("particle.dandelion", &["pgy", "dandelion", "蒲公英"]),
        ("particle.note", &["yf", "note", "music", "音符"]),
        ("particle.bat", &["bfq", "bat", "蝙蝠", "古堡"]),
        ("particle.butterfly", &["yd", "butterfly", "幽蝶", "灵蝶", "蝴蝶"]),
        ("particle.spores", &["ylbz", "spore", "spores", "孢子", "菌孢"]),
        ("particle.confetti", &["qdzx", "confetti", "纸屑", "彩纸", "庆典"]),
        ("particle.lantern", &["td", "kmd", "lantern", "天灯", "孔明灯", "祈愿"]),
        ("particle.rune", &["asfw", "rune", "magic", "奥术", "符文", "法阵"]),
        ("particle.thunder_spark", &["lddh", "thunder", "spark", "lightning", "雷电", "电弧", "静电"]),
        ("particle.meteor", &["lxy", "meteor", "shootingstar", "流星", "流星雨"]),
        ("fx.irisflash", &["jjsh", "iris", "irisflash", "聚焦", "闪环"]),
        ("fx.inkburst", &["mjbj", "ink", "inkburst", "墨迹", "迸溅"]),
        ("curtain.iris_close", &["ykbm", "iris", "圆孔", "闭幕", "光孔"]),
        ("curtain.diamond_close", &["lxbm", "diamond", "菱形", "闭幕"]),
        ("curtain.shutter_snap", &["kmhp", "shutter", "快门", "合拍"]),
        ("curtain.velvet_drop", &["jcwm", "velvet", "curtain", "剧场", "帷幕", "红绒"]),
        ("act.breathe", &["hxqf", "breathe", "呼吸", "起伏"]),
        ("act.shiver", &["jc", "shiver", "惊颤", "哆嗦"]),
        ("act.float", &["xfpy", "float", "levitate", "悬浮", "漂移"]),
        ("act.spin", &["xsyq", "spin", "旋转", "旋身"]),
        ("trans.curtain_lr", &["sfdk", "curtain", "door", "双扉", "对开", "剧场"]),
        ("trans.hexgrid", &["fcjz", "hex", "hexgrid", "蜂巢", "六边形"]),
        ("trans.slashwipe", &["jqzq", "slash", "katana", "剑气", "斩切"]),
        ("trans.swirlwipe", &["xwjq", "swirl", "vortex", "漩涡", "卷切"]),
        ("trans.pageflip", &["syfj", "pageflip", "book", "翻页", "书页"]),
        ("trans.spotlight", &["jgzc", "spotlight", "stage", "聚光", "圆斑"]),
        ("trans.shatterwipe", &["jmsl", "shatter", "mirror", "碎裂", "镜面"]),
        ("trans.glitchbars", &["xhhq", "glitchbars", "scan", "信号", "横切"]),
        ("particle.talisman", &["hfz", "talisman", "符纸", "黄符", "道士"]),
        ("particle.gold_coin", &["jby", "coin", "gold", "金币", "发财"]),
        ("particle.glass_shard", &["sbl", "glass", "shard", "碎玻璃"]),
        ("particle.ink_petal", &["hy", "inkpetal", "黑樱", "暗夜花瓣"]),
        ("particle.maple", &["hye", "maple", "红叶", "秋枫"]),
        ("particle.snow_storm", &["bfx", "blizzard", "snowstorm", "暴风雪"]),
        ("particle.constellation", &["xzlx", "constellation", "星座", "星空", "占卜"]),
        ("particle.paper_crane", &["qzh", "crane", "纸鹤", "折纸"]),
        ("particle.koi", &["lgjl", "koi", "锦鲤", "金鱼"]),
        ("particle.ripples", &["ylly", "ripples", "水波", "涟漪", "水花"]),
        ("particle.aurora", &["jgpd", "aurora", "北极光", "光幕"]),
        ("particle.fireworks", &["xyhh", "fireworks", "花火", "烟花", "焰火"]),
        ("fx.critical_cross", &["szbj", "crit", "cross", "十字暴击", "大成功"]),
        ("fx.heartbeat_red", &["cmbd", "heartbeat", "赤脉", "搏动"]),
        ("fx.rune_circle", &["fzsx", "rune", "circle", "法阵", "召唤"]),
        ("fx.static_burst", &["dxhb", "static", "电雪花", "断讯"]),
        ("fx.cyberpunk", &["sbnh", "cyberpunk", "赛博", "霓虹"]),
        ("fx.winter", &["ldhs", "winter", "凛冬", "寒霜"]),
        ("fx.golden", &["hjsk", "golden", "黄金时刻"]),
        ("fx.horror_bw", &["mpjh", "horrorbw", "默片", "惊魂"]),
        ("curtain.split_diag", &["xlbm", "diag", "斜裂", "闭幕"]),
        ("curtain.blinds_shut", &["bybh", "blinds", "百叶"]),
        ("curtain.barn_door", &["sfth", "barndoor", "双扉", "推合"]),
        ("curtain.heart_iris", &["xxbm", "heart", "心形", "闭幕"]),
        ("act.shake_head", &["yt", "shakehead", "摇头"]),
        ("act.bounce", &["hhqy", "bounce", "欢呼", "雀跃"]),
        ("act.recoil", &["jthy", "recoil", "惊退", "后仰"]),
        ("act.bow", &["jgzy", "bow", "鞠躬", "致意"]),
    ];

pub const PINYIN_BUCKETS: &[(&str, &str)] = &
    [
("a", "俺傲凹吖哀哎唉啊嗌嗳嗷坳埃埯奥媪嫒安岙岸庵廒懊拗按挨捱揞敖昂暗暧案桉氨澳熬爱犴獒瑷癌皑盎矮砹碍翱聱肮胺艾蔼螯袄谙遨鏊鏖铵锕锿阿隘霭鞍骜鳌鹌黯"),
("b", "不丙亳伯伴佰便保俾倍傍傧八兵冫冰别剥办勃勹包匕北匾半卑博卜卞卟变叭吡吧呗哔哺啵嘣嚓坂坌坝埔埠堡壁备奔妣婊婢嬖孛孢宝宾岜崩巴币布帛帮并庇庳弁弊弼彪彬彼必忭怖悖悲惫愎憋扁扒扮扳把报抱拌拔拜拨捌捕捭掰搏搬摆摈摒播擘敝斌斑晡暴本杓杯板柄柏标梆棒榜槟標檗步殡比毕毖毙汴波泵浜渤滗滨濒濞灞灬炳焙煲煸爆爸版狈狴玢玻班璧瓣瓿甏甭畀畚疤病痹瘢瘪瘭癍白百砭碑碚碥碧磅礴禀秉秕稗窆笆笔笨笾筚箅箔篦簸簿粑編绊绑绷缏编缤罢耙背胞脖膀膊膑膘臂舨般舭舶芘芭苄苞苯茇荜荸菝菠萆葆蒡蓓蓖蔽蕃薄薜蚌蝙补表被裨裱褊褒褓褙襞谤豳豹贝败贬贲趵跋跛跸踣蹦蹩辈辨辩辫边迸逋逼遍避邦邴邶部鄙醭鐾钚钡钣钯钵钸钹铂铋锛镑镔镖镳闭阪陛雹霸靶鞭鞴颁飑飙飚饱饼饽驳骠髀髌髟鬓魃鲅鲍鳊鳔鳖鸨鹁鹎鼻龅"),
("c", "丑丛丞串乘亍产仇从仓传伥伧伺侈侧侪促俦倡偿储催傺充冁册冲凑出刍创初刺匆厂厕厝厨参叉叱吃吵吹呈呲哒哧唇唱啐啜啻喘嗒嗔嗤嘈嘲噌囱场坼垂城埕塍墀处姹娼婵媸嫦存孱宠宸察寸尘尝尺层屮岑岔崇崔嵯巛川巢差帱常幢床廛弛彩彳彻徂徜忏忖忡忱怅怆怊怵恻悴惆惝惨惩惭愁慈憧憷成戳才扯承抄抻抽拆持挫挿捶掣措掺插揣搀搋搐搓搽摧撑撤撮撺操擦敕敞斥昌春昶晁晟晨曹曾朝杈材村杵枞枨查柴柽棰椽椿楚楮榇榱槌槎槽樗橙橱檫次此殂残毳氅氚汆汊池沉沧测涔淙淬淳滁漕潮潺澄澈澶灿炊炒炽焯爨猖猜猝猹琛琮璀璁璨瓷畅畜畴疮疵痤痴瘁瘛瘥瘳皴眵睬瞅瞠矗矬砗础碜碴磁磋礤祠禅秤称程稠稱穿窗窜笞策筹篡篪簇粗粲粹糍糙纯绌绰绸缠羼翅翠耖耷耻聪肠脆脞腠膪臣臭舂舛舡舱船艚艟艹苁苌苍茈茌茨茬茶茺草莼菖菜萃葱蒇蔟蔡藏虫虿蚕蚩蛏蜍蝉蝽螬螭蟾蠢衩衬裁裎褚褫觇触詞词诚诧谄谌谗谶豉豺财赐赤趁超踌踔踟踩踹蹉蹙蹭蹰蹴蹿躇躔车辍辏辞辰辶迟逞遄郴酬酲醇醋采钏钗钞铖铲铳锄锉错锤锸镡镩镲闯阊阐陈除陲雌雏雠颤餐饬馇馋驰骋骖骢骣鬯魑鲳鸱鹑鹚鹾黜黪齿龀龊"),
("d", "丁东丢丹仃代佃但低侗俄倒傣儋兑党兜典冬冻凋凳凼刀刁刂到剁动動单叠叨叮叼吊吨呆呔咄咚哆哚啖啶喋嗲嘀嘟噔囤地坫坻垌垛垤垫埭堆堕堞堤堵墩多大夺奠妒妲娣娥婀嫡宕定对导対對屙岛岱岽峒峨嶝巅帝带底店度弟弹当待得德忉怛怠怼恫悼惦惮惰憝懂戥戴打抖抵担挡捣掂掇掉掸揲搭敌敦斗断旦朵杜柢栋档棣椟椴歹殆殚段殿毒氐氘氡氮沌沓洞涤淀淡渎渡滇滴澹灯炖点煅爹牍牒犊狄独玎玳玷瓞甙电甸疔疸痘瘅瘩癜癫登的盗盯盹盾眈睇督睹瞪短砀砘砥硐碇碉碓碘碟碲磴礅祷稻窦端笃笛笪第等答箪篼簖簟簦籴纛绐缍缎缔羝翟耋耵耽聃肚胆胨胴腚舵芏荡荻莪菪萏董蒂蔸蚪蛋蝶蠹袋裆裰褡觌订讹诋诞读调谍谛谠豆貂贷赌赕趸跌跺踮踱蹀蹈蹬蹲躲达迨迪迭递逗逮遁道邓邸郸都酊钉钓钝钭钿铎铛铞铥铫锇锝锭锻镀镝镦镫闘队阽陡雕靛靼鞑顶顿颠骀骶髑鬥鲷鲽鸫鹅黛點黩鼎"),
("e", "二儿厄呃噩垩尔恩恶愕扼摁洱珥而耳腭苊萼蒽蛾诶谔贰轭迩遏鄂铒锷颚额饵饿鲕鳄鸸鹗"),
("f", "丰乏付份仿伏伐佛俘俯俸偾傅冯凡凤凫分副匐匚匪反发吠否吩呋呒咐唪啡嘎坊坟垡复夫奉奋妃妇妨孚孵富封尜峰帆幅幞幡府废弗復忿怫悱愤房扉扶抚拂拊放敷斐斧方旮服枋枫桴梵棼榧樊氛氟汾沣沸法泛浮涪淝滏瀵烦烽焚燔父犯狒珐甫畈番疯痱矾砜砝砩祓福稃符筏篚粉粪繁纷纺绂绋绯缚缝缶罘罚翡翻肤肥肪肺腐腑腓腹舫艴芙芬芳芾苻范茯莩菔菲葑藩蘩蚨蜂蜉蜚蝠蝮袱覆讣讽访诽负贩费赋赙赴趺跗蹯辅辐返逢邡郛酆酚釜钆钒钫锋镄阀阜阝防附霏非风飞饭馥驸鲂鲋鲱鲼鳆麸黻黼鼢"),
("g", "丐丨个乖亘仡估佝供倌光公共关冈冠刚刮刽刿剐割功勾匦卦古各告呙呱咕咣咯哏哥哽哿嗝嘏噶固国圪圭坩垓垢埂埚塥够妫姑媾孤宄官宫寡尕尬尴岗岣崞崮工巩帼干广庋庚廾弓彀归怪恭惯感戆戈戤拐拱挂掴掼搁搞搿擀改攻故敢旰晷更杆杠杲构果枸柑柜栝根格桂桄桧梏梗棍棺椁概槁槔橄歌毂汞汩沟沽泔涫淦港溉滚澉灌牯牿犷狗猓珙瑰瓜甘疙疳痼癸皈皋盖盥睾瞽矸硅硌磙秆稿竿笱筻箍管篙篝簋糕纲绀给绠绲缑缟缸罐罟罡羔羹耕耿聒肛肝股肱胍胱胳膈膏臌舸艮苟苷茛莞菇菰葛藁虢虼蚣蛄蛊蜾蝈衮袼裹褂觀观规觏觚觥诂诖诟诡该诰谷贡购贯贵赅赓赣赶跟跪躬轨轱辊辜过逛過遘郜郭酐酤钙钢钩钴铬锅锆锢镉镐闺阁陔隔雇革鞲顾馆馘骨骼高鬲鬼鲑鲠鲧鲴鳏鳜鸪鸹鸽鹄鹘鹳鼓龚龟"),
("h", "丌乎互亥亨伙会何侯候冱凰函划劐劾化卉华厚号合后含吼呵呼和咳咴哄哈哕哗哼唤唬唿喉喊喙喝嗥嗨嗬嘿嚆嚎嚯回囫圜坏堠壑壕壶夥夯奂好婚孩宏宦害寒寰岵幌幻弘弧彗很徊後徨徽忽怀怙恍恒恚恢恨悍悔患惑惚惠惶慌慧憨憾或户戽扈护挥捍换換撖撼擐攉斛旱昊昏晃晖晗晦曷會杭核桁桓桦槐槲横欢毁毫氦汇汉汗沆沪河泓洄洪洹活浍浑浒浣浩海涣涵涸淮混湖湟溷滑滹漶潢濠瀚灏火灰烀烘烩焊焓焕煌煳狐狠猢猴猾獾环珩珲琥瑚璜環瓠画畫痕痪瘊癀皇皓盍盒砉磺祜祸禾秽笏篁篌簧糇糊红纥绗绘缋缓缳罕翮翰耗耠肓胡胲航花茴荒荟荤荭荷获菏菡萑葫蒿蕙蕻薅薨藿蘅虍虎虹虺蚝蚵蚶蛔蛤蝗蝴蟥蟪蠖衡褐觳訇讥讧讳诃诙话诨诲谎豁豢豪貉货贺贿赫踝轰轷辉还逅逭遑邗邯郇郝酣醐醢钬铧铪锪锾镬闳阂阍阖隍隳霍韩頷顸颃颌颔颢馄骅骇骸骺鬟魂鲎鲩鳇鸿鹕鹤鹱麾黄黉黑鼾"),
("j", "举久九乩井亟交京仅今介件价伎伽佳佶佼侥俊俭俱倔借倦倨假偈健僦僬僭僵儆兢具兼冀冂军决净减几击刭剂剑剞剧剪剿劂劇加劫劲匠卩即卷卺厥厩及句叫叽吉君咀咎咔咖咭哜唧啾喈嗟嘉噍噘噤嚼囝圾均坚基堇境墼夹奖奸妓妗姐姜姣姬娇娟婕婧嫁嫉孑孓季家寂寄将尖就尽局居届屐屦岌岬峤峻崛嵇嵴巨己巾廑建弪彐径徼忌急恝悸惊惧憬戋戒戛戟戢截戬扃技抉拒拘拣拮挢挤捃捐捡据捷掎掘接掬揪揭搅搛撃撅擊攫救教敫敬斤旌既旧晋景晶暨机杰极枧架枷柩柬桀桊桔桕桨桷检棘椐椒楗楫榉榘槿橘橛檢歼殛毽江汲沮泾洁洎洚津浃浆浇济浚浸涓涧渐湔湫溅激灸炅炬炯烬焦煎爝爵牮犄犋犍犟狙狡狷獍獗玑玖珈珏琚瑾甲界畸畿疆疖疚疥疽疾痂痉瘕瘠皆皎皲监眷睑睛睫矍矜矩矫矶硷碣碱礁礓祭禁积秸稷稼稽究窖窘窭竞竟竣竭笄笈笕笳笺筋简箕箭籍粳精糨紧経纠级纪经结绛绝绞绢继绩缄缉缙缣缰缴羁羯翦耩聚肌肩肼胛胫胶脊脚腈腱腳臼舅舊舰艰艽节芥芨芰苣苴茄茎茧茭茳荆荐荚荠荩莒菁菅菊菌葭蒋蒹蒺蓟蕉蕨蕺藉虮蚧蛟蛱蠲街衿袈裥裾襟见觉觊觐角觖解記謇警计讦记讲讵诀诘诫谏谨谫谲豇贱贾赆赍赳趄趼跏距跤践跻跽踞踺踽蹇蹶轿较辑近进迥迦迳迹遽郊郏郡鄄酒酱酵醮醵金鉴鏡钅钜钧钾铗铰锏锔锦锩键锯镌镓镜镢间阄阱阶际降隽集雎霁靓靖静靳鞠鞫鞯韭颈颉颊飓饥饯饺馑駒驹驾骄骏骥骱髻鬏鲒鲚鲛鲣鲫鲸鸠鸡鹃鹣鹪鹫麂麇齑龃"),
("k", "亏亢伉佧侃侉侩倥傀克况凯刊刳刻剀勘匡匮卡口叩可吭哐哙哭啃喀喟喹喾嗑困圹坎坑块坤坷垦垮垲堀堪壳夔夸夼奎孔客宽寇尻岢岿崆库康廓开快忾恐恪恳恺悃悝愦愧慨慷戡扛扣扩抗抠括拷挎捆控揆揩旷昆暌枯柯栲框棵楷槛款氪渴溃溘炕烤犒狂狯珂琨疴盔看眍眶睽瞌瞰矿砍磕科稞空窟窠窥筐筘筷箜篑糠纩绔缂考聩肯胩胯脍芤苛苦莰葵蒈蒉蒯蔻蛞蝌蝰裉裤诓诳课贶跨跬轲逵邝郐酷醌钪钶铐铠铿锎锞锟锴開闶阃阔阚靠颏颗馈馗骒骷髁髋髡魁鲲龛"),
("l", "两临丽乐乱了亮仂仑令伦伶佬例侣俐俚俩俪倮偻傈僚儡六兰冷冽凉凌凛列刘利剌力劣励劳勒卢卤卵历厉厘另叻吏吕吝呖呤咙咧哩唠唳啉啦啷喇喱喽嘞嘹噜囵囹坜垃垄垅垆垒埒塄墚奁姥娄娈娌婪嫘嫠孪寥寮尥屡履岚岭峦崂崃嵝嶙帘庐廉廊廖廪录律徕怜恋愣懒懔戮戾抡拉拎拢拦挛捋捞捩掠掳揽搂摞撂撩撸擂敛斓料旅旒旯晾朗李来林枥柃柳栊栌栎栏栗栳栾梁梨棂棱椋椤楝楞楼榄榈榔榴橹檑檩歴殓氇氯沥沦泐泠泪泷泸泺洌洛流浏浪涝涞涟淋渌溜溧滤滥滦漉漏漓漤漯潋潞潦澜澧濂濑灵炉炼烂烈烙熘燎牢犁狸狼猁猎猡獠率玲珑珞琅理琉琏琳璃璐瓴留略疗疠疬痢痨瘌瘘瘤瘰癃癞睐瞵砬砺砻砾硫碌磊磷礼禄离稂稆窿立笠笼箩篓篥篮篱簏籁类粒粝粮粱粼累纶练络绫绺绿缆缕缡缧缭罗罱罹羚羸翎老耒耢耧聆聊聋联肋胧胪脔脶脸腊膂膦臁舻良芦苈苓茏荔荦莅莉莨莱莲菱萝落蒌蒗蓝蓠蓼蔹蔺蕾藜虏虑蛉蛎蜊蜡蝼螂螺蠃蠊蠡裂裢裣裸褛褴覽览詈论诔谅谰赁赂赉赖趔跞路踉躏躐輪轮轳轹辂辆辘辚辣辽连逦逯逻遛遴邋邻郎郦鄰酃酪酹醪醴里量銮錄鎏钌铃铑铝铹铼链锂锊锍锒锣镂镏镙镣镥镧镭镰闾阆阑陆陇陋陵隆隣隶雒雳零雷霖露颅领馏驴骆骊骝骡髅鬣魉鲁鲈鲡鲢鲤鲮鳓鳞鳢鸬鸾鹂鹨鹩鹭鹿麓麟黎黧龄龙"),
("m", "么乜买亩仫们侔免冒冕冖冥劢勉勐募卖卯名吗命咩咪哞唛喵嘛嘧坶埋墁墓墨妈妙妹姆娩媒媚嫫嬷孟宀宓密寐寞岷峁嵋帽幂幔幕庙弥弭忙悯愍慕慢懋懑懵扪抹抿拇描摩摸摹敉敏旄明昧昴暝暮曼朦木末杩杪枚某梅梦棉楣模檬殁母每毛毪民氓汨沐沒沔没沫泌泖泯浼淼渑渺湄湎溟满漠漫漭灭焖煤熳牟牡牦牧犸猕猛猫猸玛玫珉瑁甍瘼皿盟目盲眄眇眉眠眯眸睦瞀瞄瞑瞒瞢矛码硭磨礞祢秒秘秣穆篾米糜糸縻绵缅缈缗缦缪美耄耱脉脒腼膜艋艨芈芒苗苜苠茂茅茆茉茗茫荬莓莫莽萌蒙蓦蔑蔓藐蘑蘼虻蚂蛑蛮蜜蜢蝥螟螨蟆蟊蟒蠓蠛袂袤觅谋谜谟谧谩谬貊貌貘贸迈迷邈邙酩酶醚鍪钔钼铆铭锚锰镁镅镆镘门闵闷闽陌霉霾靡面鞔颟馍馒马骂髦魅魔鳗鳘鸣鹋鹛麋麦麻麽默黾"),
("n", "乃伲佞你佴侬倪傩內内农凝努匿南呐呢呶咛哝哪啮喃喏喔嗫嗯噢囊囔囡坭垴埝奈女奴奶妞妮娘娜嫩嬲孥孬孽宁尼尿年廿弄弩念忸怒怩恁恧恼您懦扭拈拟拧拿挠挪捏捺捻搦撵攮旎昵暖曩柠柰楠氖泞泥浓涅淖溺牛狃狞猊猱瑙甯男疒疟睨硇碾糯纳纽耐耨聂聍肭胬能脑脓脲腩腻臬艿茑萘蔫蘖虐蛲蝻衄衲袅讷诺赧蹑辇逆那酿钕钠钮铌铙锘镊镍镎闹陧难霓颞馁馕驽鲇鲵鲶鸟黏鼐"),
("o", "偶呕哦怄欧殴沤瓯耦藕讴趴鸥"),
("p", "丕丿乒乓仆仳佩俜俳偏僻凭判刨剖剽劈匍匏匹叛叵呸咆品哌啤啪喷嘌嘭噗噼圃圮坡坪坯埤培堋姘娉婆媲嫔嫖屁屏帔帕平庀庖庞彭彷徘怕怦扑批抛抨披拍拚拼捧掊排撇擗攀攴攵旁旆普曝朋朴杷枇枰棚榀殍毗氆氕沛泊泡泮泼派浦淠湃湓溥滂漂潘澎濮瀑炮烹爬爿片牌牝犏狍珀琵琶璞瓢瓶甓畔疋疱疲痞癖皤皮盆盘盼睥瞟瞥砒砰破硼碰磐票笸筢篇篷粕纰缥罴翩耪聘胖胚胼脬脯脾膨苤苹莆菩萍葡葩蒎蒲蓬蚍蜱螃螵蟛蟠袍袢裒裴襻譬评谝谱貔贫赔跑蹁蹒蹼辔辟迫逄邳郫鄱配醅钋钷铍铺锫镤镨陂陪陴霈霹颇频颦飘骈骗魄鲆鹏鼙"),
("q", "七且丘丬乔乞乾亓亲仟企佥侨侵俅俏俟倩倾全其凄凵切券前劁劝劬勤区千却卿去取吣启呛嗪嘁噙器囚圈圊圻堑墙奇契妻妾娶嫱寝屈屺岂岍岐岖峭崎嵌巧巯庆弃强怯恰悄悛悫悭情惬愀愆慊憔憩戕戗戚扦抢拳挈掐掮揿搴撬擎擒敲旗晴曲朐期权杞枪柒栖桤桥棋椠楸榷槭樯樵橇檎檠欠欹欺歉歧氍气氢氰求汔汽沁沏泅泉泣洽浅淇清渠溱漆潜炔炝牵犬犭犰球琦琪琴琼璩畎畦痊瘸癯瞧瞿砌硗确碛確磬磲祁祈祛祺禽秋秦穷穹窃窍筇筌签箐箝箧糗綦綮绮绻缱缲缺罄羌羟群翘耆肷脐腔芊芑芡芩芪芹苘茕茜荃荞萁萋葜葺蔷蕖蕲蘧虔虬蚯蚺蛆蛐蛩蛴蜞蜣蜷蜻蝤螓蠼衢衾袷裘裙褰襁觑請謦讫诎诠诮请谦谯谴赇起趋趣跄跫跷蹊躯轻辁迁迄逑逡遒遣邛邱郄酋醛銎钎钤钦钱钳铅铨锓锖锲锵锹镪阒阕阙阡雀青鞒鞘顷颀颧驱骐骑骞髂鬈鲭鳅鳍鸲鹊麒麴黔黢黥鼽齐龋"),
("r", "乳人亻仁仍仞仨任偌儒入冉冗刃嚅嚷壤壬如妊娆孺容嵘弱忍惹戎扔扰挲揉攘日朊枘染柔桡榕汝洳润溶溽濡热然熔燃狨瑞瓤睿禳稔穰箬糅繞纫绒绕缛肉肜芮苒若茸茹荏荛荣葚蓉蓐蕊蕤薷蚋蝾融蠕衽褥襦認认让蹂轫软辱铷锐闰阮鞣韧颥饪饶髯"),
("s", "三上世丝丧书事什仕他伞伤伸似佘使侍俗倏傻僧僳兕兽凇删刷刹剡剩劭势勺匙十卅升厍厦厮厶叁双叔受叟史司吮呻咝哂哨唆唢售唰唼商啥啬善嗄嗉嗍嗓嗖嗜嗣嗦嗽嗾嘶噬噻四圣垧埏埘埽塑塞塾墅墒士声夙失奢她妁始姒姗姝娑娠婶嫂嬗孀孙孰它守宋实审室宿寺寿射少尚尸屎属山岁崧嵊嵩巳市帅师庶式弑彡忪怂思恃恕悚愫慎慑戍所扇手扌扫抒拭拴拾捎损授搔搜搠搡摄摅摔撒撕擅擞收散数斯施时是時晌晒暑曙朔术杀杉束松枢柿树栓桑桫梢梭梳森椹榫槊歃歙死殇殊殳毵毹氏水氵汕汜沈沙沭泗洒涉涑涩涮淑淞深渖渗湿溯溲滠漱潲潸澌澍濉炻烁烧煞煽熟熵燧爽牲狩狮狲狻猞珊琐瑟甚生甥甩申畲疏疝痧瘙瘦盛省眚眭睃睡睢瞍瞬矢矧石砂砷硕碎磉示礻社祀神祟私秫稍税稣穑穗竖竦笋笙笥筛筮筲算簌粟糁素索纟纱纾绅绍绥绱绳绶缌缩缫缮署羧耍耜耸肃肆肾胂胜脎腧腮膳膻臊舌舍舐舒舜舢艄艏艘色芍芟苏苕苫荪荽莎莘莳菘菽萨蒜蒴蓍蓑蔌蔬薮薯虱虽蚀蛇蛳蛸蜀蜃螋螫蟀蟮衫衰裟裳视觞觫設誓讪讼设识诉试诗诜说诵谁谂谇谡谥豕贳赊赎赏赛赡赦趿跚身轼输述送适逝速遂適邃邵鄯酥酸酾释钐铄铈铊铩铯锁锶锼闩闪陕隋随隧隼霎霜韶順顺颂颡飒飕食飧饣饰饲馊馓首驶驷骚骟髓鲥鲨鲺鳃鳋鳝鸶麝黍鼠"),
("t", "乇亠亭仝体佗佟佻倘倜停偷傥僮兔凸剃剔厅台叹同吐吞听唐唾啕啼嗵嚏团图圖土坍坛坦坨堂堍塌塔塘填天太头套妥婷屉屠屯帑帖庭庹廷彖彤徒忐忑忒忝态恬恸悌惕慝戻托投抟抬拓拖挑挞挺捅掏探推掭提搪摊昙暾替条柁柝桃桐桶梃條梯棠椭榻樘橐檀殄毯氽汀汤汰沱沲泰洮涂涕涛淌淘添湍溏溻滔滕滩潭潼炭炱烃烫焘煺特獭瑭甜田町畋疃疼痛痰瘫眺瞳砣砼碳祧秃突窕童笤筒箨粜糖统绦绨缇羰耥肽胎脱腆腾腿膛臀舔艇苔茼荑荼莛菟萄萜葶薹藤蜓蜕蜩螗螳袒裼褪覃誊讨谈谭豚贪贴趟跆跎跳踏踢蹄蹋躺迢退逃透途逖通遢邰郯酞酡酮酴醍醣钍钛钽铁铜铤铴铽锑锬镗闼阗陀陶霆韬頭颓题餮饕饨驮驼骰體髫鲐鲦鳎鸵鹈鼍鼗龆"),
("w", "万丸为乌五亡仵伍伟伪位佤侮倭偎兀兮刎剜务勿午卧卫危吴吸吻吾呜味哇唔唯喂嗡囗围圩圬坞夕外妄妩委威娃娓娲婉婺完宛寤尉尢尾屋崴嵬巍巫希帏帷幄庑弯往微忘忤怃悟惋惘惟慰戊我挖挝挽捂握文斡无旺晚晤望未杌枉桅梧武歪毋汐污汪汶沃沩洧洼浯涠涡渥温渭湾潍炜烷焐煨物牾猥猬王玟玩玮琬璺瓦瓮畏畹痦痿瘟皖硪碗稳窝紊網纨纬纹维绾网罔翁肟胃脘腕腽舞艉芄芜芴苇莴菀萎葳蓊蔚蕹薇蚊蛙蜈蜗蜿袜西诬误诿谓豌軎辋迕违逶邬鋈钨问闱闻阌阢隈隗雯雾韦韪顽骛魍魏鲔鹉鹜鼯龌"),
("x", "下丫习乡些享亵仙休侠信修偕像僖儇兄先兴写冼凶刑削勋勖勰匈匣协卸厢县叙吁向吓呷咸咻响哓哮唏啸喜喧嗅嘘嘻噱嚣囟型埙墟夏奚姓娴婿媳嫌嬉孝学宣宪宵寫寻小屑屣岘岫峋峡崤巡巷巽席幸序庠庥廨弦形徇徐徙循心忄忻性恂恤息悉悬悻惜想惺懈戌戏挟掀揎携撷擤效斜新旋旬旭昔昕星显晓晰暄暇暹曛曦朽杏析枭枵柙校栩械楔楦榍榭樨橡檄欣欷歆歇殉氙汛汹泄泫泶泻洗洫洵浔浠消涎淅淆渫渲湘溆溪溴漩潇瀣炫烯煊煦熄熊熏熙熹燮燹牺犀狎狭猃猩献獬獯玄现玺瑕璇痃痫癣皙盱相眩瞎矽硎硒硖硝碹祆祥禊禧秀稀穴穸笑筅筱箫箱籼粞糈系絮線纤线绁细绚绡绣绪续缃缬罅羞羡羲翔翕肖胁胥胸腥腺膝舄舷舾芎芗芯苋荀荇荥荨莶菥萧萱葙葸蓄蓰蓿蕈薛薤薪薰藓虚虾蚬蜥蝎螅蟋蟓蟹血衅行衔袖袭襄觋训讯许询详诩谐谑谖谢象貅贤跣跹踅躞轩辖辛迅选逊逍遐選邂邢邪郗酗酰醑醒醯醺鑫铉铣销锈锌锡锨镟镶闲阋陉限险陷隙隰雄雪需霄霞霰靴鞋项须顼飨饧饩饷馅馐香馨驯骁骧髹魈鲜鲞鲟鳕鸺鹇黠鼷"),
("y", "一与业严义乙也予于云亚亦亿以仪仰伊优伛伢佑余佚佣佯佾侑依俑俞俣俨倚偃允元兖养冤冶刈刖劓勇匀医卣印压厌原厣又友右叶吆吟吲呀呓员呦咏咦咬咽咿哑哟唁唷喁喑喻嘤噎噫因园囿圄圆圉圯垠垣垭垸域埸堙堰塬墉壅壹夜夤夭央夷奄奕妍妖妤妪姚姨姻娅娱婴媛媵嫣嬴孕宇宜宥宴寅寓尤尧尹屹屿岈岩岳峄峪崖崦崾嵛嶷已幺幼幽应庸庾廴延异弈弋引彝彦影役徉御徭忆忧怏怡怨怿恙恹恽恿悒悠悦愈愉意愚愠愿慵懿扬抑押拥挹掖掩掾揄揖揠援揶摇撄攸於旖昀易映昱晏晔晕曜曰曳月有杨杳柚样桠椅椰楹榆樱樾橼檐欤欲殃殒殪殷毅毓氤氧氩氲永沂沅油沿泱泳洇洋浴涌涯液淤淫淹渊渔渝游湮源溢滟滢演漪漾潆瀛瀹炀炎烊烟烨焉焰焱煜熠熨燕燠爰爷爻牖牙犹狁狱狳狺猗猷猿玉玥珧琊琰瑗瑛瑜瑶璎用甬由疑疡疣疫痈痍痒痖瘀瘐瘗瘾瘿癔盂盈益盐眙眢眼睚矣砑研砚硬禹禺秧移窈窑窨窬窳竽筠筵箢粤繇纡约纭绎缘缢缨罂罨羊羽羿翊翌翳翼耀耘耶聿肀肄育肴胤胭胰腋腌腰腴膺臃臆臾舀舁舆與舣艳艺芋芫芸芽苑苡英茔茚茵荧荫药莜莠莸莹莺菸萤营萦萸蓣蓥蕴薏虞蚁蚓蚜蚰蚴蛘蛹蜒蜮蜴蝇蝓蝣螈衍衙衣衤袁裔裕要觎言誉語讠议讶译诒诣语诱谀谊谒谕谚谣谳豫贻赝赢越跃踊轧轶轺辕迂迎运迓远迤逸逾遇遗遥邀邑邕邮邺郁郓郢郧郾鄞鄢酉酏酝酽釉野钇钥钰钺铀铕铘铟铱银镒镛镱闫阅阈阉阎阏阳阴院陨隅隐雁雅雍雨雩霪靥鞅韫音韵頁預页预颍颐颖颜餍饔饫饮饴馀驭驿验鬻魇鱼鱿鳐鳙鸢鸦鸭鸯鸳鹆鹞鹦鹬鹰黝黟鼋鼬鼹龈龉龠"),
("z", "丈专中丶主之乍争仄仉仔仗仲众伫住佐作侄侏侦俎倬债值做偬兆兹再冢准凿则制助匝卒卓占卮只召吒吱周咂咋咒咤咨咫咱哉哲哳唑唣啁啄啧啭喳嘬嘱嘴噪在圳址坐坠埴增壮夂奏奘妆妯姊姿嫜子字孜孳宅宗宙宰寨尊展峙峥崭崽嵫嶂州左帐帙帚帜帧帻幛庄座张彘彰征徵志忠忮怍怎怔总恣惴憎战戦戰扎执找抓折択拄拙招择拯拶拽指挚挣振捉掌掷揍揸搌摘摭摺撙撞撰擢攒攥支政整斋斟斩斫旃族旨早昃昝昨昭昼智暂暫最朕札朱杂杖杼枕枝枣枳柘柞柱栀栅栈栉株栽桌桎桢桩梓棕棹植椎楂楱榛榨槠樟樽橥止正殖毡汁治沼沾注泽洙洲浈浊浙浞涨涿淄渍渚渣湛滋滓滞漳潴澡濯灶灼灾炙炷炸烛照煮燥爪状狰猪獐珍珠琢璋瓒甄甑甾畛疰疹痄症痔痣瘃瘴瘵皂皱盅盏直真眦眨着睁瞩瞻知砖砟砦砧砸碡磔祉祖祗祚祝祯禚种租秩秭稚稹窀窄窒站章竹竺笊笫笮筑筝箦箴箸篆簪籀籽粘粢粥粽糌糟紫絷纂纣纵纸组织终绉综绽缀缁缒缜缯缵罩罪置罾翥者耔职肇肘肢肫肿胀胄胗胙胝脂脏腙膣臧自至致臻舟舯舳舴芝芷苎茁茱荮菹著葬蒸蓁蔗蕞藻蘸蚤蚱蛀蛛蛭蛰蜇蜘螽蟑衷装褶觜觯註訾詹证诅诈诊诌诏诛诤诸诹诼谆谘谪谮谵豸贞责账质贮贼贽赀赃资赈赘赚赜赞赠赭走赵趑趱足趾跖踪踬踯踵躁躅躜転轉转轴轵轸载轾辄辎辗辙这迮追逐造遭遮遵邹邾郅郑鄣鄹酌酎酢酯醉重錾针钊钟钲钻铡铢铮铸锃锗锥锱锺镇镞镯长闸阵阻阼陟陣陬障隹雉震颛馔驵驺驻骓骘骤髭鬃鲰鲻鳟鸩鸷鹧麈黹齄龇"),
    ];

/// (id, 中文名, 分组名, doc, 徽标, 是否文字/示例)
pub const STATIC_CINE_EFFECTS: &[(&str, &str, &str, &str, &str, bool)] = &[
    ("cine.sill", "窗格流光", "光影与空气", "窗棂的影子随时间平移。适合午后、列车经过。", "fx", false), ("cine.rain", "雨窗散景", "光影与空气", "玻璃上的水迹与远处失焦灯光分层滑落。", "fx", false), ("cine.dust", "逆光浮游", "光影与空气", "三层景深将细尘和光斑托起来，适合安静的停顿。", "fx", false),
    ("cine.water", "水面倒映", "光影与空气", "倒映下方图层，碎波向外推进；移动中心改变水线。", "fx", false), ("cine.ashes", "灰烬逆流", "光影与空气", "由暗到亮的碎屑反向升起，像倒放的时间。", "fx", false), ("cine.plume", "绯羽折光", "光影与空气", "棱晶划过暗场，拖动中心或缩放以改变特写位置。", "fx", false),
    ("cine.slit", "视线特写", "分镜与瞬间", "上下遮片合拢，中央窄带放大，最后放回原景。", "fx", false), ("cine.duel", "双面对切", "分镜与瞬间", "斜向分割左右两人，带轻微反向推近。", "fx", false), ("cine.after", "逆向残影", "分镜与瞬间", "压出四道渐淡的拖影，作用对象也可以只选一个角色。", "fx", false),
    ("cine.fracture", "镜面碎裂", "分镜与瞬间", "从一点裂开，碎片错位折射下方画面。", "fx", false), ("cine.rush", "掠影甩镜", "分镜与瞬间", "水平拖曳下方画面，配合短促的换景。", "fx", false), ("cine.pulse", "双环共振", "分镜与瞬间", "错速旋转的刻度环，带两次能量起伏。", "fx", false),
    ("cine.negative", "反相顿挫", "分镜与瞬间", "一次短促的负片高光，接偏色残像；强度可调到零。", "fx", false), ("cine.spacing", "字距呼吸", "文字演出", "慢慢拉开字距，适合一句没说完的话。", "T", true), ("cine.stamp", "重音落字", "文字演出", "逐个敲入，最后一个字多停一拍。", "T", true),
    ("cine.vertical", "竖排旁白", "文字演出", "从右至左的竖排题签，输入 ^ 手动换列。", "T", true), ("cine.scatter", "墨字散去", "文字演出", "字从右端逐一散成微光，适合消失的留言。", "T", true), ("cine.counter", "翻牌读数", "文字演出", "时间、编号或骰点从乱序逐位锁定，非数字原样保留。", "T", true),
    ("cine.signal", "双声错字", "文字演出", "两层字短暂分离再重合，像隔着玻璃的声音。", "T", true), ("cine.gblur", "高斯模糊", "AE 常用特效", "AE Gaussian Blur：可调半径与水平/垂直方向模糊，做景深虚化与柔和过渡。", "fx", false), ("cine.dropshadow", "投影", "AE 常用特效", "AE Drop Shadow：给立绘、气泡或文字添加方向性投影与柔化边缘。", "fx", false),
    ("cine.aeglow", "辉光 · Glow", "AE 常用特效", "AE Glow：提取高光溢出并叠加柔和发光，适合高光、魔法与回忆氛围。", "fx", false), ("cine.chroma", "RGB 色差", "AE 常用特效", "AE Shift Channels / 色散分离：支持横向或径向红青分离，增强冲击感与故障感。", "fx", false), ("cine.vignette", "暗角", "AE 常用特效", "AE CC Vignette：收拢画面视线，支持自定义圆度、半径、羽化与色调。", "fx", false),
    ("cine.levels", "色阶 · Levels", "AE 常用特效", "AE Levels：精确调整黑场、白场与中间调伽马，快速拉通画面明暗层次。", "fx", false), ("cine.tint", "双色调 · Tint", "AE 常用特效", "AE Tint：把暗部与亮部映射到两种颜色，一键制作回忆、警示或黑白效果。", "fx", false), ("cine.mosaic", "马赛克", "AE 常用特效", "AE Mosaic：把画面划分成清晰像素块，适合打码、复古或转场。", "fx", false),
    ("cine.linearwipe", "线性擦除", "AE 常用特效", "AE Linear Wipe：按任意角度擦除显示或隐藏画面，带可调羽化边缘。", "fx", false), ("cine.radialwipe", "径向擦除", "AE 常用特效", "AE Radial Wipe：顺时针或逆时针扇形揭幕/遮蔽，适合时钟与技能特效。", "fx", false), ("cine.turbulence", "湍流置换", "AE 常用特效", "AE Turbulent Displace：基于确定性波纹的有机扭曲，适合回忆波动、梦境与灵异。", "fx", false),
    ("cine.ramp", "渐变叠加", "AE 常用特效", "AE Gradient Ramp：线性或径向双色渐变，支持滤色/叠加/柔光/正片叠底。", "fx", false), ("cine.eyelid", "睁眼闭眼", "动态镜头", "仅场景 · 默认从闭眼到睁眼。在时间轴调节睁眼程度，可做眨眼和苏醒。", "fx", false), ("cine.distort", "镜头畸变", "动态镜头", "正数鼓起，负数凹陷。可将扭曲中心移到角色脸侧。", "fx", false),
    ("cine.radial", "旋转径向模糊", "动态镜头", "围绕指定中心旋转拖影，适合眩晕与失衡。", "fx", false), ("cine.directional", "运动模糊", "动态镜头", "拖动方向盘控制速度拖尾，适合横移、滑落。", "fx", false), ("cine.zoomtrail", "焦点缩放模糊", "动态镜头", "围绕自定的消失点向内收缩或向外爆发。", "fx", false),
    ("cine.impact", "视觉冲击", "动态镜头", "色散、冲刺拖影与噪点同时爆发再收束。", "fx", false), ("cine.tremor", "衰减震动", "动态镜头", "设置振幅、频率、轴向和余震；片段长度决定持续时间。", "fx", false), ("cine.streaks", "漫画速度线", "动态镜头", "放射或单向双层线束。设置消失点和中心留白，或限定为椭圆或矩形区域。", "fx", false),
    ("cine.grade", "基础调色", "调色与材质", "曝光按倍率调整；亮度可改变黑位。颜色预设可与手动参数叠加。", "fx", false), ("cine.lut", "色表调色 · LUT", "调色与材质", "选择 18 款内置色表，或导入自己的三维色表；色表随模板保存。", "fx", false), ("cine.sharpen", "锐化与柔化", "调色与材质", "正值加深局部细节，负值柔化线条。", "fx", false),
    ("cine.grain", "感光颗粒", "调色与材质", "按帧变化的独立胶片颗粒。", "fx", false), ("cine.vhs", "录像带干扰", "调色与材质", "磁带跟踪抖动与彩边错位。", "fx", false), ("cine.crt", "显像管屏幕", "调色与材质", "弯曲的屏幕、扫描线与滚动噪点。", "fx", false),
    ("cine.halftone", "半色调网点", "调色与材质", "按明暗生成印刷网点。", "fx", false), ("cine.dither", "有序抖色", "调色与材质", "用有限的色阶重排亮度，适合旧电子屏幕。", "fx", false), ("cine.outline", "线稿描边", "调色与材质", "提取边缘，淡入白纸与黑色线条。", "fx", false),
    ("cine.shafts", "动态光束", "光线与流体", "平行光、点光源或聚光灯。方向盘的指向就是光束方向；拖动取景图放置光源。", "fx", false), ("cine.leak", "胶片漏光", "光线与流体", "从画面边缘渗入一缕暖光，方向可调。", "fx", false), ("cine.flare", "镜头光斑", "光线与流体", "定位耀斑光源，联动横向光带与反射鬼影。", "fx", false),
    ("cine.heat", "热浪折射", "光线与流体", "用动态折射模仿远处热空气。", "fx", false), ("cine.ripple", "水波涟漪", "光线与流体", "以波源为中心向外扩散，负流速让水纹收拢。", "fx", false), ("cine.fog", "流动薄雾", "光线与流体", "随风缓慢漂移的雾团，速度为零即静止。", "fx", false),
    ("cine.ink", "泼墨", "光线与流体", "程序绘制墨迹，支持集中墨点、全屏爆裂和横向扫溅。", "fx", false), ("cine.vapor", "烟雾叠层", "光线与流体", "分侧铺设烟团，调节明暗和漂移。", "fx", false), ("cine.glitch", "故障撕裂 · Glitch", "AE 常用特效", "GPU 着色器：水平块撕裂、RGB 色道错位、扫描条带与随机闪帧，适合克苏鲁掉 SAN、赛博与信号中断。", "fx", false),
    ("cine.swirl", "漩涡扭曲 · Swirl", "动态镜头", "GPU 着色器：围绕指定中心平滑旋转扭曲空间，适合催眠、幻境、空间传送与精神崩溃。", "fx", false), ("cine.kaleido", "万花筒 · Kaleido", "动态镜头", "GPU 着色器：极坐标 N 瓣镜像对称与旋转流速，适合梦境、咒术阵与万花筒转折。", "fx", false), ("cine.tiltshift", "移轴微缩 · Tilt-Shift", "动态镜头", "GPU 着色器：沿自定义焦带虚化前后景并轻提饱和度，让全景地图与建筑镜头拥有微缩模型质感。", "fx", false),
    ("cine.halation", "胶片光晕 · Halation", "调色与材质", "GPU 着色器：真实提取胶片高光并向四周溢出暖红橙光晕，大幅提升画面电影质感。", "fx", false), ("cine.kuwahara", "油画笔触 · Kuwahara", "调色与材质", "GPU 着色器：四象限桑原非写实滤波器，保留清晰结构轮廓并柔化色块，适合回忆与绘本剧场。", "fx", false), ("cine.posterize", "漫画分色 · Posterize", "调色与材质", "GPU 着色器：平滑色调分离并可选叠加墨线描边，一键切换美漫/波普分镜风格。", "fx", false),
    ("cine.splittoning", "分离色调 · Split Tone", "调色与材质", "GPU 着色器：达芬奇式阴影/高光双色分离与平衡点调节，轻松建立高级电影色彩基调。", "fx", false), ("cine.nightvision", "夜视仪 · Night Vision", "调色与材质", "GPU 着色器：磷光夜视、动态雪花颗粒、扫描线与光学圆筒暗角，跑团侦查与潜入神器。", "fx", false), ("cine.thermal", "热成像 · Thermal", "调色与材质", "GPU 着色器：红外伪彩色热感应映射（铁红红外 / 极光光谱 / 黑白热感），适合科幻与搜查演出。", "fx", false),
    ("cine.prism", "棱镜色散 · Prism", "光线与流体", "GPU 着色器：六波段光谱径向折射色散，呈现梦幻彩虹边缘与觉醒张力。", "fx", false), ("cine.bloomgpu", "电影柔光 · GPU Bloom", "光线与流体", "GPU 着色器：多环高斯权重高光溢出泛光，比传统 2D 模糊更干净通透、可染暖/冷高光色。", "fx", false), ("cine.radialblur", "径向冲击模糊 · Radial Blur", "动态镜头", "GPU 着色器：从画面中心向外高速放射模糊（透明层防黑边），暴击、大招、疾驰与震惊瞬间神器。", "fx", false),
    ("cine.godrays", "体积神光 · God Rays", "光线与流体", "GPU 着色器：沿光源中心放射 14 步体积丁达尔光束（支持透明图层发光），适合觉醒、晨曦与神殿场景。", "fx", false), ("cine.rainglass", "雨滴玻璃 · Rain Glass", "动态镜头", "GPU 着色器：镜头玻璃上生成动态滑落雨滴、折射拖尾与轻微水汽雾化，雨夜窗口与侦探氛围神技。", "fx", false), ("cine.crosshatch", "钢笔素描 · Crosshatch", "调色与材质", "GPU 着色器：三向对角钢笔排线与墨线轮廓提取，一键把画面变成侦探手记/漫画草稿回忆分镜。", "fx", false),
    ("cine.oldfilm", "老电影划痕 · Old Film", "调色与材质", "GPU 着色器：复古放映机抖动、闪烁、竖向划痕、灰尘斑点与暖棕褪色暗角，适合历史档案与旧梦闪回。", "fx", false), ("cine.duotone", "双色映射 · Duotone", "调色与材质", "GPU 着色器：将明暗映射到阴影/高光双色阶，营造波普海报、闪回剪影与戏剧化章回视觉。", "fx", false), ("cine.anaglyph", "红青立体 · Anaglyph", "AE 常用特效", "GPU 着色器：电影级红青双色视差偏移重影（透明图层防黑边），惊悚、精神错乱与赛博演出利器。", "fx", false),
    ("cine.waterripple", "水波涟漪 · Water Ripple", "动态镜头", "GPU 着色器：围绕中心扩散的动态同心水波折射（带阻尼衰减），适合入梦、水下与回忆转场。", "fx", false), ("cine.hexmosaic", "六边形马赛克 · Hex Mosaic", "动态镜头", "GPU 着色器：轴向六边形蜂巢采样与可选格线勾勒，适合结界、科幻屏蔽与风格化遮罩。", "fx", false), ("cine.lightleak", "电影漏光 · Light Leak", "光线与流体", "GPU 着色器：柔和斜向琥珀/洋红胶片漏光扫过画框边缘，提升开场蒙太奇与怀旧回忆氛围。", "fx", false),
    ("cine.inkwash", "水墨宣纸 · Ink Wash", "调色与材质", "GPU 着色器：水墨阶调晕染、宣纸纤维肌理与墨线勾边，适合古风、东方怪谈与残卷闪回。", "fx", false), ("cine.caustics", "水下焦散 · Caustics", "光线与流体", "GPU 着色器：双层波前干涉焦散光斑与轻微水波折射，适合深海、水族馆、拉莱耶与梦境水景。", "fx", false), ("cine.orton", "梦幻柔焦 · Orton Glow", "光线与流体", "GPU 着色器：摄影级 Orton 叠光柔焦（多环虚化 × 柔对比筛光），营造告白、晨曦与神迹氛围。", "fx", false),
    ("cine.frosted", "毛玻璃雾化 · Frosted Glass", "动态镜头", "GPU 着色器：确定性随机抖动磨砂毛玻璃与轻凝水高光，适合门外窥视、悬疑遮挡与转场揭幕。", "fx", false), ("cine.chromawave", "幻觉波纹 · Chroma Wave", "AE 常用特效", "GPU 着色器：正弦波浪位移与 RGB 分相色散（透明图层防黑边），掉 SAN、催眠与精神波动神器。", "fx", false), ("cine.sketchbook", "彩铅绘本 · Sketchbook", "调色与材质", "GPU 着色器：柔化彩铅色块、暖纸纤维与双斜向排线勾边，适合日常手帐与温暖回忆章回。", "fx", false),
    ("cine.emboss", "浮雕压印 · Emboss", "调色与材质", "GPU 着色器：方向性凹凸石雕光影浮雕，适合遗迹铭文、蜡印徽章与古墓线索揭示。", "fx", false), ("cine.solarize", "暗房反转 · Solarize", "调色与材质", "GPU 着色器：曼雷式中途曝光（Sabattier）高光反转，适合梦魇、高热幻觉与超现实转场。", "fx", false), ("cine.retropal", "复古色板 · Retro Palette", "调色与材质", "GPU 着色器：像素块量化并映射到四色复古调色板（GameBoy 翠绿 / 琥珀终端 / 冰蓝电波 / 黑白胶版）。", "fx", false),
    ("cine.focuspulse", "呼吸聚焦 · Focus Pulse", "动态镜头", "GPU 着色器：周期性镜头呼吸微推拉、色差边缘与晕影聚焦，适合悬疑审讯与告白屏息瞬间。", "fx", false), ("cine.watercolor", "水彩湿画 · Watercolor", "调色与材质", "GPU 着色器：有机湿画颜料晕染、边缘积色与棉浆纸纹，适合治愈日常与梦境回忆插画。", "fx", false), ("cine.blueprint", "蓝图图纸 · Blueprint", "调色与材质", "GPU 着色器：普鲁士蓝氰版工程蓝图、坐标网格与白色 Sobel 轮廓线，适合侦探勘察与机关解析。", "fx", false),
    ("cine.neonedge", "霓虹描边 · Neon Edge", "AE 常用特效", "GPU 着色器：暗调背景上叠加双色发光霓虹轮廓线，赛博朋克、黑客潜入与异能觉醒利器。", "fx", false), ("cine.anamorphic", "宽银幕耀斑 · Anamorphic", "光线与流体", "GPU 着色器：科幻电影式水平变形宽银幕眩光拉丝，一键拉升灯光与金属高光质感。", "fx", false), ("cine.frostedge", "霜花凝镜 · Frost Edge", "光线与流体", "GPU 着色器：晶莹冰霜自画框边缘蔓延并带折射与冰晶星芒，适合严冬雪夜与冰封结界。", "fx", false),
    ("cine.infrared", "红外胶片 · Aerochrome", "调色与材质", "GPU 着色器：经典柯达红外假彩映射（绿意转为绯红、晴空化作幽暗），打造异界秘境色调。", "fx", false), ("cine.ledmatrix", "LED 点阵 · LED Matrix", "AE 常用特效", "GPU 着色器：圆形发光二极管广告牌点阵屏幕，适合都市巨幕、监控室与赛博演出。", "fx", false), ("cine.filmweave", "片门微抖 · Film Weave", "调色与材质", "GPU 着色器：复古电影放映机片门微抖、圆角画幅遮罩与暖色闪烁，适合历史档案回放。", "fx", false),
    ("cine.prismtunnel", "棱镜隧道 · Prism Tunnel", "动态镜头", "GPU 着色器：对数螺旋径向漩涡与三色光谱色散，适合时空穿越、失重坠落与掉 SAN 幻境。", "fx", false), ("cine.comicink", "日漫网点 · Manga Tone", "调色与材质", "GPU 着色器：双层 45° 斜向漫画网点与锐利墨线轮廓，一键呈现黑白日漫分镜张力。", "fx", false), ("color.hue", "色相", "调色与光效", "色相 · -180 至 180 °，可独立打点", "color", false),
    ("color.saturation", "饱和度", "调色与光效", "饱和度 · 0 至 400 %，可独立打点", "color", false), ("color.exposure", "曝光", "调色与光效", "曝光 · -4 至 4 EV，可独立打点", "color", false), ("color.blur", "模糊", "调色与光效", "模糊 · 0 至 80 px，可独立打点", "color", false),
    ("color.glow", "发光", "调色与光效", "发光 · 0 至 100 px，可独立打点", "color", false), ("fx.film", "老电影", "画面滤镜", "", "fx", false), ("fx.ca", "色差", "画面滤镜", "", "fx", false),
    ("fx.bloom", "柔光泛光", "画面滤镜", "", "fx", false), ("fx.blur", "柔焦模糊", "画面滤镜", "", "fx", false), ("fx.mono", "黑白", "画面滤镜", "", "fx", false),
    ("fx.invert", "反色", "画面滤镜", "", "fx", false), ("fx.pixel", "马赛克", "画面滤镜", "", "fx", false), ("fx.bars", "电影黑边", "画面滤镜", "", "fx", false),
    ("fx.speed", "速度线", "画面滤镜", "", "fx", false), ("fx.mask", "聚光蒙层", "画面滤镜", "", "fx", false), ("fx.godray", "光束", "画面滤镜", "", "fx", false),
    ("fx.bgblur", "背景虚化", "画面滤镜", "", "fx", false), ("fx.scan", "扫描线", "画面滤镜", "", "fx", false), ("fx.vignette", "暗角", "画面滤镜", "", "fx", false),
    ("fx.dim", "压暗", "画面滤镜", "", "fx", false), ("fx.grade", "色调", "画面滤镜", "", "fx", false), ("fx.flash", "闪白", "瞬时特效", "", "fx", false),
    ("fx.shake", "震屏", "瞬时特效", "", "fx", false), ("fx.glitch", "故障干扰", "瞬时特效", "", "fx", false), ("fx.shockwave", "冲击波", "瞬时特效", "", "fx", false),
    ("fx.lightning", "闪电", "瞬时特效", "", "fx", false), ("fx.zoomblur", "急推模糊", "瞬时特效", "", "fx", false), ("fx.heartbeat", "心跳", "瞬时特效", "", "fx", false),
    ("fx.slash", "斩击", "瞬时特效", "", "fx", false), ("fx.impact", "打击", "瞬时特效", "", "fx", false), ("fx.noise", "雪花闪", "瞬时特效", "", "fx", false),
    ("fx.rays", "集中线爆发", "瞬时特效", "", "fx", false), ("fx.rgb", "色彩抖动", "瞬时特效", "", "fx", false), ("fx.scanflash", "扫描闪", "瞬时特效", "", "fx", false),
    ("fx.shatter", "碎屏闪", "瞬时特效", "", "fx", false), ("fx.irisflash", "聚焦闪环", "瞬时特效", "", "fx", false), ("fx.inkburst", "墨迹迸溅", "瞬时特效", "", "fx", false),
    ("fx.critical_cross", "十字暴击", "瞬时特效", "", "fx", false), ("fx.heartbeat_red", "赤脉搏动", "瞬时特效", "", "fx", false), ("fx.rune_circle", "法阵闪现", "瞬时特效", "", "fx", false),
    ("fx.static_burst", "电雪花爆闪", "瞬时特效", "", "fx", false), ("fx.memory", "回忆", "氛围", "", "fx", false), ("fx.dream", "梦境", "氛围", "", "fx", false),
    ("fx.tense", "紧张", "氛围", "", "fx", false), ("fx.horror", "恐怖", "氛围", "", "fx", false), ("fx.retro", "复古胶片", "氛围", "", "fx", false),
    ("fx.cyber", "霓虹信号", "氛围", "", "fx", false), ("fx.sanloss", "掉SAN", "氛围", "", "fx", false), ("fx.crimson", "绯红战意", "氛围", "", "fx", false),
    ("fx.celestial", "圣洁微光", "氛围", "", "fx", false), ("fx.abyss", "深海寒渊", "氛围", "", "fx", false), ("fx.sunset", "落日余晖", "氛围", "", "fx", false),
    ("fx.moonlit", "月色清辉", "氛围", "", "fx", false), ("fx.toxic", "瘴气毒雾", "氛围", "", "fx", false), ("fx.nostalgia", "琥珀旧梦", "氛围", "", "fx", false),
    ("fx.cyberpunk", "赛博霓虹", "氛围", "", "fx", false), ("fx.winter", "凛冬寒霜", "氛围", "", "fx", false), ("fx.golden", "黄金时刻", "氛围", "", "fx", false),
    ("fx.horror_bw", "默片惊魂", "氛围", "", "fx", false), ("camera.push", "推近", "镜头", "", "fx", false), ("camera.zoomout", "拉远", "镜头", "", "fx", false),
    ("camera.quick", "急推特写", "镜头", "", "fx", false), ("camera.slow", "缓慢推近", "镜头", "", "fx", false), ("camera.pan", "平移", "镜头", "", "fx", false),
    ("camera.panby", "相对平移", "镜头", "", "fx", false), ("camera.drift", "缓慢横移", "镜头", "", "fx", false), ("camera.focus", "聚焦角色", "镜头", "", "fx", false),
    ("camera.rot", "镜头倾斜", "镜头", "", "fx", false), ("camera.shake", "镜头震动", "镜头", "", "fx", false), ("camera.handheld", "手持晃动", "镜头", "", "fx", false),
    ("camera.pulse", "呼吸缩放", "镜头", "", "fx", false), ("particle.rain_s", "小雨", "粒子天气", "", "fx", false), ("particle.rain_m", "中雨", "粒子天气", "", "fx", false),
    ("particle.rain_l", "暴雨", "粒子天气", "", "fx", false), ("particle.snow_s", "小雪", "粒子天气", "", "fx", false), ("particle.snow_m", "中雪", "粒子天气", "", "fx", false),
    ("particle.snow_l", "大雪", "粒子天气", "", "fx", false), ("particle.sakura", "樱花", "粒子天气", "", "fx", false), ("particle.petal", "花瓣", "粒子天气", "", "fx", false),
    ("particle.leaf", "落叶", "粒子天气", "", "fx", false), ("particle.firefly", "萤火虫", "粒子天气", "", "fx", false), ("particle.sparkle", "星光", "粒子天气", "", "fx", false),
    ("particle.magic", "魔法粒子", "粒子天气", "", "fx", false), ("particle.ember", "火星", "粒子天气", "", "fx", false), ("particle.ash", "灰烬", "粒子天气", "", "fx", false),
    ("particle.dust", "浮尘", "粒子天气", "", "fx", false), ("particle.smoke", "烟雾", "粒子天气", "", "fx", false), ("particle.bubble", "气泡", "粒子天气", "", "fx", false),
    ("particle.star", "星星", "粒子天气", "", "fx", false), ("particle.light", "光点", "粒子天气", "", "fx", false), ("particle.feather", "羽毛", "粒子天气", "", "fx", false),
    ("particle.blood", "绯红雨", "粒子天气", "", "fx", false), ("particle.snow_crystal", "冰晶雪花", "粒子天气", "", "fx", false), ("particle.matrix", "数据流", "粒子天气", "", "fx", false),
    ("particle.dandelion", "蒲公英", "粒子天气", "", "fx", false), ("particle.note", "音符", "粒子天气", "", "fx", false), ("particle.bat", "蝙蝠群", "粒子天气", "", "fx", false),
    ("particle.butterfly", "幽蝶", "粒子天气", "", "fx", false), ("particle.spores", "幽林孢子", "粒子天气", "", "fx", false), ("particle.confetti", "庆典纸屑", "粒子天气", "", "fx", false),
    ("particle.lantern", "天灯", "粒子天气", "", "fx", false), ("particle.rune", "奥术符文", "粒子天气", "", "fx", false), ("particle.thunder_spark", "雷电电弧", "粒子天气", "", "fx", false),
    ("particle.meteor", "流星雨", "粒子天气", "", "fx", false), ("particle.talisman", "黄符纸", "粒子天气", "", "fx", false), ("particle.gold_coin", "金币雨", "粒子天气", "", "fx", false),
    ("particle.glass_shard", "碎玻璃", "粒子天气", "", "fx", false), ("particle.ink_petal", "黑樱", "粒子天气", "", "fx", false), ("particle.maple", "红叶", "粒子天气", "", "fx", false),
    ("particle.snow_storm", "暴风雪", "粒子天气", "", "fx", false), ("curtain.close", "幕布合上", "幕布", "", "fx", false), ("curtain.open", "幕布打开", "幕布", "", "fx", false),
    ("curtain.closeopen", "合上再打开", "幕布", "", "fx", false), ("curtain.blink", "眨眼", "幕布", "", "fx", false), ("curtain.iris_close", "圆孔闭幕", "幕布", "", "fx", false),
    ("curtain.diamond_close", "菱形闭幕", "幕布", "", "fx", false), ("curtain.shutter_snap", "快门合拍", "幕布", "", "fx", false), ("curtain.velvet_drop", "剧场帷幕", "幕布", "", "fx", false),
    ("curtain.split_diag", "斜裂闭幕", "幕布", "", "fx", false), ("curtain.blinds_shut", "百叶闭合", "幕布", "", "fx", false), ("curtain.barn_door", "双扉推合", "幕布", "", "fx", false),
    ("curtain.heart_iris", "心形闭幕", "幕布", "", "fx", false), ("trans.dissolve", "叠化", "转场", "", "fx", false), ("trans.fadeblack", "黑场", "转场", "", "fx", false),
    ("trans.fadewhite", "白场", "转场", "", "fx", false), ("trans.wipe", "划像", "转场", "", "fx", false), ("trans.push", "推移", "转场", "", "fx", false),
    ("trans.slide", "滑动", "转场", "", "fx", false), ("trans.zoom", "缩放", "转场", "", "fx", false), ("trans.blinds", "百叶窗", "转场", "", "fx", false),
    ("trans.checker", "棋盘", "转场", "", "fx", false), ("trans.iris", "圆形", "转场", "", "fx", false), ("trans.clock", "时钟", "转场", "", "fx", false),
    ("trans.blocks", "随机方块", "转场", "", "fx", false), ("trans.noise", "溶解颗粒", "转场", "", "fx", false), ("trans.bands", "条纹", "转场", "", "fx", false),
    ("trans.rings", "波纹", "转场", "", "fx", false), ("trans.diamond", "菱形", "转场", "", "fx", false), ("trans.star", "星形", "转场", "", "fx", false),
    ("trans.inkwipe", "墨晕", "转场", "", "fx", false), ("trans.curtain_lr", "双扉对开", "转场", "", "fx", false), ("trans.hexgrid", "蜂巢矩阵", "转场", "", "fx", false),
    ("trans.pageflip", "书页翻卷", "转场", "", "fx", false), ("trans.spotlight", "聚光转场", "转场", "", "fx", false), ("trans.glitch", "故障", "转场", "", "fx", false),
    ("trans.flicker", "闪烁", "转场", "", "fx", false), ("trans.shake", "抖动", "转场", "", "fx", false), ("trans.pixel", "马赛克", "转场", "", "fx", false),
    ("trans.ripple", "水波", "转场", "", "fx", false), ("trans.blur", "模糊", "转场", "", "fx", false), ("trans.ca", "色差", "转场", "", "fx", false),
    ("trans.tear", "撕裂", "转场", "", "fx", false), ("trans.prism", "棱镜扫光", "转场", "", "fx", false), ("trans.burn", "胶片灼烧", "转场", "", "fx", false),
    ("trans.slashwipe", "剑气斩切", "转场", "", "fx", false), ("trans.swirlwipe", "漩涡卷切", "转场", "", "fx", false), ("trans.shatterwipe", "镜面碎裂", "转场", "", "fx", false),
    ("trans.glitchbars", "信号横切", "转场", "", "fx", false), ("act.jump", "跳动", "立绘演出", "", "fx", false), ("act.sway", "左右摇摆", "立绘演出", "", "fx", false),
    ("act.tremble", "颤抖", "立绘演出", "", "fx", false), ("act.hit", "受击", "立绘演出", "", "fx", false), ("act.nod", "点头", "立绘演出", "", "fx", false),
    ("act.tilt", "歪头", "立绘演出", "", "fx", false), ("act.lean", "前倾", "立绘演出", "", "fx", false), ("act.pop", "弹一下", "立绘演出", "", "fx", false),
    ("act.zoom", "急推强调", "立绘演出", "", "fx", false), ("act.flash", "立绘闪白", "立绘演出", "", "fx", false), ("act.emo", "情绪符号", "立绘演出", "", "fx", false),
    ("act.mirror", "镜像翻转", "立绘演出", "", "fx", false), ("act.breathe", "呼吸起伏", "立绘演出", "", "fx", false), ("act.shiver", "惊颤", "立绘演出", "", "fx", false),
    ("act.float", "悬浮漂移", "立绘演出", "", "fx", false), ("act.spin", "旋身一圈", "立绘演出", "", "fx", false), ("act.shake_head", "摇头", "立绘演出", "", "fx", false),
    ("act.bounce", "欢呼雀跃", "立绘演出", "", "fx", false), ("act.recoil", "惊退后仰", "立绘演出", "", "fx", false), ("act.bow", "鞠躬致意", "立绘演出", "", "fx", false),
    ("text.title", "标题", "文字", "", "fx", false), ("text.float", "浮动文字", "文字", "", "fx", false), ("layer.image", "图层图片", "自定义轨道", "", "fx", false),
    ("layer.audio", "图层声音", "自定义轨道", "", "fx", false), ("fx.bgm.fade", "背景音乐淡入淡出", "声音", "", "fx", false), ("fx.clear", "清除画面效果", "瞬时特效", "清掉画面上所有持续滤镜", "fx", false),
    ("camera.reset", "镜头复位", "镜头", "镜头回到初始位置和大小", "fx", false), ("particle.stop", "停止粒子", "粒子天气", "停止全部持续粒子", "fx", false), ("video.play", "播放视频", "视频", "整屏播放视频", "fx", false),
    ("video.bg", "背景视频", "视频", "把视频作为背景", "fx", false), ("video.insert", "画中画", "视频", "插入视频图层", "fx", false), ("video.stop", "停止视频", "视频", "停止视频播放", "fx", false),
    ("flow.at", "定时", "时间与流程", "给下一句指定开始时间和轨道", "fx", false), ("flow.perf_start", "开始演出段", "时间与流程", "开始一段定时演出", "fx", false), ("flow.perf_end", "结束演出段", "时间与流程", "结束当前演出段", "fx", false),
    ("flow.perf_stop", "停止演出段", "时间与流程", "提前停止演出段", "fx", false), ("weather.rain", "下雨", "天气与道具", "天气：下雨", "fx", false), ("weather.snow", "下雪", "天气与道具", "天气：下雪", "fx", false),
    ("weather.fog", "雾", "天气与道具", "天气：浓雾", "fx", false), ("weather.mist", "薄雾", "天气与道具", "天气：薄雾", "fx", false), ("weather.dust", "浮尘", "天气与道具", "天气：浮尘", "fx", false),
    ("weather.ember", "余烬", "天气与道具", "天气：余烬", "fx", false), ("weather.clear", "清除天气", "天气与道具", "恢复无天气", "fx", false), ("prop.show", "显示道具", "天气与道具", "显示工程里的道具素材", "fx", false),
    ("prop.clear", "清除道具", "天气与道具", "清掉当前道具", "fx", false),
];

pub const MOTION_PRESETS: &[(&str, &str, &str)] = &[
    ("jump", "立绘跳动", "上下弹跳一次并轻微放大（约 0.5 秒）"), ("shake", "镜头震动", "左右上下快速抖动（约 0.45 秒）"),
    ("fadeUp", "淡入上浮", "从下方 40px 淡入到当前位置（约 0.6 秒）"), ("pulse", "强调脉冲", "放大到 118% 再回到原大小（约 0.6 秒）"),
    ("popIn", "弹性入场", "从 60% 透明弹入至 110% 再回落（约 0.5 秒）"), ("fadeOut", "柔和淡出", "向下微移 32px 并淡出（约 0.55 秒）"),
    ("breathe", "呼吸浮动", "轻柔上下呼吸与微幅缩放（约 1.6 秒）"), ("zoomImpact", "快速推镜", "迅速拉近到 126% 强调重点（约 0.4 秒）"),
];

/// (内置索引 idx, id, name, effectId, doc) — 非 template 的 builtin_items
pub const BUILTIN_PRESET_ITEMS: &[(usize, &str, &str, &str, &str)] = &[
    (0, "preset.a.grayscale", "黑白滤镜", "fx.mono", "内置预设"), (1, "preset.a.colorinverse", "反色滤镜", "fx.invert", "内置预设"), (2, "preset.a.blocker_white_flash", "全屏白闪", "fx.flash", "内置预设"),
    (3, "preset.a.blocker_blackout", "全屏压黑", "fx.dim", "内置预设"), (4, "preset.a.camerashake_x", "镜头震动", "fx.shake", "内置预设"), (5, "preset.a.charaction_jump", "立绘跳动-2", "act.jump", "内置预设"),
    (6, "preset.a.charaction_shake", "立绘发抖", "act.tremble", "内置预设"), (7, "preset.a.charaction_zoom", "立绘急推-2", "act.zoom", "内置预设"), (8, "preset.a.charslot_zoom", "立绘急推", "act.zoom", "内置预设"),
    (9, "preset.a.background_push", "镜头推近", "camera.push", "内置预设"), (10, "preset.a.background_pull", "背景拉远", "camera.zoomout", "内置预设"), (11, "preset.a.background_pan", "背景横移", "camera.panby", "内置预设"),
    (12, "preset.a.focus_blur", "画面柔焦", "fx.blur", "内置预设"), (13, "preset.a.chaos_glitch", "混沌故障", "fx.glitch", "内置预设"), (14, "preset.a.subtitle_typewriter", "屏幕文字·逐字", "text.float", "内置预设"),
    (15, "preset.a.curtain_close", "幕布合拢", "curtain.close", "内置预设"), (16, "preset.a.emoji_sweat", "情绪符号·汗滴-2", "act.emo", "内置预设"), (17, "preset.b.cast_jump", "立绘跳动", "act.jump", "内置预设"),
    (18, "preset.b.cast_hophop", "立绘跳动-3", "act.jump", "内置预设"), (19, "preset.b.cast_greeting", "立绘点头/鞠躬", "act.nod", "内置预设"), (20, "preset.b.cast_shake", "立绘摇头晃动", "act.sway", "内置预设"),
    (21, "preset.b.cast_stiff", "立绘发抖-2", "act.tremble", "内置预设"), (22, "preset.b.cast_hit", "立绘受击提亮", "act.flash", "内置预设"), (23, "preset.b.bg_shake", "镜头震动-2", "fx.shake", "内置预设"),
    (24, "preset.b.bg_scroll", "背景横向卷轴", "camera.drift", "内置预设"), (25, "preset.b.bg_zoom", "镜头推近-2", "camera.push", "内置预设"), (26, "preset.b.bg_filter_gray", "黑白滤镜-2", "fx.mono", "内置预设"),
    (27, "preset.b.bg_focus_lines", "集中线背景", "fx.speed", "内置预设"), (28, "preset.b.bg_flash", "全屏白闪-2", "fx.flash", "内置预设"), (29, "preset.b.bg_mist", "薄雾背景", "particle.smoke", "内置预设"),
    (30, "preset.b.bg_rain", "雨景背景", "particle.rain_m", "内置预设"), (31, "preset.b.bg_snow", "雪景背景", "particle.snow_s", "内置预设"), (32, "preset.b.bg_cherry", "樱花背景", "particle.sakura", "内置预设"),
    (33, "preset.b.bg_ash", "灰烬背景", "particle.ash", "内置预设"), (34, "preset.b.bg_fireworks", "星光粒子", "particle.sparkle", "内置预设"), (35, "preset.b.screen_text", "屏幕文字·逐字-2", "text.float", "内置预设"),
    (36, "preset.b.emote_sweat", "情绪符号·汗滴", "act.emo", "内置预设"), (37, "preset.b.trans_fade", "黑幕转场", "trans.fadeblack", "内置预设"), (38, "preset.b.trans_fade_white", "白幕转场", "trans.fadewhite", "内置预设"),
    (39, "preset.b.trans_circle", "圆形黑幕转场", "trans.iris", "内置预设"), (40, "preset.b.trans_tiles", "瓦片转场", "trans.checker", "内置预设"), (41, "preset.b.trans_slide", "滑动转场", "trans.slide", "内置预设"),
];


fn han_initial(ch: char) -> Option<char> {
    if !is_han(ch) {
        return None;
    }
    for (letter, set) in PINYIN_BUCKETS {
        if set.contains(ch) {
            return letter.chars().next();
        }
    }
    Some('x')
}

fn is_han(ch: char) -> bool {
    ('\u{2E80}'..='\u{2FDF}').contains(&ch)
        || ('\u{3400}'..='\u{4DBF}').contains(&ch)
        || ('\u{4E00}'..='\u{9FFF}').contains(&ch)
        || ('\u{F900}'..='\u{FAFF}').contains(&ch)
        || ('\u{20000}'..='\u{3134F}').contains(&ch)
}

/// 计算拼音首字母：汉字按拼音首字母映射，非汉字原样小写保留（与 Web `initials` 一致）。
pub fn initials(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match han_initial(ch) {
            Some(l) => out.push(l),
            None => out.extend(ch.to_lowercase()),
        }
    }
    out
}

fn compact_ini(text: &str) -> String {
    initials(text).chars().filter(|c| c.is_ascii_alphanumeric()).collect()
}

fn is_subsequence(q: &[char], target: &[char]) -> bool {
    let mut qi = 0usize;
    for &t in target {
        if qi < q.len() && t == q[qi] {
            qi += 1;
        }
    }
    qi == q.len()
}

fn js_index_of(hay: &str, needle: &str) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    hay.find(needle).map(|b| hay[..b].chars().count())
}

/// 与 Web `scoreEntry` 完全一致的打分优先级（0 表示不匹配）。
pub fn score_entry(entry: &FxEntry, raw_q: &str) -> i32 {
    let q = raw_q.trim().to_lowercase();
    if q.is_empty() {
        return 1;
    }
    let qc: String = q.chars().filter(|c| !c.is_whitespace()).collect();
    if entry.name_l == q || entry.ini == qc || entry.aliases.iter().any(|a| a == &qc) {
        return 1000;
    }
    if entry.ini.starts_with(&qc) {
        let len = entry.ini.chars().count() as i32;
        return 900 - (len - qc.chars().count() as i32).min(200);
    }
    if entry.aliases.iter().any(|a| a.starts_with(&qc)) {
        return 860;
    }
    if entry.name_l.starts_with(&q) {
        return 820;
    }
    if let Some(idx) = js_index_of(&entry.name_l, &q) {
        return 700 - idx as i32;
    }
    if let Some(idx) = js_index_of(&entry.ini, &qc) {
        return 640 - idx as i32;
    }
    if entry.aliases.iter().any(|a| a.contains(&qc)) {
        return 600;
    }
    if entry.id_l.contains(&qc) {
        return 520;
    }
    if entry.group_l.contains(&q) || entry.group_ini.contains(&qc) {
        return 360;
    }
    let ini_chars: Vec<char> = entry.ini.chars().collect();
    let qc_chars: Vec<char> = qc.chars().collect();
    if qc_chars.len() >= 2 && is_subsequence(&qc_chars, &ini_chars) {
        return 300 - ini_chars.len() as i32;
    }
    if entry.doc_l.contains(&q) {
        return 180;
    }
    0
}

/// 与 Web `fxConsole.match(q)` 对齐：过滤 `score > 0` 的条目并按分数降序（同分保持原目录顺序）。
pub fn match_fx(query: &str, entries: &[FxEntry]) -> Vec<FxEntry> {
    let mut scored: Vec<(usize, i32, &FxEntry)> = entries
        .iter()
        .enumerate()
        .filter_map(|(i, e)| {
            let s = score_entry(e, query);
            if s > 0 { Some((i, s, e)) } else { None }
        })
        .collect();
    scored.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    scored.into_iter().map(|(_, _, e)| e.clone()).collect()
}

#[derive(Clone, Debug, PartialEq)]
pub struct CatalogGroup {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CatalogEffect {
    pub id: String,
    pub name: String,
    pub group: String,
    pub doc: String,
    pub tag: String,
    pub sample: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PresetItem {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub effect_id: String,
    pub built_in: bool,
    pub doc: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FxCatalog {
    pub groups: Vec<CatalogGroup>,
    pub effects: Vec<CatalogEffect>,
    pub items: Vec<PresetItem>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MotionPreset {
    pub id: String,
    pub name: String,
    pub desc: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct UserPreset {
    pub id: String,
    pub name: String,
    pub effect_count: usize,
    pub has_anim: bool,
}

const GROUP_ID_TO_NAME: [(&str, &str); 13] = [
    ("lens", "画面滤镜"), ("flash", "瞬时特效"), ("mood", "氛围"), ("camera", "镜头"),
    ("particle", "粒子天气"), ("curtain", "幕布"), ("transition", "转场"), ("act", "立绘演出"),
    ("text", "文字"), ("video", "视频"), ("layer", "自定义轨道"), ("audio", "声音"), ("flow", "时间与流程"),
];

fn group_name_for_id(id: &str) -> Option<&'static str> {
    GROUP_ID_TO_NAME.iter().find(|(k, _)| *k == id).map(|(_, v)| *v)
}

fn group_id_for_name(name: &str) -> Option<&'static str> {
    GROUP_ID_TO_NAME.iter().find(|(_, v)| *v == name).map(|(k, _)| *k)
}

pub fn default_motion_presets() -> Vec<MotionPreset> {
    MOTION_PRESETS
        .iter()
        .map(|(id, name, desc)| MotionPreset { id: id.to_string(), name: name.to_string(), desc: desc.to_string() })
        .collect()
}

fn is_adjustment_id(id: &str) -> bool {
    id.starts_with("color.") || ADJUSTMENT_IDS.contains(&id)
}

/// 默认目录：优先从 `EFFECT_CATALOG` 与 `composer_data::fx_groups()` 组装；
/// `composer_data` 的 `<compose>` 负载提供中文名与分组，`EFFECT_CATALOG` 提供其余效果与覆盖校验。
pub fn default_catalog() -> FxCatalog {
    let fx_groups = composer_data::fx_groups();
    let mut group_names: Vec<String> = Vec::new();
    let mut name_by_id: HashMap<String, String> = HashMap::new();
    let mut group_by_id: HashMap<String, String> = HashMap::new();
    let mut badge_by_id: HashMap<String, String> = HashMap::new();
    for (gname, items) in &fx_groups {
        if !group_names.iter().any(|g| g == *gname) {
            group_names.push((*gname).to_string());
        }
        for (label, payload, badge, _) in items {
            if label.starts_with("组合 ·") {
                continue;
            }
            if let Some(fid) = extract_payload_id(payload, label) {
                name_by_id.entry(fid.clone()).or_insert_with(|| (*label).to_string());
                group_by_id.entry(fid.clone()).or_insert_with(|| (*gname).to_string());
                badge_by_id.entry(fid).or_insert_with(|| (*badge).to_string());
            }
        }
    }

    let mut groups: Vec<CatalogGroup> = Vec::new();
    let push_grp = |groups: &mut Vec<CatalogGroup>, id: &str, name: &str| {
        if !groups.iter().any(|g| g.id == id) {
            groups.push(CatalogGroup { id: id.to_string(), name: name.to_string() });
        }
    };
    push_grp(&mut groups, "cineLight", "光影与空气");
    push_grp(&mut groups, "cineCut", "分镜与瞬间");
    push_grp(&mut groups, "cineType", "文字演出");
    push_grp(&mut groups, "cineAe", "AE 常用特效");
    push_grp(&mut groups, "cineLens", "动态镜头");
    push_grp(&mut groups, "cineTone", "调色与材质");
    push_grp(&mut groups, "cineAir", "光线与流体");
    push_grp(&mut groups, "adjust", "调色与光效");

    let mut effects: Vec<CatalogEffect> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for (id, name, gname, doc, badge, is_title) in STATIC_CINE_EFFECTS {
        if seen.insert((*id).to_string()) {
            if let Some(gid) = group_id_for_name(gname) {
                push_grp(&mut groups, gid, gname);
            } else if !groups.iter().any(|g| g.name == *gname) {
                groups.push(CatalogGroup { id: format!("g:{}", gname), name: gname.to_string() });
            }
            effects.push(CatalogEffect {
                id: id.to_string(),
                name: name.to_string(),
                group: gname.to_string(),
                doc: doc.to_string(),
                tag: badge.to_string(),
                sample: *is_title,
            });
        }
    }

    for (id, zh, grp, _timing, _n) in EFFECT_CATALOG {
        if !id.contains('.') || seen.contains(*id) {
            continue;
        }
        if id.starts_with("color.") || id.starts_with("cine.") {
            continue;
        }
        let gname = group_name_for_id(grp).unwrap_or(*grp);
        if let Some(gid) = group_name_for_id(grp).or_else(|| group_id_for_name(gname)) {
            push_grp(&mut groups, gid, gname);
        } else if !groups.iter().any(|g| g.name == gname) {
            groups.push(CatalogGroup { id: (*grp).to_string(), name: gname.to_string() });
        }
        let fb_name = name_by_id.get(*id).map(String::as_str).unwrap_or(*zh);
        let fb_grp = group_by_id.get(*id).cloned().unwrap_or_else(|| gname.to_string());
        let b = badge_by_id.get(*id).map(String::as_str).unwrap_or(if id.starts_with("text.") { "T" } else { "fx" });
        seen.insert((*id).to_string());
        effects.push(CatalogEffect {
            id: id.to_string(),
            name: fb_name.to_string(),
            group: if group_by_id.contains_key(*id) { fb_grp } else { gname.to_string() },
            doc: String::new(),
            tag: b.to_string(),
            sample: *id == "text.title" || b == "T",
        });
    }

    let items = BUILTIN_PRESET_ITEMS
        .iter()
        .map(|(_, id, name, effect_id, _)| PresetItem {
            id: id.to_string(),
            kind: "preset".to_string(),
            name: name.to_string(),
            effect_id: effect_id.to_string(),
            built_in: true,
            doc: String::new(),
        })
        .collect();
    FxCatalog { groups, effects, items }
}

fn extract_payload_id(payload: &str, label: &str) -> Option<String> {
    if payload == "adjust.layer" || payload.starts_with("transform.") {
        return Some(payload.to_string());
    }
    if let Some(rest) = payload.strip_prefix("<fx:") {
        return rest.split('>').next().map(str::to_string);
    }
    if payload.starts_with("<compose") {
        let marker = "name=";
        let pos = payload.find(marker)?;
        let rest = &payload[pos + marker.len()..];
        let end = rest.find(',').unwrap_or(rest.len());
        let id = &rest[..end];
        if !id.is_empty() {
            return Some(id.to_string());
        }
    }
    if payload.starts_with('<') {
        let k2 = format!("{}{}", char::from(34).to_string() + "预设" + &char::from(34).to_string(), ":\"");
        if let Some(pos) = payload.find(&k2) {
            let rest = &payload[pos + k2.len()..];
            if let Some(e) = rest.find(char::from(34)) {
                return Some(rest[..e].to_string());
            }
        }
        let _ = label;
        return None;
    }
    None
}

/// 与 Web `buildEntries` 完全对齐：4 个固定常用条目 + `cat.effects` + 动作预设 + 我的预设 + 用户动画预设。
pub fn build_entries(cat: &FxCatalog, motion_presets: &[MotionPreset], user_presets: &[UserPreset]) -> Vec<FxEntry> {
    let mut entries = Vec::new();
    let push = |entries: &mut Vec<FxEntry>, key: String, kind: &str, id: &str, name: &str, group_name: &str, doc: &str, badge: &str, badge_cls: &str, global: bool, idx: Option<usize>, preset_id: Option<String>| {
        let name_l = name.to_lowercase();
        let id_l = id.to_lowercase();
        let group_l = group_name.to_lowercase();
        let doc_l = doc.to_lowercase();
        let ini = display_ini_for(id).unwrap_or_else(|| compact_ini(name));
        let group_ini = compact_ini(group_name);
        let mut aliases: Vec<String> = Vec::new();
        for a in extra_aliases_for(id) {
            let al = a.to_lowercase();
            if !aliases.contains(&al) {
                aliases.push(al);
            }
        }
        let tail = id_l.rsplit('.').next().unwrap_or("").to_string();
        if !tail.is_empty() && !aliases.contains(&tail) {
            aliases.push(tail);
        }
        entries.push(FxEntry {
            key, kind: kind.to_string(), id: id.to_string(), name: name.to_string(),
            group_name: group_name.to_string(), doc: doc.to_string(), badge: badge.to_string(),
            badge_cls: badge_cls.to_string(), global, idx, preset_id, name_l, id_l, group_l,
            doc_l, ini, group_ini, aliases,
        });
    };

    push(&mut entries, "adjust:layer".into(), "adjustLayer", "adjust.layer", "调整图层", "常用合成",
        "单层集中调节色相/饱和度/曝光/对比度/模糊/发光，作用于下方全部图层", "◐", "adj", true, None, None);
    push(&mut entries, "preset:memoryStack".into(), "memoryStack", "memory.stack", "调整图层 · 回忆色调", "常用合成",
        "创建低饱和暖光发光调整图层（不拆分成多个色相/饱和度层）", "◐", "adj", true, None, None);
    push(&mut entries, "flip:flipX".into(), "fx", "transform.flipX", "水平翻转", "变换预设",
        "新增独立特效图层：水平镜像下方全部画面，可单独启停、排序与裁剪时间区间", "⇋", "fx", true, None, None);
    push(&mut entries, "flip:flipY".into(), "fx", "transform.flipY", "垂直翻转", "变换预设",
        "新增独立特效图层：垂直镜像下方全部画面，可单独启停、排序与裁剪时间区间", "⇵", "fx", true, None, None);

    let mut seen_fx: HashSet<&str> = HashSet::new();
    for fx in &cat.effects {
        if fx.id.is_empty() || !seen_fx.insert(fx.id.as_str()) {
            continue;
        }
        let is_color = is_adjustment_id(&fx.id);
        let is_title = fx.tag == "title" || fx.tag == "T" || fx.sample;
        let gname = if !fx.group.is_empty() {
            fx.group.clone()
        } else if is_color {
            "调色与光效".to_string()
        } else if is_title {
            "文字演出".to_string()
        } else {
            "演出效果".to_string()
        };
        let name = if fx.name.is_empty() { fx.id.as_str() } else { fx.name.as_str() };
        push(&mut entries, format!("{}:{}", if is_color { "color" } else { "fx" }, fx.id),
            if is_color { "color" } else { "fx" }, &fx.id, name, &gname, &fx.doc,
            if is_title { "T" } else if is_color { "fx" } else { "fx" },
            if is_color { "color" } else if is_title { "text" } else { "fx" },
            !is_color && !fx.id.starts_with("act."), None, None);
    }

    for mp in motion_presets {
        push(&mut entries, format!("motion:{}", mp.id), "motion", &format!("motion.{}", mp.id),
            &mp.name, "动作预设", &mp.desc, "◆", "motion", false, None, None);
    }
    for (i, it) in cat.items.iter().enumerate() {
        if it.kind == "template" {
            continue;
        }
        let name = if it.name.is_empty() {
            if it.effect_id.is_empty() { "预设" } else { &it.effect_id }
        } else { &it.name };
        let key_id = if it.id.is_empty() { i.to_string() } else { it.id.clone() };
        let eid = if it.effect_id.is_empty() { format!("mine.{}", i) } else { it.effect_id.clone() };
        push(&mut entries, format!("mine:{}", key_id), "mine", &eid,
            name, "我的预设", if it.built_in { "内置预设" } else { "用户保存预设" },
            "★", "mine", true, Some(i), None);
    }
    for up in user_presets {
        if up.id.is_empty() {
            continue;
        }
        let doc = format!("{} 个效果 · {}", up.effect_count, if up.has_anim { "含动画" } else { "静态" });
        push(&mut entries, format!("userPreset:{}", up.id), "userPreset", &format!("user.{}", up.id),
            if up.name.is_empty() { "动画预设" } else { &up.name }, "我的动画预设", &doc,
            "★", "mine", false, None, Some(up.id.clone()));
    }
    entries
}

fn display_ini_for(id: &str) -> Option<String> {
    DISPLAY_INI.iter().find(|(k, _)| *k == id).map(|(_, v)| v.to_string())
}

fn extra_aliases_for(id: &str) -> Vec<&'static str> {
    EXTRA_ALIASES.iter().find(|(k, _)| *k == id).map(|(_, v)| v.to_vec()).unwrap_or_default()
}

/// 与 Web `filtered()` 对齐的一行结果。
#[derive(Clone, Debug, PartialEq)]
pub struct FxRow {
    pub entry: FxEntry,
    pub recent: bool,
}

/// 最近使用记录栈：最新在前、去重、最多 `MAX_RECENT`（8）条；可落盘到 localStorage 同名语义文件。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RecentStack {
    pub keys: Vec<String>,
    pub path: Option<PathBuf>,
}

impl RecentStack {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_path(path: PathBuf) -> Self {
        let mut r = Self { keys: Vec::new(), path: Some(path) };
        r.load();
        r
    }

    pub fn from_keys<I, S>(iter: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let mut r = Self::default();
        for k in iter {
            let s: String = k.into();
            if !s.is_empty() && !r.keys.contains(&s) {
                r.keys.push(s);
            }
        }
        r.keys.truncate(MAX_RECENT);
        r
    }

    pub fn push(&mut self, key: &str) {
        self.keys.retain(|k| k != key);
        self.keys.insert(0, key.to_string());
        self.keys.truncate(MAX_RECENT);
        self.save();
    }

    pub fn len(&self) -> usize {
        self.keys.len()
    }

    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    pub fn rank_map(&self) -> HashMap<&str, usize> {
        let n = self.keys.len();
        self.keys.iter().enumerate().map(|(i, k)| (k.as_str(), n - i)).collect()
    }

    pub fn save(&self) {
        if let Some(p) = &self.path {
            if let Ok(text) = serde_json::to_string(&self.keys) {
                let _ = std::fs::write(p, text);
            }
        }
    }

    pub fn load(&mut self) {
        if let Some(p) = &self.path {
            if let Ok(text) = std::fs::read_to_string(p) {
                if let Ok(arr) = serde_json::from_str::<Vec<String>>(&text) {
                    self.keys = arr.into_iter().filter(|s| !s.is_empty()).take(MAX_RECENT).collect();
                    return;
                }
            }
        }
        self.keys.clear();
    }

    pub fn default_storage_path() -> PathBuf {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from))
            .unwrap_or_else(std::env::temp_dir);
        base.join("MoWorkshop").join("fx_console_recent.json")
    }
}

/// 过滤结果：`rows`（上限 `MAX_SHOW`/`MAX_CAT_SHOW`）与 `total`（池/匹配总数）。
#[derive(Clone, Debug, PartialEq)]
pub struct FilterResult {
    pub rows: Vec<FxRow>,
    pub total: usize,
}

pub fn filter_entries(query: &str, active_cat: &str, entries: &[FxEntry], recent: &[String]) -> FilterResult {
    let q = query.trim();
    let pool: Vec<&FxEntry> = entries
        .iter()
        .filter(|e| active_cat == "all" || entry_category(e) == active_cat)
        .collect();
    let limit = if active_cat == "all" { MAX_SHOW } else { MAX_CAT_SHOW };
    let recent_rank: HashMap<&str, usize> = recent.iter().enumerate().map(|(i, k)| (k.as_str(), recent.len() - i)).collect();
    let mut used: HashSet<&str> = HashSet::new();

    if q.is_empty() {
        let mut picked: Vec<FxRow> = Vec::new();
        for k in recent {
            if let Some(hit) = pool.iter().find(|e| e.key == *k) {
                if !used.contains(hit.key.as_str()) {
                    picked.push(FxRow { entry: (*hit).clone(), recent: true });
                    used.insert(&hit.key);
                }
            }
        }
        for k in DEFAULT_KEYS {
            if let Some(hit) = pool.iter().find(|e| e.key == k) {
                if !used.contains(hit.key.as_str()) {
                    picked.push(FxRow { entry: (*hit).clone(), recent: false });
                    used.insert(&hit.key);
                }
            }
        }
        for e in &pool {
            if picked.len() >= limit {
                break;
            }
            if !used.contains(e.key.as_str()) {
                picked.push(FxRow { entry: (*e).clone(), recent: false });
                used.insert(&e.key);
            }
        }
        let total = pool.len();
        picked.truncate(limit);
        return FilterResult { rows: picked, total };
    }

    let q_low = q.to_lowercase();
    let mut matched: Vec<(i32, usize, usize, &FxEntry)> = pool
        .iter()
        .map(|e| {
            let s = score_entry(e, &q_low);
            let r = recent_rank.get(e.key.as_str()).copied().unwrap_or(0);
            (s, r, e.name.chars().count(), *e)
        })
        .filter(|(s, _, _, _)| *s > 0)
        .collect();
    matched.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)).then(a.2.cmp(&b.2)));
    let total = matched.len();
    let rows = matched.into_iter().take(limit).map(|(_, _, _, e)| {
        let is_rec = recent_rank.contains_key(e.key.as_str());
        FxRow { entry: e.clone(), recent: is_rec }
    }).collect();
    FilterResult { rows, total }
}

/// FX Console 面板状态（`open`、`query`、`selected_idx`、`category`、`recent` 等）。
#[derive(Clone, Debug)]
pub struct FxConsoleState {
    pub open: bool,
    pub query: String,
    pub selected_idx: usize,
    pub active_idx: usize,
    pub category: String,
    pub recent: Vec<String>,
    pub recent_stack: RecentStack,
    pub status_msg: String,
    pub target_name: String,
    pub entries: Vec<FxEntry>,
    pub catalog: FxCatalog,
    pub user_presets: Vec<UserPreset>,
    pub motion_presets: Vec<MotionPreset>,
    pub visible: Vec<FxRow>,
    pub persisted_recent: bool,
    focus_pending: bool,
    pub last_applied: Option<String>,
}

impl Default for FxConsoleState {
    fn default() -> Self {
        Self::new()
    }
}

impl FxConsoleState {
    pub fn new() -> Self {
        Self {
            open: false,
            query: String::new(),
            selected_idx: 0,
            active_idx: 0,
            category: "all".to_string(),
            recent: Vec::new(),
            recent_stack: RecentStack::default(),
            status_msg: String::new(),
            target_name: "未选中图层".to_string(),
            entries: Vec::new(),
            catalog: FxCatalog::default(),
            user_presets: Vec::new(),
            motion_presets: default_motion_presets(),
            visible: Vec::new(),
            persisted_recent: false,
            focus_pending: false,
            last_applied: None,
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn init_entries(&mut self) {
        if self.entries.is_empty() {
            self.catalog = default_catalog();
            self.entries = build_entries(&self.catalog, &self.motion_presets, &self.user_presets);
        }
    }

    pub fn set_catalog(&mut self, catalog: FxCatalog) {
        self.catalog = catalog;
        self.entries = build_entries(&self.catalog, &self.motion_presets, &self.user_presets);
        self.refresh_visible();
    }

    pub fn load_persisted_recent(&mut self) {
        if !self.persisted_recent {
            self.recent_stack = RecentStack::with_path(RecentStack::default_storage_path());
            self.recent = self.recent_stack.keys.clone();
            self.persisted_recent = true;
        }
    }

    pub fn set_recent_keys<I, S>(&mut self, keys: I)
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.recent_stack = RecentStack::from_keys(keys);
        self.recent = self.recent_stack.keys.clone();
        self.refresh_visible();
    }

    pub fn push_recent(&mut self, key: &str) {
        self.recent_stack.push(key);
        self.recent = self.recent_stack.keys.clone();
    }

    pub fn refresh_visible(&mut self) {
        let res = filter_entries(&self.query, &self.category, &self.entries, &self.recent);
        self.visible = res.rows;
        let len = self.visible.len();
        if self.selected_idx >= len {
            self.selected_idx = len.saturating_sub(1);
        }
        self.active_idx = self.selected_idx;
    }

    pub fn open(&mut self) {
        self.init_entries();
        self.load_persisted_recent();
        if self.open {
            self.focus_pending = true;
            return;
        }
        self.open = true;
        self.query.clear();
        self.category = "all".to_string();
        self.selected_idx = 0;
        self.active_idx = 0;
        self.focus_pending = true;
        self.refresh_visible();
    }

    pub fn close(&mut self) {
        self.open = false;
        self.focus_pending = false;
    }

    pub fn toggle(&mut self) {
        if self.open {
            self.close();
        } else {
            self.open();
        }
    }

    pub fn set_category(&mut self, cat: &str) {
        self.category = cat.to_string();
        self.selected_idx = 0;
        self.active_idx = 0;
        self.refresh_visible();
    }

    pub fn set_query(&mut self, q: &str) {
        self.query = q.to_string();
        self.selected_idx = 0;
        self.active_idx = 0;
        self.refresh_visible();
    }

    pub fn move_selection(&mut self, delta: isize) {
        let len = self.visible.len();
        if len == 0 {
            return;
        }
        let cur = self.selected_idx.min(len - 1) as isize;
        let next = (cur + delta).rem_euclid(len as isize) as usize;
        self.selected_idx = next;
        self.active_idx = next;
    }

    pub fn apply_entry<F>(&mut self, entry: &FxEntry, keep_open: bool, st: &mut AppState, cb: &mut F) -> String
    where
        F: FnMut(&FxEntry, &mut AppState) -> String + ?Sized,
    {
        self.push_recent(&entry.key);
        if !keep_open {
            self.close();
        }
        let msg = cb(entry, st);
        self.status_msg = msg.clone();
        self.last_applied = Some(entry.key.clone());
        self.refresh_visible();
        msg
    }

    pub fn apply_selected<F>(&mut self, keep_open: bool, st: &mut AppState, cb: &mut F) -> Option<String>
    where
        F: FnMut(&FxEntry, &mut AppState) -> String + ?Sized,
    {
        self.refresh_visible();
        let entry = self.visible.get(self.selected_idx)?.entry.clone();
        Some(self.apply_entry(&entry, keep_open, st, cb))
    }

    pub fn match_entries(&self, q: &str) -> Vec<FxEntry> {
        match_fx(q, &self.entries)
    }
}


/// 默认添加回调（解耦且可直接使用）：写入当前 FX 效果栈；若已打开工程，同时生成 `<compose>` RGL 行写回剧本。
pub fn default_apply_fx(entry: &FxEntry, st: &mut AppState) -> String {
    let msg = format!("已添加「{}」", entry.name);
    append_entry_to_rgl(entry, st);
    st.toast(ToastLevel::Success, &msg);
    msg
}

fn default_apply_fx_with_ctx(ctx: &Context, entry: &FxEntry, st: &mut AppState) -> String {
    let msg = apply_entry_to_local_stack(ctx, entry);
    append_entry_to_rgl(entry, st);
    st.toast(ToastLevel::Success, &msg);
    msg
}

#[derive(Clone, Debug, Default)]
struct LocalFxStack {
    items: Vec<(String, String)>,
    flips: [u32; 2],
}

fn stack_id() -> Id {
    Id::new("mw-fx-console-local-stack")
}

fn apply_entry_to_local_stack(ctx: &Context, entry: &FxEntry) -> String {
    ctx.data_mut(|d| {
        let mut s = d.get_temp::<LocalFxStack>(stack_id()).unwrap_or_default();
        if entry.id == "transform.flipX" {
            s.flips[0] = s.flips[0].wrapping_add(1);
        } else if entry.id == "transform.flipY" {
            s.flips[1] = s.flips[1].wrapping_add(1);
        } else {
            s.items.push((entry.name.clone(), entry.id.clone()));
            if s.items.len() > 256 {
                s.items.remove(0);
            }
        }
        d.insert_temp(stack_id(), s);
    });
    format!("已添加「{}」到当前效果栈", entry.name)
}

fn append_entry_to_rgl(entry: &FxEntry, st: &mut AppState) {
    if st.doc_raw.is_none() {
        return;
    }
    let line = build_rgl_line_for_entry(entry);
    let after = if st.selection_line > 0 { st.selection_line } else { st.rgl.lines().count() };
    if insert_rgl_line(st, &line, after, &format!("FX 控制台：{}", entry.name)) {
        st.selection_line = after + 1;
    }
}

fn insert_rgl_line(st: &mut AppState, line_to_insert: &str, after_1based: usize, label: &str) -> bool {
    let clean = line_to_insert.trim();
    if clean.is_empty() || st.doc_raw.is_none() {
        return false;
    }
    let nl = char::from(10);
    let mut lines: Vec<String> = st.rgl.split(nl).map(str::to_string).collect();
    if lines.last().map(|s| s.is_empty()).unwrap_or(false) {
        lines.pop();
    }
    let pos = after_1based.min(lines.len());
    lines.insert(pos, clean.to_string());
    let mut out = lines.join(&nl.to_string());
    out.push(nl);
    st.set_script(out, label, true);
    true
}

fn build_rgl_line_for_entry(entry: &FxEntry) -> String {
    let preset = if entry.kind == "memoryStack" { "adjust.layer" } else { entry.id.as_str() };
    let mut obj = serde_json::json!({
        "名称": entry.name, "类型": "效果", "入点": 0, "出点": 60,
        "预设": preset, "关键帧": [[0, 960, 540, 100, 0, 100, "平滑"]],
    });
    if entry.kind == "memoryStack" {
        obj["参数"] = serde_json::json!({"hue":"0","saturation":"55","exposure":"0.3","contrast":"100","blur":"0","glow":"12"});
    }
    let data = serde_json::json!({
        "版本": 2, "schemaVersion": 2, "docId": format!("fxc-{}", entry.id), "帧率": 30,
        "自由叠放": true, "图层": [obj],
    });
    format!("<compose>:name={},time=(0,60),data={}", entry.name.replace(',', "·"), data)
}

fn input_text_id() -> Id {
    Id::new("mw-fx-console-input")
}

/// 处理一帧快捷键与键盘导航（在绘制列表之后调用，保证 `visible` 与当前输入/分类同步）。
fn handle_console_keys(
    ctx: &Context,
    st: &mut AppState,
    fx: &mut FxConsoleState,
    apply_cb: &mut dyn FnMut(&FxEntry, &mut AppState) -> String,
) {
    // Ctrl+Space 在任何状态下均可呼出/切换（读取 raw.events 兼容输入框内按键）
    let events = ctx.input(|i| i.events.clone());
    let mut close_requested = false;
    let mut nav_delta: isize = 0;
    let mut nav_home_end: Option<usize> = None;
    let mut enter_keep: Option<bool> = None;

    for ev in &events {
        if let Event::Key { key, pressed: true, modifiers, .. } = ev {

            if !fx.open {
                continue;
            }
            match key {
                Key::Escape => close_requested = true,
                Key::ArrowDown => nav_delta += 1,
                Key::ArrowUp => nav_delta -= 1,
                Key::Home => nav_home_end = Some(0),
                Key::End => nav_home_end = Some(usize::MAX),
                Key::Enter => enter_keep = Some(modifiers.shift),
                _ => {}
            }
        }
    }


    if !fx.open {
        return;
    }
    // 消费掉 Enter / Esc / 方向键，避免 TextEdit 或底层页面重复响应
    ctx.input_mut(|i| {
        let _ = i.consume_key(Modifiers::NONE, Key::Escape);
        let _ = i.consume_key(Modifiers::SHIFT, Key::Enter);
        let _ = i.consume_key(Modifiers::NONE, Key::Enter);
        let _ = i.consume_key(Modifiers::COMMAND, Key::Enter);
        let _ = i.consume_key(Modifiers::COMMAND, Key::Enter);
        let _ = i.consume_key(Modifiers::NONE, Key::ArrowDown);
        let _ = i.consume_key(Modifiers::NONE, Key::ArrowUp);
        let _ = i.consume_key(Modifiers::NONE, Key::Home);
        let _ = i.consume_key(Modifiers::NONE, Key::End);
        let _ = i.consume_key(Modifiers::COMMAND, Key::Space);
    });

    if close_requested {
        fx.close();
        return;
    }
    if let Some(h) = nav_home_end {
        fx.selected_idx = if h == usize::MAX { fx.visible.len().saturating_sub(1) } else { 0 };
        fx.active_idx = fx.selected_idx;
    }
    if nav_delta != 0 {
        fx.move_selection(nav_delta);
    }
    if let Some(keep_open) = enter_keep {
        fx.apply_selected(keep_open, st, apply_cb);
    }
}

fn badge_palette<'a>(t: &'a Tokens, cls: &str) -> (Color32, Color32, Color32) {
    match cls {
        "adj" => (t.accent, t.fg_on_accent, t.accent),
        "color" | "fx" => (t.accent_soft, t.accent_ink, t.accent_line),
        "motion" => (t.warn_soft, t.warn_ink, t.warn),
        "mine" => (t.ok_soft, t.ok_ink, t.ok),
        _ => (t.bg_sunken, t.fg2, t.line1),
    }
}

fn count_by_cat(entries: &[FxEntry], cat_id: &str) -> usize {
    if cat_id == "all" {
        entries.len()
    } else {
        entries.iter().filter(|e| entry_category(e) == cat_id).count()
    }
}

fn draw_top_bar(ui: &mut Ui, t: &Tokens, fx: &mut FxConsoleState, box_rect: Rect) -> (Rect, bool) {
    let clip = ui.clip_rect();
    let p = ui.painter().with_clip_rect(clip);
    let top_rect = Rect::from_min_max(box_rect.min, Pos2::new(box_rect.right(), box_rect.top() + 50.0));
    p.rect_filled(top_rect, Rounding { nw: t.r(2), ne: t.r(2), sw: 0.0, se: 0.0 }, t.bg_raised);
    p.line_segment([Pos2::new(box_rect.left(), top_rect.bottom() - 0.5), Pos2::new(box_rect.right(), top_rect.bottom() - 0.5)], Stroke::new(1.0, t.line2));

    // 26x26 accent fx logo
    let logo_r = Rect::from_min_size(Pos2::new(box_rect.left() + 14.0, top_rect.top() + 12.0), Vec2::splat(26.0));
    p.rect_filled(logo_r, Rounding::same(t.r(1)), t.accent);
    ui.painter().with_clip_rect(clip).text(
        logo_r.center(), Align2::CENTER_CENTER, "fx",
        egui::FontId::new(14.0, egui::FontFamily::Name("mw-bold".into())), t.fg_on_accent,
    );

    // Ctrl+Space 徽标（先预留宽度给右侧 kbd，再放输入框）
    let kbd_text = "Ctrl+Space";
    let kbd_w = 72.0;
    let kbd_r = Rect::from_min_max(
        Pos2::new(box_rect.right() - 14.0 - kbd_w, top_rect.top() + 15.0),
        Pos2::new(box_rect.right() - 14.0, top_rect.top() + 35.0),
    );
    p.rect_filled(kbd_r, Rounding::same(t.r(1)), t.bg_sunken);
    p.rect_stroke(kbd_r.shrink(0.5), Rounding::same(t.r(1)), Stroke::new(1.0, t.line2));
    widgets::draw_text(ui, clip, kbd_r, kbd_text, 10.0, t.fg2, Align2::CENTER_CENTER);

    let input_rect = Rect::from_min_max(
        Pos2::new(logo_r.right() + 10.0, top_rect.top() + 10.0),
        Pos2::new(kbd_r.left() - 10.0, top_rect.top() + 40.0),
    );
    let hint = "搜索特效或首字母（sx 色相 / bhd 饱和度 / bg 曝光 / tztc 调整图层）";
    let resp = widgets::hosted(ui, input_rect, |ui| {
        ui.add(
            egui::TextEdit::singleline(&mut fx.query)
                .id(input_text_id())
                .frame(false)
                .font(widgets::font(t.f(2)))
                .text_color(t.fg1)
                .hint_text(egui::RichText::new(hint).color(t.fg3).size(t.f(2)))
                .margin(egui::Margin::symmetric(2.0, 4.0))
                .desired_width(input_rect.width()),
        )
    });
    (input_rect, resp.changed())
}

fn draw_category_tabs(ui: &mut Ui, t: &Tokens, fx: &mut FxConsoleState, box_rect: Rect) -> (Rect, Option<String>) {
    let clip = ui.clip_rect();
    let p = ui.painter().with_clip_rect(clip);
    let cats_top = box_rect.top() + 50.0;
    let cats_rect = Rect::from_min_max(Pos2::new(box_rect.left(), cats_top), Pos2::new(box_rect.right(), cats_top + 34.0));
    p.rect_filled(cats_rect, 0.0, t.bg_surface);
    p.line_segment([Pos2::new(box_rect.left(), cats_rect.bottom() - 0.5), Pos2::new(box_rect.right(), cats_rect.bottom() - 0.5)], Stroke::new(1.0, t.line1));

    let mut clicked: Option<String> = None;
    let mut x = box_rect.left() + 12.0;
    let h = 22.0;
    for (id, label) in CATS {
        let count = count_by_cat(&fx.entries, id);
        let w = (widgets::text_width(ui, label, 11.0) + 34.0).max(48.0);
        if x + w > box_rect.right() - 8.0 {
            break;
        }
        let r = Rect::from_min_size(Pos2::new(x, cats_rect.center().y - h * 0.5), Vec2::new(w, h));
        let on = fx.category == id;
        let resp = ui.interact(r, Id::new(("fxc-cat", id)), egui::Sense::click());
        let bg = if on { t.accent_soft } else if resp.hovered() { t.hover } else { t.bg_sunken };
        let border = if on { t.accent_line } else if resp.hovered() { t.accent_line } else { t.line2 };
        let fg = if on { t.accent_ink } else { t.fg2 };
        p.rect_filled(r, Rounding::same(t.r(1)), bg);
        p.rect_stroke(r.shrink(0.5), Rounding::same(t.r(1)), Stroke::new(1.0, border));
        widgets::draw_bold(ui, clip, r, label, 11.0, fg, Align2::CENTER_CENTER);
        let num_r = Rect::from_min_max(Pos2::new(r.right() - 28.0, r.top()), Pos2::new(r.right() - 4.0, r.bottom()));
        widgets::draw_text(ui, clip, num_r, &count.to_string(), 9.5, fg, Align2::RIGHT_CENTER);
        let direct_clicked = ui.rect_contains_pointer(r) && ui.input(|i| i.pointer.button_pressed(egui::PointerButton::Primary) && i.pointer.button_released(egui::PointerButton::Primary));
        // 兼容「按下-松开分帧」的标准点击：本帧松开且鼠标在按钮内，且按下起点也在按钮内
        let released_on = ui.rect_contains_pointer(r) && ui.input(|i| i.pointer.button_released(egui::PointerButton::Primary)) && ui.input(|i| i.pointer.press_origin().map(|p| r.contains(p)).unwrap_or(true));
        if resp.clicked() || direct_clicked || released_on {
            clicked = Some(id.to_string());
        }
        x += w + 4.0;
    }
    (cats_rect, clicked)
}

fn draw_meta_bar(ui: &mut Ui, t: &Tokens, fx: &FxConsoleState, box_rect: Rect, cats_rect: Rect, shown_total: usize) -> Rect {
    let clip = ui.clip_rect();
    let p = ui.painter().with_clip_rect(clip);
    let meta_rect = Rect::from_min_max(Pos2::new(box_rect.left(), cats_rect.bottom()), Pos2::new(box_rect.right(), cats_rect.bottom() + 26.0));
    p.rect_filled(meta_rect, 0.0, t.bg_raised);
    p.line_segment([Pos2::new(box_rect.left(), meta_rect.bottom() - 0.5), Pos2::new(box_rect.right(), meta_rect.bottom() - 0.5)], Stroke::new(1.0, t.line1));

    let cat_label = CATS.iter().find(|(id, _)| *id == fx.category).map(|(_, l)| *l).unwrap_or("全部");
    let has_recent = fx.visible.iter().any(|r| r.recent);
    let left_txt = if !fx.query.trim().is_empty() {
        format!("{} · 匹配 {} 项", cat_label, shown_total)
    } else if fx.category == "all" {
        if has_recent {
            format!("最近使用 · 常用推荐（共 {} 项）", fx.entries.len())
        } else {
            format!("常用推荐（共 {} 项）", fx.entries.len())
        }
    } else {
        format!("{} · 显示 {}/{} 项", cat_label, fx.visible.len(), shown_total)
    };
    widgets::draw_text(ui, clip, Rect::from_min_max(Pos2::new(meta_rect.left() + 14.0, meta_rect.top()), Pos2::new(meta_rect.left() + 290.0, meta_rect.bottom())), &left_txt, 10.0, t.fg3, Align2::LEFT_CENTER);
    widgets::draw_text(ui, clip, Rect::from_min_max(Pos2::new(meta_rect.right() - 320.0, meta_rect.top()), Pos2::new(meta_rect.right() - 14.0, meta_rect.bottom())), "↑↓ 选择 · Enter 添加 · Shift+Enter 连续添加 · Esc 关闭", 10.0, t.fg3, Align2::RIGHT_CENTER);
    meta_rect
}

fn draw_entry_row(
    ui: &mut Ui,
    t: &Tokens,
    fx: &FxConsoleState,
    idx: usize,
    row: &FxRow,
    list_clip: Rect,
    y: f32,
    row_h: f32,
) -> egui::Response {
    let p = ui.painter().with_clip_rect(list_clip);
    let r = Rect::from_min_max(Pos2::new(list_clip.left() + 4.0, y), Pos2::new(list_clip.right() - 4.0, y + row_h));
    let on = idx == fx.selected_idx;
    let resp = ui.interact(r, Id::new(("fxc-item", &row.entry.key)), egui::Sense::click());
    let sel = on || resp.hovered();
    if sel {
        p.rect_filled(r, Rounding::same(t.r(1)), t.accent_soft);
        p.rect_filled(Rect::from_min_size(r.min, Vec2::new(3.0, r.height())), 0.0, t.accent);
    }

    // 徽标 24x22
    let (bbg, bfg, bline) = badge_palette(t, &row.entry.badge_cls);
    let badge_r = Rect::from_min_size(Pos2::new(r.left() + 10.0, r.center().y - 11.0), Vec2::new(24.0, 22.0));
    p.rect_filled(badge_r, Rounding::same(t.r(1)), bbg);
    p.rect_stroke(badge_r.shrink(0.5), Rounding::same(t.r(1)), Stroke::new(1.0, bline));
    widgets::draw_text(ui, list_clip, badge_r, &row.entry.badge, 10.5, bfg, Align2::CENTER_CENTER);

    // 右侧：ini 徽标 + 目标去向
    let dest = if row.entry.global { "新建图层".to_string() } else { format!("→ {}", fx.target_name) };
    widgets::draw_text(ui, list_clip, Rect::from_min_max(Pos2::new(r.right() - 126.0, r.top()), Pos2::new(r.right() - 10.0, r.bottom())), &dest, 10.0, t.fg3, Align2::RIGHT_CENTER);

    let q_low: String = fx.query.trim().to_lowercase().chars().filter(|c| !c.is_whitespace()).collect();
    let hit_ini = !q_low.is_empty() && row.entry.ini.contains(&q_low);
    let ini_w = (widgets::text_width(ui, &row.entry.ini, 10.0) + 12.0).max(30.0);
    let ini_r = Rect::from_min_max(Pos2::new(r.right() - 132.0 - ini_w, r.center().y - 10.0), Pos2::new(r.right() - 132.0, r.center().y + 10.0));
    p.rect_filled(ini_r, Rounding::same(t.r(1)), if hit_ini { t.accent_soft } else { t.bg_sunken });
    p.rect_stroke(ini_r.shrink(0.5), Rounding::same(t.r(1)), Stroke::new(1.0, if hit_ini { t.accent_line } else { t.line1 }));
    widgets::draw_text(ui, list_clip, ini_r, &row.entry.ini, 10.0, if hit_ini { t.accent_ink } else { t.fg3 }, Align2::CENTER_CENTER);

    // 中间：标题（可带「最近」标签） + 分组/说明
    let main_left = badge_r.right() + 10.0;
    let main_right = ini_r.left() - 8.0;
    let name_r = Rect::from_min_max(Pos2::new(main_left, r.top() + 4.0), Pos2::new(main_right, r.top() + 21.0));
    let name_used = widgets::draw_bold_fit(ui, list_clip, name_r, &row.entry.name, t.f(2), t.fg1, Align2::LEFT_CENTER);
    if row.recent {
        let tag_r = Rect::from_min_size(Pos2::new(name_used.right() + 6.0, r.top() + 6.0), Vec2::new(30.0, 15.0));
        p.rect_filled(tag_r, Rounding::same(t.r(1)), t.ok_soft);
        widgets::draw_text(ui, list_clip, tag_r, "最近", 9.0, t.ok_ink, Align2::CENTER_CENTER);
    }
    let doc_line = if row.entry.doc.is_empty() {
        row.entry.group_name.clone()
    } else {
        format!("{} · {}", row.entry.group_name, row.entry.doc)
    };
    let doc_r = Rect::from_min_max(Pos2::new(main_left, r.top() + 22.0), Pos2::new(main_right, r.bottom() - 3.0));
    widgets::draw_text_fit(ui, list_clip, doc_r, &doc_line, 10.0, t.fg3, Align2::LEFT_CENTER);
    resp
}

/// 绘制 FX Console 面板并处理全部交互（推荐主线使用带 `apply_cb` 的重载 `draw_fx_console_with`）。
///
/// 签名与主线要求完全对齐：
/// `apply_cb(&FxEntry, &mut AppState) -> String` 返回状态提示；Enter 添加并关闭、Shift+Enter 连续叠加不关闭。
pub fn draw_fx_console(
    ui: &mut Ui,
    st: &mut AppState,
    t: &Tokens,
    fx: &mut FxConsoleState,
) {
    let ctx_ref = ui.ctx().clone();
    let mut cb = move |e: &FxEntry, st: &mut AppState| default_apply_fx_with_ctx(&ctx_ref, e, st);
    draw_fx_console_with(ui, st, t, fx, &mut cb);
}

pub fn draw_fx_console_cb(
    ui: &mut Ui,
    st: &mut AppState,
    t: &Tokens,
    fx: &mut FxConsoleState,
    apply_cb: &mut dyn FnMut(&FxEntry, &mut AppState) -> String,
) {
    draw_fx_console_with(ui, st, t, fx, apply_cb);
}

pub fn draw_fx_console_with(
    ui: &mut Ui,
    st: &mut AppState,
    t: &Tokens,
    fx: &mut FxConsoleState,
    apply_cb: &mut dyn FnMut(&FxEntry, &mut AppState) -> String,
) {
    let ctx = ui.ctx().clone();
    // Ctrl+Space 全局切换（无需面板打开也能呼出）
    let ctrl_space = ctx.input_mut(|i| {
        // 兼容中文 Windows 输入法占用 Ctrl+Space 的情况：Ctrl+Shift+Space 同样可呼出
        i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Space)
            || i.consume_key(Modifiers::COMMAND, Key::Space)
            || i.consume_key(Modifiers::CTRL, Key::Space)
    });
    if ctrl_space {
        ctx.input_mut(|i| {
            let _ = i.consume_key(Modifiers::COMMAND, Key::Space);
        });
        fx.toggle();
        fx.refresh_visible();
    }
    if fx.open && !ctx.data(|d| d.get_temp::<bool>(egui::Id::new("mw-fx-was-open")).unwrap_or(false)) {
        // 只在「按下鼠标那一帧同时打开」的情况下忽略本次 outside_pressed
        let ptr_down_now = ctx.input(|i| i.pointer.any_pressed());
        ctx.data_mut(|d| {
            d.insert_temp(egui::Id::new("mw-fx-ignore-pass"), if ptr_down_now { ctx.cumulative_pass_nr() } else { u64::MAX });
        });
    }
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("mw-fx-was-open"), fx.open));

    if !fx.open {
        return;
    }

    fx.init_entries();
    fx.load_persisted_recent();

    let screen = ctx.screen_rect();
    let box_w = (screen.width() * 0.94).min(640.0);
    let box_h = (screen.height() * 0.74).min(520.0);
    let box_x = (screen.width() - box_w) * 0.5;
    let box_y = (screen.height() * 0.14).min(120.0);
    let box_rect = Rect::from_min_size(Pos2::new(box_x, box_y), Vec2::new(box_w, box_h));

    egui::Area::new(Id::new("mw-fx-console"))
        .order(egui::Order::Foreground)
        .fixed_pos(Pos2::ZERO)
        .interactable(false)
        .movable(false)
        .sense(egui::Sense::hover())
        .show(&ctx, |ui| {
            ui.set_clip_rect(screen);
            ui.painter().rect_filled(screen, 0.0, t.scrim);
            ui.allocate_ui_at_rect(box_rect, |ui| {
            ui.set_min_size(box_rect.size());
            ui.set_max_size(box_rect.size());
            ui.set_clip_rect(box_rect);
            let p = ui.painter().clone();
            let rect = box_rect;
            p.rect_filled(rect, Rounding::same(t.r(2)), t.bg_surface);
            p.rect_stroke(rect.shrink(0.5), Rounding::same(t.r(2)), Stroke::new(1.0, t.accent_line));
            let (_, input_changed) = draw_top_bar(ui, t, fx, rect);
            let (_, cat_clicked) = draw_category_tabs(ui, t, fx, rect);
            if let Some(c) = cat_clicked {
                fx.set_category(&c);
                ctx.memory_mut(|m| m.request_focus(input_text_id()));
            }
            if input_changed {
                fx.selected_idx = 0;
                fx.active_idx = 0;
            }

            // 先刷新一次 visible（含输入变化后的最新过滤结果）
            fx.refresh_visible();
            let total_shown = if fx.query.trim().is_empty() {
                filter_entries(&fx.query, &fx.category, &fx.entries, &fx.recent).total
            } else {
                fx.entries.iter().filter(|e| (fx.category == "all" || entry_category(e) == fx.category) && score_entry(e, &fx.query) > 0).count()
            };
            let meta_rect = draw_meta_bar(ui, t, fx, rect, Rect::from_min_max(rect.min, Pos2::new(rect.right(), rect.top() + 84.0)), total_shown);
            let list_rect = Rect::from_min_max(Pos2::new(rect.left(), meta_rect.bottom()), Pos2::new(rect.right(), rect.bottom()));


            let mut clicked_idx: Option<usize> = None;
            let mut hover_idx: Option<usize> = None;
            // 光标推进到列表区域再放置 ScrollArea，避免与顶部输入框/分类栏重叠
            ui.allocate_rect(Rect::from_min_max(rect.min, Pos2::new(rect.right(), list_rect.top())), egui::Sense::hover());
            let scroll_pos = Pos2::new(rect.left(), list_rect.top());
            ui.allocate_ui_at_rect(Rect::from_min_max(scroll_pos, Pos2::new(rect.right(), rect.bottom())), |ui| {
            ui.set_min_size(Vec2::new(rect.width(), list_rect.height()));
            ui.set_max_size(Vec2::new(rect.width(), list_rect.height()));
            egui::ScrollArea::vertical()
                .id_salt("mw-fx-console-scroll")
                .max_height(list_rect.height())
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_min_width(list_rect.width() - 12.0);
                    ui.set_clip_rect(list_rect);
                    if fx.visible.is_empty() {
                        let empty_r = Rect::from_min_size(ui.min_rect().min, Vec2::new(list_rect.width() - 12.0, 64.0));
                        ui.allocate_rect(empty_r, egui::Sense::hover());
                        let msg = format!("未找到「{}」对应的特效，试试输入首字母（如 sx、bhd、bg、zp、tztc）", fx.query);
                        widgets::draw_text_fit(ui, empty_r, empty_r.shrink2(Vec2::splat(10.0)), &msg, t.f(2), t.fg3, Align2::CENTER_CENTER);
                        return;
                    }
                    let row_h = 44.0;
                    for (idx, row) in fx.visible.iter().enumerate() {
                        let y = ui.cursor().top();
                        let resp = draw_entry_row(ui, t, fx, idx, row, list_rect, y, row_h);
                        ui.allocate_space(Vec2::new(0.0, row_h));
                        if resp.hovered() && idx != fx.selected_idx {
                            hover_idx = Some(idx);
                        }
                        if idx == fx.selected_idx {
                            resp.scroll_to_me(Some(Align::Center));
                        }
                        if resp.clicked() {
                            clicked_idx = Some(idx);
                        }
                    }
                });
            });

            if let Some(hi) = hover_idx {
                fx.selected_idx = hi;
                fx.active_idx = hi;
            }

            if let Some(ci) = clicked_idx {
                let shift = ctx.input(|i| i.modifiers.shift || i.events.iter().any(|ev| matches!(ev, egui::Event::PointerButton { modifiers, .. } if modifiers.shift)));
                let entry = fx.visible.get(ci).map(|r| r.entry.clone());
                if let Some(e) = entry {
                    fx.apply_entry(&e, shift, st, apply_cb);
                }
            }
            });
        });

    handle_console_keys(&ctx, st, fx, apply_cb);
    // 打开当帧忽略外部点击关闭：避免「点击工具栏按钮打开」的这一次按下立刻把自己关掉
    if ctx.data(|d| d.get_temp::<bool>(egui::Id::new("mw-fx-just-opened")).unwrap_or(false)) {
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("mw-fx-just-opened"), false));
        if !fx.open { fx.focus_pending = false; }
        return;
    }
    if !fx.open {
        fx.focus_pending = false;
        return;
    }
    if fx.focus_pending {
        ctx.memory_mut(|m| m.request_focus(input_text_id()));
        fx.focus_pending = false;
    }
    // 点击遮罩外部（面板矩形之外）关闭
    let outside_pressed = ctx.input(|i| {
        i.events.iter().any(|ev| matches!(ev, Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, .. } if !box_rect.contains(*pos)))
    });
    let cur_pass = ctx.cumulative_pass_nr();
    let ignore_pass = ctx.data(|d| d.get_temp::<u64>(egui::Id::new("mw-fx-ignore-pass")).unwrap_or(u64::MAX));
    if outside_pressed && ignore_pass != cur_pass {
        fx.close();
    }
}

